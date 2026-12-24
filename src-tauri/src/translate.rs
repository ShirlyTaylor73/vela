//! Machine-translation and AI adapters. The window stacks the two results.
//! Translation text is not stored.

use std::path::Path;
use std::time::Duration;

use async_trait::async_trait;

use crate::ai::{self, Profile, CANCELLED};
use crate::http;

pub struct TranslateRequest<'a> {
    pub text: &'a str,
    pub target: &'a str,
    pub style: Option<&'a str>,
}

#[async_trait]
pub trait Translator: Send + Sync {
    fn id(&self) -> &'static str;
    async fn translate(&self, req: TranslateRequest<'_>) -> Result<String, String>;
}

pub struct GoogleGtx;

#[async_trait]
impl Translator for GoogleGtx {
    fn id(&self) -> &'static str {
        "google"
    }

    async fn translate(&self, req: TranslateRequest<'_>) -> Result<String, String> {
        let _ = req.style;
        let url = format!(
            "https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&tl={}&dt=t&q={}",
            req.target,
            urlencoding::encode(req.text)
        );
        let body: serde_json::Value = http_get_json(&url, Duration::from_millis(2500)).await?;
        let mut out = String::new();
        let Some(parts) = body.get(0).and_then(|v| v.as_array()) else {
            return Err("Google 返回了无法解析的结果。".into());
        };
        for part in parts {
            if let Some(piece) = part.get(0).and_then(|v| v.as_str()) {
                out.push_str(piece);
            }
        }
        if out.trim().is_empty() {
            return Err("Google 没有返回译文。".into());
        }
        Ok(out)
    }
}

/// The endpoint behind the translation built into Microsoft Edge.
pub struct Microsoft;

#[async_trait]
impl Translator for Microsoft {
    fn id(&self) -> &'static str {
        "microsoft"
    }

    async fn translate(&self, req: TranslateRequest<'_>) -> Result<String, String> {
        let _ = req.style;
        let target = if req.target == "zh-CN" { "zh-Hans" } else { req.target };
        let request = http::CLIENT
            .post(format!(
                "https://edge.microsoft.com/translate/translatetext?from=&to={target}&isEnterpriseClient=false"
            ))
            .json(&[req.text])
            .timeout(Duration::from_secs(12));
        let body = send_json(request, &[]).await?;
        let text = body
            .pointer("/0/translations/0/text")
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .trim();
        if text.is_empty() {
            return Err("没有返回译文。".into());
        }
        Ok(text.to_string())
    }
}

pub struct CompareTranslation {
    pub mt_text: String,
    pub mt_service: String,
    pub mt_error: String,
    pub ai_text: String,
    pub ai_service: String,
    pub ai_error: String,
}

struct Column {
    text: String,
    service: String,
    error: String,
}

/// Check a saved service with a minimal request. Returns a short success
/// message (with latency) or a user-facing error.
pub async fn test_ai(profile: &Profile) -> Result<String, String> {
    let started = std::time::Instant::now();
    ai::chat(profile, "Reply with the single word: OK", &|_| {}).await?;
    Ok(format!("✓ 连接成功 · {} ms", started.elapsed().as_millis()))
}

pub async fn test_deepl(key: &str) -> Result<String, String> {
    let started = std::time::Instant::now();
    let column = deepl_column("Hello", "zh-CN", key, None).await;
    if !column.error.is_empty() {
        return Err(column.error);
    }
    Ok(format!("✓ 连接成功 · {} ms", started.elapsed().as_millis()))
}

/// 集中处理翻译方向：手动指定 > 按母语自动。
/// `manual` 是结果窗 ··· 菜单里这一次手动选的方向（zh-en / en-zh / auto）。
/// 返回目标语言代码，机器翻译引擎和 AI 提示词共同使用。
pub fn resolve_target(text: &str, native: &str, manual: Option<&str>) -> &'static str {
    if let Some(dir) = manual {
        match dir {
            "zh-en" => return "en",
            "en-zh" => return "zh-CN",
            _ => {}
        }
    }
    let native_lang = crate::suggest::native_lang(native);
    let text_lang = crate::suggest::detect_lang(text);
    if text_lang == native_lang {
        // 原文是母语：译成英文；母语本身是英文时译成中文。
        if native_lang == crate::suggest::Lang::En {
            "zh-CN"
        } else {
            "en"
        }
    } else {
        // 非母语：译成母语。
        target_code(native_lang)
    }
}

