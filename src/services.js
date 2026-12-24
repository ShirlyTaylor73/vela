// Translation services offered in the settings window and on the result card.
// The backend accepts exactly these ids (`settings.rs`, `ai.rs`).

export const MT_ENGINES = [
  { id: "google", label: "Google", note: "文字会发送到 translate.googleapis.com。" },
  { id: "microsoft", label: "微软", note: "文字会发送到 edge.microsoft.com。" },
  { id: "deepl", label: "DeepL", note: "需要自己的 Key。文字会发送到 api.deepl.com。" },
  { id: "offline", label: "离线", note: "文字只在本机处理，首次使用要联网下载模型。" },
];

// Interfaces of AI services. `url` is used when the address is left empty.
export const AI_KINDS = [
  {
    id: "openai",
    label: "OpenAI 兼容",
    url: "https://api.openai.com/v1",
    note: "DeepSeek、Kimi、智谱、通义、OpenRouter 和 LM Studio 等大多数服务都选这个。",
  },
  { id: "responses", label: "OpenAI Responses", url: "https://api.openai.com/v1", note: "OpenAI 的新接口。" },
  { id: "anthropic", label: "Anthropic", url: "https://api.anthropic.com", note: "Claude 和兼容 Claude 接口的服务。" },
  {
    id: "gemini",
    label: "Google Gemini",
    url: "https://generativelanguage.googleapis.com/v1beta",
    note: "Gemini 的官方接口。",
  },
  { id: "ollama", label: "Ollama", url: "http://localhost:11434", note: "用 Ollama 运行的模型，不需要 Key。" },
];

export const FREE_AI = "free";

export function mtEngine(id) {
  return MT_ENGINES.find((engine) => engine.id === id);
}

export function aiKind(id) {
  return AI_KINDS.find((kind) => kind.id === id) || AI_KINDS[0];
}