/// 母语对应的目标语言代码。
fn target_code(lang: crate::suggest::Lang) -> &'static str {
    match lang {
        crate::suggest::Lang::Zh => "zh-CN",
        crate::suggest::Lang::En => "en",
        crate::suggest::Lang::Ja => "ja",
        crate::suggest::Lang::Other => "zh-CN",
    }
}

/// 目标代码 → 给 AI 提示词用的完整语言名。
fn lang_name(target: &str) -> &'static str {
    match target {
        "en" => "English",
        "ja" => "Japanese",
        _ => "Simplified Chinese",
    }
}

/// 目标代码 → 结果窗顶栏显示的方向标签。
pub fn direction_label(target: &str) -> &'static str {
    match target {
        "en" => "→ English",
        "ja" => "→ 日本語",
        _ => "→ 中文",
    }
}

pub async fn translate_compare(
    text: &str,
    target: &str,
    mt_source: &str,
    ai: &Profile,
    style: Option<&str>,
    mode: &str,
    polish_level: &str,
    polish_instruction: &str,
    native: &str,
    deepl_key: &str,
    model_dir: &Path,
) -> CompareTranslation {
    let (mt, ai) = tokio::join!(
        mt_column(text, target, mt_source, model_dir, deepl_key, &|_| {}),
        ai_column(
            text,
            target,
            ai,
            style,
            mode,
            polish_level,
            polish_instruction,
            native,
            &|_| {},
        ),
    );
    CompareTranslation {
        mt_text: mt.text,
        mt_service: mt.service,
        mt_error: mt.error,
        ai_text: ai.text,
        ai_service: ai.service,
        ai_error: ai.error,
    }
}

pub async fn translate_mt(
    text: &str,
    target: &str,
    source: &str,
    model_dir: &Path,
    deepl_key: &str,
    on_status: &(dyn Fn(String) + Send + Sync),
) -> (String, String, String) {
    let column = mt_column(text, target, source, model_dir, deepl_key, on_status).await;
    (column.text, column.service, column.error)
}

pub async fn translate_ai(
    text: &str,
    target: &str,
    ai: &Profile,
    style: Option<&str>,
    mode: &str,
    polish_level: &str,
    polish_instruction: &str,
    native: &str,
    on_chunk: &(dyn Fn(String) + Send + Sync),
) -> (String, String, String) {
    let column = ai_column(
        text,
        target,
        ai,
        style,
        mode,
        polish_level,
        polish_instruction,
        native,
        on_chunk,
    )
    .await;
    (column.text, column.service, column.error)
}

fn normalize_for_translation(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

async fn mt_column(
    text: &str,
    target: &str,
    source: &str,
    model_dir: &Path,
    deepl_key: &str,
    on_status: &(dyn Fn(String) + Send + Sync),
) -> Column {
    let text = normalize_for_translation(text);
    match source {
        "google" => google_column(&text, target).await,
        "microsoft" => microsoft_column(&text, target).await,
        "offline" => offline_column(&text, target, model_dir, on_status).await,
        "deepl" => deepl_column(&text, target, deepl_key, None).await,
        _ => failed("不认识的翻译源。"),
    }
}

async fn google_column(
    text: &str,
    target: &str,
) -> Column {
    let req = TranslateRequest {
        text,
        target,
        style: None,
    };
    match GoogleGtx.translate(req).await {
        Ok(translated) => ready(translated, "google"),
        Err(google_err) => failed(format!("Google 翻译失败：{google_err}")),
    }
}

async fn deepl_column(text: &str, target: &str, key: &str, style: Option<&str>) -> Column {
    if key.is_empty() {
        return failed("还没有 DeepL API Key，请在设置里填写。Key 只保存在本机。");
    }
    let url = if key.ends_with(":fx") {
        "https://api-free.deepl.com/v2/translate"
    } else {
        "https://api.deepl.com/v2/translate"
    };
    let target_lang = match target {
        "en" => "EN",
        "ja" => "JA",
        _ => "ZH",
    };
    let mut payload = serde_json::json!({
        "text": [text],
        "target_lang": target_lang,
    });
    if target == "en" {
        match style {
            Some("formal") | Some("academic") => {
                payload["formality"] = serde_json::json!("prefer_more");
            }
            Some("colloquial") => {
                payload["formality"] = serde_json::json!("prefer_less");
            }
            _ => {}
        }
    }
    let request = http::CLIENT
        .post(url)
        .header("Authorization", format!("DeepL-Auth-Key {key}"))
        .json(&payload)
        .timeout(Duration::from_secs(8));
    let parsed = send_json(request, &[key]).await.and_then(|body| {
        let translated = body
            .pointer("/translations/0/text")
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if translated.is_empty() {
            Err("DeepL 没有返回译文。".to_string())
        } else {
            Ok(translated)
        }
    });
    from_result(parsed, "deepl")
}

async fn microsoft_column(text: &str, target: &str) -> Column {
    let req = TranslateRequest {
        text,
        target,
        style: None,
    };
    match Microsoft.translate(req).await {
        Ok(translated) => ready(translated, "microsoft"),
        Err(err) => failed(format!("微软翻译失败：{err}")),
    }
}

async fn offline_column(
    text: &str,
    target: &str,
    model_dir: &Path,
    on_status: &(dyn Fn(String) + Send + Sync),
) -> Column {
    match crate::offline::translate(model_dir, text, target, on_status).await {
        Ok(translated) if !translated.trim().is_empty() => ready(translated, "offline"),
        Ok(_) => failed("离线翻译没有返回译文。"),
        Err(err) => failed(err),
    }
}

async fn ai_column(
    text: &str,
    target: &str,
    ai: &Profile,
    style: Option<&str>,
    mode: &str,
    polish_level: &str,
    polish_instruction: &str,
    native: &str,
    on_chunk: &(dyn Fn(String) + Send + Sync),
) -> Column {
    // Protect URLs, @mentions, code, placeholders and emoji so the model leaves
    // them intact. Only translate/polish need this; explain is meta-language.
    let protected = if mode == "translate" || mode == "polish" {
        let p = crate::writeback::protect::protect(text);
        if p.has_fragments() {
            Some(p)
        } else {
            None
        }
    } else {
        None
    };
    let effective = protected.as_ref().map(|p| p.text.as_str()).unwrap_or(text);

    // Stream chunks back with complete tokens already restored.
    let wrapped_chunk = |chunk: String| {
        let out = match &protected {
            Some(p) => crate::writeback::protect::partial_restore(&chunk, p.saved()),
            None => chunk,
        };
        on_chunk(out);
    };

    let prompt = ai_prompt(
        mode,
        effective,
        target,
        style,
        polish_level,
        polish_instruction,
        native,
    );
    let mut column = from_result(ai::chat(ai, &prompt, &wrapped_chunk).await, &ai.id);

    // Translate mode: if the model returned text in the source language (a
    // rewrite instead of a translation), retry once with a strict prompt that
    // names the target language explicitly.
    if mode == "translate" && !column.text.is_empty() {
        let src_lang = crate::suggest::detect_lang(text);
        let out_lang = crate::suggest::detect_lang(&column.text);
        let same_language = src_lang != crate::suggest::Lang::Other && out_lang == src_lang;
        if same_language {
            let strict = strict_translation_prompt(text, target);
            if let Ok(new_text) = ai::chat(ai, &strict, &wrapped_chunk).await {
                column.text = new_text;
            }
        }
    }

    // Restore protected fragments in the final text. Strict restore first; fall
    // back to a lenient one that drops stray markers if the model mangled them.
    if let Some(p) = &protected {
        if !column.text.is_empty() {
            column.text = match crate::writeback::protect::restore(&column.text, p.saved()) {
                Some(restored) => restored,
                None => crate::writeback::protect::restore_loose(&column.text, p.saved()),
            };
        }
    }
    column
}

fn strict_translation_prompt(text: &str, target: &str) -> String {
    let language = lang_name(target);
    format!(
        "Translate the following text into {language}. Output only the translation, nothing else.\n\n{text}"
    )
}

fn translation_prompt(text: &str, target: &str, style: Option<&str>) -> String {
    let language = lang_name(target);
    let tone = match style {
        Some("academic") => "Use an academic tone.",
        Some("colloquial") => "Use a colloquial, spoken tone.",
        Some("formal") => "Use a formal tone.",
        Some("idiomatic") => "Use natural idiomatic wording.",
        Some("literal") => "Translate literally and stay close to the source wording.",
        _ => "Use a natural tone.",
    };
    format!(
        "Translate the following text to {language}. {tone} Output only the translation, with no notes or quotes.\n\
         Any ⟦number⟧ marker in the text is a placeholder: copy it to the output exactly as-is, do not translate or reorder it.\n\n{text}"
    )
}

fn ai_prompt(
    mode: &str,
    text: &str,
    target: &str,
    style: Option<&str>,
    polish_level: &str,
    polish_instruction: &str,
    native: &str,
) -> String {
    match mode {
        "explain" => explanation_prompt(text, native),
        "polish" => polish_prompt(text, polish_level, polish_instruction),
        _ => translation_prompt(text, target, style),
    }
}

fn explanation_prompt(text: &str, native: &str) -> String {
    let language = native_name(native);
    format!(
        "你是词典和语言老师。对下面这段文字，用{language}解释：\n\
         1. 先一句话说明它的含义；\n\
         2. 如果是单词或短语，给出词性、音标和一到两个例句；\n\
         3. 说明它在这个语境里是哪个意思。\n\
         最多写几行，不要长篇大论。\n\n{text}"
    )
}

/// 母语代码 → 中文提示词里用的语言名。
fn native_name(native: &str) -> &'static str {
    match native {
        "en" => "英文",
        "ja" => "日语",
        _ => "简体中文",
    }
}

fn polish_prompt(text: &str, level: &str, instruction: &str) -> String {
    let custom = instruction.trim();
    if !custom.is_empty() {
        return format!(
            "You are a careful editor. Rewrite the text below according to the user's requirements.\n\
             User requirements:\n{custom}\n\
             Rules:\n\
             - Keep the same language as the input unless the user asks otherwise.\n\
             - Keep technical terms, symbols, formulas, citations and numbers unless asked to change them.\n\
             - Do not invent facts the user did not ask for.\n\
             - Any ⟦number⟧ marker is a placeholder: copy it exactly as-is.\n\
             - Output only the rewritten text, nothing else.\n\n{text}"
        );
    }
    let level_rule = match level {
        "light" => "只改拼写和语法错误，其余一律不动。",
        "heavy" => "可以大幅改写句子结构和措辞，让表达更流畅，但原意和所有信息必须保留。",
        _ => "改措辞、语序和句子结构，删掉啰嗦和重复，让表达自然精准。",
    };
    format!(
        "You are a careful copy editor. Polish the text below in the same language as the input.\n\
         Rules:\n\
         - Keep the meaning, technical terms, symbols, formulas, citations and numbers unchanged.\n\
         - Fix typos, grammar, word choice and awkward phrasing.\n\
         - {level_rule}\n\
         - Do not add or remove information. Keep the paragraph structure.\n\
         - If the text is already fine, output it unchanged.\n\
         - Any ⟦number⟧ marker is a placeholder: copy it exactly as-is.\n\
         - Output only the polished text, nothing else.\n\n{text}"
    )
}

fn explain_diff_prompt(original: &str, polished: &str, native: &str) -> String {
    let language = native_name(native);
    format!(
        "下面是一段原文和润色后的文字。请用{language}简要说明做了哪些修改、为什么这样改。\n\
         要求：\n\
         - 用一句话先概括主要改动；\n\
         - 再列出 1 到 3 个具体改动点（原文的哪个词/句子 → 改成了什么 → 为什么）；\n\
         - 总共不超过三行，不要复述全文。\n\n\
         原文：{original}\n\n润色后：{polished}"
    )
}

/// Explain what changed in a polish, using the selected AI service.
pub async fn explain_diff(
    original: &str,
    polished: &str,
    ai: &Profile,
    native: &str,
) -> Result<String, String> {
    ai::chat(ai, &explain_diff_prompt(original, polished, native), &|_| {}).await
}

fn ready(text: String, service: &str) -> Column {
    Column {
        text,
        service: service.to_string(),
        error: String::new(),
    }
}

fn failed(error: impl Into<String>) -> Column {
    Column {
        text: String::new(),
        service: String::new(),
        error: error.into(),
    }
}

fn from_result(result: Result<String, String>, service: &str) -> Column {
    match result {
        Ok(text) => ready(text, service),
        Err(err) if err == CANCELLED => Column {
            text: String::new(),
            service: CANCELLED.into(),
            error: String::new(),
        },
        Err(err) => failed(err),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direction_can_be_forced() {
        assert_eq!(resolve_target("hello", "zh", Some("zh-en")), "en");
        assert_eq!(resolve_target("你好", "zh", Some("en-zh")), "zh-CN");
        // 手动方向优先级最高，即使和母语规则相反。
        assert_eq!(resolve_target("你好", "zh", Some("en-zh")), "zh-CN");
        assert_eq!(resolve_target("hello", "zh", Some("zh-en")), "en");
    }

    #[test]
    fn direction_auto_zh_native() {
        // 母语中文：中文→英文，英文→中文。
        assert_eq!(resolve_target("你好", "zh", None), "en");
        assert_eq!(resolve_target("hello world", "zh", None), "zh-CN");
    }

    #[test]
    fn direction_auto_en_native() {
        // 母语英文：英文→中文，中文→英文。
        assert_eq!(resolve_target("hello world", "en", None), "zh-CN");
        assert_eq!(resolve_target("你好", "en", None), "en");
    }

    #[test]
    fn direction_auto_ja_native() {
        // 母语日语：英语→日语，日语→英文（文本无法判为日语时按非母语处理→日语）。
        assert_eq!(resolve_target("hello world", "ja", None), "ja");
        assert_eq!(resolve_target("こんにちは", "ja", None), "ja");
    }

    #[test]
    fn direction_auto_mixed_and_code() {
        // 中英混合、纯单词、代码符号：没有可判定的母语/外语，回退到母语。
        assert_eq!(resolve_target("你好 hello 世界", "zh", None), "zh-CN");
        assert_eq!(resolve_target("word", "en", None), "zh-CN");
        assert_eq!(resolve_target("int x = a + b;", "zh", None), "zh-CN");
    }

    #[test]
    fn direction_label_shows_target() {
        assert_eq!(direction_label("en"), "→ English");
        assert_eq!(direction_label("zh-CN"), "→ 中文");
        assert_eq!(direction_label("ja"), "→ 日本語");
    }

    #[test]
    fn academic_style_is_part_of_the_prompt() {
        let prompt = translation_prompt("你好", "en", Some("academic"));
        assert!(prompt.contains("academic"));
        assert!(prompt.contains("你好"));
    }

    #[test]
    fn modes_pick_the_right_prompt() {
        assert!(ai_prompt("explain", "hello", "zh-CN", None, "standard", "", "zh").contains("词典"));
        assert!(
            ai_prompt("polish", "hello", "zh-CN", None, "standard", "", "zh").contains("copy editor")
        );
        assert!(
            ai_prompt("polish", "hello", "zh-CN", None, "light", "", "zh").contains("只改拼写和语法")
        );
        assert!(
            ai_prompt(
                "polish",
                "hello",
                "zh-CN",
                None,
                "standard",
                "改成条目列表",
                "zh"
            )
            .contains("改成条目列表")
        );
        assert!(
            ai_prompt("translate", "hello", "zh-CN", None, "standard", "", "zh").contains("Translate")
        );
    }

    #[test]
    fn explain_output_language_follows_native() {
        assert!(explanation_prompt("hello", "en").contains("用英文解释"));
        assert!(explanation_prompt("hello", "ja").contains("用日语解释"));
        assert!(explanation_prompt("hello", "zh").contains("用简体中文解释"));
    }

    #[test]
    fn explain_diff_prompt_includes_both_texts() {
        let prompt = explain_diff_prompt("原文", "润色后", "zh");
        assert!(prompt.contains("原文"));
        assert!(prompt.contains("润色后"));
        assert!(prompt.contains("为什么"));
    }
}

async fn http_get_json(url: &str, timeout: Duration) -> Result<serde_json::Value, String> {
    send_json(http::CLIENT.get(url).timeout(timeout), &[]).await
}

async fn send_json(
    request: reqwest::RequestBuilder,
    secrets: &[&str],
) -> Result<serde_json::Value, String> {
    let response = request
        .send()
        .await
        .map_err(|err| http::send_error(err, secrets))?;
    http::check(response, secrets)
        .await?
        .json()
        .await
        .map_err(|err| http::send_error(err, secrets))
}
