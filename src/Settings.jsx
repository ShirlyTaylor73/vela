import { createSignal, onCleanup, onMount, Show, For } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { check } from "@tauri-apps/plugin-updater";
import { IS_MAC, platform, refreshPlatform, watchPlatform } from "./platform";
import { AI_KINDS, FREE_AI, MT_ENGINES, aiKind, mtEngine } from "./services";
import "./tokens.css";
import "./settings.css";

const NEW_SERVICE = { id: "", name: "", kind: "openai", baseUrl: "", model: "", hasKey: false };

const DISPLAY_MODES = [
  { id: "compare", label: "并排对照（推荐）", note: "机器翻译和 AI 结果并排展示，方便对比。" },
  { id: "ai-first", label: "AI 优先", note: "AI 结果是主结果，机器翻译折叠成一行。" },
  { id: "mt-first", label: "机器翻译优先", note: "机器翻译是主结果，AI 折叠成一行。" },
  { id: "auto", label: "自动", note: "AI 优先，AI 没出结果前先显示机器翻译。" },
];

function displayNote(id) {
  return (DISPLAY_MODES.find((m) => m.id === id) || DISPLAY_MODES[0]).note;
}

// 把后端存的小写快捷键转成 "Ctrl+Alt+Shift+T" 显示格式（macOS 用键帽上的名字）。
// 两种写法后端都能解析，所以可以直接作为输入框的值。
function displayShortcut(raw) {
  const parts = (raw || "").split("+").filter(Boolean);
  if (parts.length === 0) return "";
  return parts
    .map((p) => {
      const t = p.trim().toLowerCase();
      if (t === "ctrl" || t === "control") return IS_MAC ? "Control" : "Ctrl";
      if (t === "alt" || t === "option") return IS_MAC ? "Option" : "Alt";
      if (t === "shift") return "Shift";
      if (["super", "win", "meta", "cmd", "command"].includes(t)) return IS_MAC ? "Command" : "Win";
      return t.toUpperCase();
    })
    .join("+");
}

function Settings() {
  const [native, setNative] = createSignal("zh");
  const [clipboardShortcut, setClipboardShortcut] = createSignal(displayShortcut("ctrl+alt+shift+t"));
  const [screenshotShortcut, setScreenshotShortcut] = createSignal(displayShortcut("ctrl+alt+s"));
  const [theme, setTheme] = createSignal("system");
  const [mtSource, setMtSource] = createSignal("google");
  const [aiSource, setAiSource] = createSignal("free");
  const [style, setStyle] = createSignal("none");
  const [displayMode, setDisplayMode] = createSignal("compare");
  const [allowPartialClipboard, setAllowPartialClipboard] = createSignal(false);
  const [localOnly, setLocalOnly] = createSignal(false);
  const [autoShowIcon, setAutoShowIcon] = createSignal(true);
  const [autostart, setAutostart] = createSignal(false);
  const [hasDeeplKey, setHasDeeplKey] = createSignal(false);
  const [deeplKey, setDeeplKey] = createSignal("");
  const [editingDeeplKey, setEditingDeeplKey] = createSignal(false);
  const [profiles, setProfiles] = createSignal([]);
  // The AI service whose details are shown and edited; null shows the free one.
  const [form, setForm] = createSignal(null);
  const [aiKey, setAiKey] = createSignal("");
  const [editingAiKey, setEditingAiKey] = createSignal(false);
  const [models, setModels] = createSignal([]);
  const [aiMessage, setAiMessage] = createSignal("");
  // What the AI section is waiting for: "" | "test" | "models".
  const [aiBusy, setAiBusy] = createSignal("");
  const [advancedOpen, setAdvancedOpen] = createSignal(false);
  const [toast, setToast] = createSignal("");
  const [deeplTesting, setDeeplTesting] = createSignal(false);
  const [deeplMessage, setDeeplMessage] = createSignal("");
  const [updateChecking, setUpdateChecking] = createSignal(false);
  const [updateInstalling, setUpdateInstalling] = createSignal(false);
  const [availableUpdate, setAvailableUpdate] = createSignal(null);
  const [updateMessage, setUpdateMessage] = createSignal("");
  let toastTimer = 0;
  let engineSettingsChangedDuringLoad = false;

  function showToast(text) {
    setToast(text);
    window.clearTimeout(toastTimer);
    toastTimer = window.setTimeout(() => setToast(""), 2400);
  }

  async function checkForUpdates() {
    setUpdateChecking(true);
    setUpdateMessage("正在检查更新…");
    const previous = availableUpdate();
    setAvailableUpdate(null);
    if (previous) await previous.close().catch(() => {});
    try {
      const update = await check();
      if (update) {
        setAvailableUpdate(update);
        setUpdateMessage("");
      } else {
        setUpdateMessage("当前已是最新版本。");
      }
    } catch (error) {
      setUpdateMessage(`检查更新失败：${String(error)}`);
    } finally {
      setUpdateChecking(false);
    }
  }

  async function installAvailableUpdate() {
    const update = availableUpdate();
    if (!update || updateInstalling()) return;
    setUpdateInstalling(true);
    setUpdateMessage("正在下载并安装更新…");
    try {
      await update.downloadAndInstall((event) => {
        if (event.event === "Started") setUpdateMessage("正在下载更新…");
        if (event.event === "Progress") setUpdateMessage("正在下载更新…");
        if (event.event === "Finished") setUpdateMessage("下载完成，正在安装…");
      });
    } catch (error) {
      setUpdateMessage(`更新安装失败：${String(error)}`);
      await update.close().catch(() => {});
      setAvailableUpdate(null);
      setUpdateInstalling(false);
    }
  }

  function save(partial) {
    return invoke("save_settings", {
      settings: {
        mtSource: mtSource(),
        aiSource: aiSource(),
        style: style(),
        displayMode: displayMode(),
        allowPartialClipboard: allowPartialClipboard(),
        localOnly: localOnly(),
        theme: theme(),
        native: native(),
        clipboardShortcut: clipboardShortcut().toLowerCase().replace(/\s+/g, ""),
        screenshotShortcut: screenshotShortcut().toLowerCase().replace(/\s+/g, ""),
        autoShowIcon: autoShowIcon(),
        ...partial,
      },
    })
      .then(() => showToast("✓ 已更新"))
      .catch((err) => showToast(String(err)));
  }

  onMount(() => {
    const unsubEngines = listen("translation-engines-changed", (event) => {
      const settings = event.payload || {};
      engineSettingsChangedDuringLoad = true;
      if (typeof settings.localOnly === "boolean") setLocalOnly(settings.localOnly);
      if (settings.mtSource) setMtSource(settings.mtSource);
      if (settings.aiProfiles) setProfiles(settings.aiProfiles);
      if (settings.aiSource) {
        const wasFollowingSelection = shownId() === aiSource();
        const changed = settings.aiSource !== aiSource();
        setAiSource(settings.aiSource);
        if (changed && wasFollowingSelection) showService(settings.aiSource);
      }
    });

    invoke("get_settings")
      .then((s) => {
        if (!s) return;
        if (!engineSettingsChangedDuringLoad) {
          setMtSource(s.mtSource || "google");
          setProfiles(s.aiProfiles || []);
          setAiSource(s.aiSource || FREE_AI);
          showService(aiSource());
        }
        setStyle(s.style || "none");
        setDisplayMode(s.displayMode || "compare");
        setAllowPartialClipboard(Boolean(s.allowPartialClipboard));
        setLocalOnly(Boolean(s.localOnly));
        setTheme(s.theme || "system");
        setNative(s.native || "zh");
        setClipboardShortcut(displayShortcut(s.clipboardShortcut || "ctrl+alt+shift+t"));
        setScreenshotShortcut(displayShortcut(s.screenshotShortcut || "ctrl+alt+s"));
        setAutoShowIcon(s.autoShowIcon !== false);
        setHasDeeplKey(Boolean(s.hasDeeplKey));
      })
      .catch(() => {});

    const unwatchPlatform = watchPlatform();
    const onKey = (e) => {
      if (e.key === "Escape") invoke("settings_close");
    };
    window.addEventListener("keydown", onKey);

    // 开机启动：独立于 settings.json，由插件管理。读初值并监听托盘改动。
    invoke("get_autostart").then((v) => setAutostart(Boolean(v))).catch(() => {});
    const unsubAutostart = listen("autostart-changed", (e) => setAutostart(Boolean(e.payload)));

    onCleanup(() => {
      unwatchPlatform();
      window.removeEventListener("keydown", onKey);
      window.clearTimeout(toastTimer);
      unsubAutostart.then((u) => u());
      unsubEngines.then((u) => u());
      availableUpdate()?.close().catch(() => {});
    });
  });

  /** Value of the "使用" list: the service whose details are shown. */
  const shownId = () => (form() ? form().id || "__new__" : FREE_AI);

  function showService(id) {
    const profile = profiles().find((p) => p.id === id);
    setForm(profile ? { ...profile } : null);
    resetAiDrafts();
    if (profile?.kind === "ollama") loadModels();
  }

  function resetAiDrafts() {
    setAiKey("");
    setEditingAiKey(false);
    setModels([]);
    setAiMessage("");
  }

  function onServiceChange(e) {
    const list = e.currentTarget;
    const id = list.value;
    if (id === "__new__") return;
    if (id === "__add__") {
      // Not saved yet: the service in use stays.
      setForm({ ...NEW_SERVICE });
      resetAiDrafts();
      list.value = shownId();
      return;
    }
    setAiSource(id);
    showService(id);
    save({ aiSource: id });
  }

  function edit(field, value) {
    setForm((prev) => ({ ...prev, [field]: value }));
  }

  function changeKind(kind) {
    setForm((prev) => ({
      ...prev,
      kind,
      // A default address belongs to its interface; one the user typed stays.
      baseUrl: prev.baseUrl === aiKind(prev.kind).url ? "" : prev.baseUrl,
    }));
    setModels([]);
    setAiMessage("");
  }

  /** The form in the shape the backend expects. */
  function profileOf({ id, name, kind, baseUrl, model }) {
    return { id, name, kind, baseUrl, model };
  }

  async function loadModels() {
    const asked = form();
    setAiBusy("models");
    setAiMessage("");
    try {
      const list = await invoke("list_ai_models", { profile: profileOf(asked), key: aiKey() });
      if (form()?.id !== asked.id || form()?.kind !== asked.kind) return;
      setModels(list || []);
      setAiMessage(list?.length ? `✓ 已连接 · ${list.length} 个模型` : "服务没有返回可用的模型。");
    } catch (err) {
      if (form()?.id === asked.id) setAiMessage(String(err));
    } finally {
      setAiBusy("");
    }
  }

  async function saveService() {
    setAiBusy("test");
    setAiMessage("");
    try {
      const id = await invoke("save_ai_profile", { profile: profileOf(form()), key: aiKey() });
      const settings = await invoke("get_settings");
      setProfiles(settings.aiProfiles || []);
      // Show what was saved: the backend completes the name and address.
      setForm({ ...profiles().find((p) => p.id === id) });
      setAiKey("");
      setEditingAiKey(false);
      setAiMessage(await invoke("test_ai_connection", { source: id }));
      // It works, so use it, unless another service was opened meanwhile.
      if (form()?.id === id) {
        setAiSource(id);
        save({ aiSource: id });
      }
    } catch (err) {
      setAiMessage(String(err));
    } finally {
      setAiBusy("");
    }
  }

  async function removeService() {
    const { id } = form();
    try {
      if (id) await invoke("delete_ai_profile", { id });
      const settings = await invoke("get_settings");
      setProfiles(settings.aiProfiles || []);
      setAiSource(settings.aiSource || FREE_AI);
      showService(aiSource());
      if (id) showToast("已删除");
    } catch (err) {
      showToast(String(err));
    }
  }

  async function saveDeepl() {
    const key = deeplKey().trim();
    if (!key && !hasDeeplKey()) {
      showToast("请先填写 Key");
      return;
    }
    setDeeplTesting(true);
    setDeeplMessage("");
    try {
      if (key) {
        await invoke("save_key", { name: "deepl", key });
        setHasDeeplKey(true);
        setEditingDeeplKey(false);
        setDeeplKey("");
      }
      setDeeplMessage(await invoke("test_ai_connection", { source: "deepl" }));
    } catch (err) {
      setDeeplMessage(String(err));
    } finally {
      setDeeplTesting(false);
    }
  }

  async function removeDeepl() {
    try {
      await invoke("delete_key", { name: "deepl" });
      setHasDeeplKey(false);
      setEditingDeeplKey(false);
      setDeeplMessage("");
      showToast("已移除");
    } catch (err) {
      showToast(String(err));
    }
  }

  // 后端会换成离线翻译和本机 Ollama，再通过事件通知这里。
  function setLocalOnlyMode(enabled) {
    setLocalOnly(enabled);
    save({ localOnly: enabled });
  }

  function hostOf(url) {
    try {
      return new URL(url.includes("://") ? url : `https://${url}`).host;
    } catch {
      return "";
    }
  }

  return (
    <div class="settings">
      <Show when={toast()}>
        <div class="toast">{toast()}</div>
      </Show>

      <section class="group">
        <h2>通用</h2>
        <label class="row">
          <span>母语</span>
          <select value={native()} onChange={(e) => { setNative(e.currentTarget.value); save({ native: e.currentTarget.value }); }}>
            <option value="zh">中文</option>
            <option value="en">English</option>
            <option value="ja">日本語</option>
          </select>
        </label>
        <label class="row">
          <span>主题</span>
          <select
            value={theme()}
            onChange={(e) => {
              setTheme(e.currentTarget.value);
              save({ theme: e.currentTarget.value });
            }}
          >
            <option value="system">跟随系统</option>
            <option value="light">浅色</option>
            <option value="dark">深色</option>
            <option value="green">护眼绿</option>
            <option value="sepia">暖色米黄</option>
          </select>
        </label>
        <label class="row">
          <span>开机启动</span>
          <input
            type="checkbox"
            class="switch"
            checked={autostart()}
            onChange={(e) => {
              const want = e.currentTarget.checked;
              setAutostart(want);
              invoke("set_autostart", { enabled: want })
                .then((actual) => setAutostart(Boolean(actual)))
                .catch((err) => {
                  showToast(String(err));
                  invoke("get_autostart").then((v) => setAutostart(Boolean(v))).catch(() => {});
                });
            }}
          />
        </label>
        <Show when={platform().needsAccessibility}>
          <div class="row">
            <span>辅助功能权限</span>
            <span class="key-actions">
              <button type="button" class="primary-btn" onClick={() => invoke("request_accessibility")}>打开系统设置</button>
              <button type="button" class="link-btn" onClick={refreshPlatform}>重新检查</button>
            </span>
          </div>
          <p class="note warn">划词翻译和替换原文需要这个权限。更新后如果失效，请在列表里移除旧的 Vela 再重新添加。</p>
        </Show>
        <Show when={platform().selection}>
          <label class="row">
            <span>选中文字后显示小图标</span>
            <input
              type="checkbox"
              class="switch"
              checked={autoShowIcon()}
              onChange={(e) => { setAutoShowIcon(e.currentTarget.checked); save({ autoShowIcon: e.currentTarget.checked }); }}
            />
          </label>
          <p class="note">关闭后只用快捷键 {displayShortcut("ctrl+alt+t")} 翻译选中的文字。</p>
        </Show>
        <Show when={!platform().selection}>
          <p class="note">当前系统暂不支持划词、替换原文、截图和朗读，可以输入文字或翻译剪贴板内容。</p>
        </Show>
        <Show
          when={platform().globalShortcut}
          fallback={<p class="note">Wayland 会话不支持全局快捷键，请从托盘菜单打开 Vela。</p>}
        >
          <label class="row">
            <span>翻译剪贴板快捷键</span>
            <input
              type="text"
              class="shortcut-input"
              autocomplete="off"
              spellcheck={false}
              placeholder={displayShortcut("ctrl+alt+shift+t")}
              value={clipboardShortcut()}
              onInput={(e) => setClipboardShortcut(e.currentTarget.value)}
              onBlur={() => save({ clipboardShortcut: clipboardShortcut().toLowerCase().replace(/\s+/g, "") })}
            />
          </label>
          <p class="note">复制文字后按这个快捷键，直接翻译剪贴板里的内容。取词不到时也可用这种方式。</p>
          <Show when={platform().screenshot}>
            <label class="row">
              <span>截图翻译快捷键</span>
              <input
                type="text"
                class="shortcut-input"
                autocomplete="off"
                spellcheck={false}
                placeholder={displayShortcut("ctrl+alt+s")}
                value={screenshotShortcut()}
                onInput={(e) => setScreenshotShortcut(e.currentTarget.value)}
                onBlur={() => save({ screenshotShortcut: screenshotShortcut().toLowerCase().replace(/\s+/g, "") })}
              />
            </label>
            <p class="note">按截图翻译快捷键框选屏幕区域，识别文字后翻译并盖回原位。</p>
          </Show>
        </Show>
        <div class="row update-row">
          <span>软件更新</span>
          <button type="button" class="secondary-btn" disabled={updateChecking() || updateInstalling()} onClick={checkForUpdates}>
            {updateChecking() ? "检查中…" : "检查更新"}
          </button>
        </div>
        <Show when={availableUpdate()}>
          <div class="update-available">
            <p>发现新版本 Vela {availableUpdate().version}</p>
            <pre>{availableUpdate().body?.trim() || "此版本没有附带更新说明。"}</pre>
            <button type="button" class="primary-btn" disabled={updateInstalling()} onClick={installAvailableUpdate}>
              确认下载并安装
            </button>
          </div>
        </Show>
        <Show when={updateMessage()}>
          <p class="note update-message" role="status">{updateMessage()}</p>
        </Show>
      </section>

      <section class="group">
        <h2>翻译</h2>
        <label class="row">
          <span>机器翻译</span>
          <select disabled={localOnly()} value={mtSource()} onChange={(e) => { setMtSource(e.currentTarget.value); save(); }}>
            <For each={MT_ENGINES}>{(engine) => <option value={engine.id}>{engine.label}</option>}</For>
          </select>
        </label>
        <Show when={mtSource() === "deepl"}>
          <div class="row">
            <span>DeepL Key</span>
            <Show
              when={!hasDeeplKey() || editingDeeplKey()}
              fallback={
                <button type="button" class="link-btn" onClick={() => setEditingDeeplKey(true)}>
                  已保存 · 更换
                </button>
              }
            >
              <input
                type="password"
                autocomplete="off"
                placeholder="DeepL API Key"
                value={deeplKey()}
                onInput={(e) => setDeeplKey(e.currentTarget.value)}
              />
            </Show>
          </div>
          <div class="row">
            <span></span>
            <span class="key-actions">
              <button type="button" class="primary-btn" disabled={deeplTesting()} onClick={saveDeepl}>
                {deeplTesting() ? "测试中…" : "保存并测试"}
              </button>
              <Show when={hasDeeplKey()}>
                <button type="button" class="link-btn danger" onClick={removeDeepl}>
                  移除 Key
                </button>
              </Show>
            </span>
          </div>
          <Show when={deeplMessage()}>
            <p class="note" role="status">{deeplMessage()}</p>
          </Show>
        </Show>
        <p class="note">{mtEngine(mtSource())?.note}</p>
        <label class="row">
          <span>风格</span>
          <select value={style()} onChange={(e) => { setStyle(e.currentTarget.value); save(); }}>
            <option value="none">自然</option>
            <option value="academic">学术</option>
            <option value="colloquial">口语</option>
            <option value="formal">正式</option>
            <option value="idiomatic">地道</option>
            <option value="literal">直译</option>
          </select>
        </label>
        <label class="row">
          <span>结果显示方式</span>
          <select value={displayMode()} onChange={(e) => { setDisplayMode(e.currentTarget.value); save(); }}>
            {DISPLAY_MODES.map((m) => (
              <option value={m.id}>{m.label}</option>
            ))}
          </select>
        </label>
        <p class="note">{displayNote(displayMode())}</p>
      </section>

      <section class="group">
        <h2>AI 翻译</h2>
        <label class="row">
          <span>使用</span>
          <select disabled={localOnly()} onChange={onServiceChange}>
            {/* 列表会整体更新，所以选中状态写在选项上，不写在 select 上 */}
            <option value={FREE_AI} selected={shownId() === FREE_AI}>免费 AI（B 站 Index-Translate）</option>
            <For each={profiles()}>
              {(p) => <option value={p.id} selected={shownId() === p.id}>{p.name}</option>}
            </For>
            <Show when={shownId() === "__new__"}>
              <option value="__new__" selected>新服务（未保存）</option>
            </Show>
            <option value="__add__">＋ 添加服务…</option>
          </select>
        </label>

        <Show
          when={form()}
          fallback={<p class="note">不需要配置。文字会发送到 index-translate.bilibili.com，请勿用于敏感内容。</p>}
        >
          <div class="engine-panel">
            <label class="row">
              <span>接口</span>
              <select value={form().kind} onChange={(e) => changeKind(e.currentTarget.value)}>
                <For each={AI_KINDS}>{(kind) => <option value={kind.id}>{kind.label}</option>}</For>
              </select>
            </label>
            <p class="note">{aiKind(form().kind).note}</p>
            <label class="row">
              <span>名称</span>
              <input
                type="text"
                autocomplete="off"
                placeholder={aiKind(form().kind).label}
                value={form().name}
                onInput={(e) => edit("name", e.currentTarget.value)}
              />
            </label>
            <label class="row">
              <span>地址</span>
              <input
                type="text"
                autocomplete="off"
                spellcheck={false}
                placeholder={aiKind(form().kind).url}
                value={form().baseUrl}
                onInput={(e) => edit("baseUrl", e.currentTarget.value)}
              />
            </label>
            <Show when={form().kind !== "ollama"}>
              <div class="row">
                <span>Key</span>
                <Show
                  when={!form().hasKey || editingAiKey()}
                  fallback={
                    <button type="button" class="link-btn" onClick={() => setEditingAiKey(true)}>
                      已保存 · 更换
                    </button>
                  }
                >
                  <input
                    type="password"
                    autocomplete="off"
                    placeholder="API Key"
                    value={aiKey()}
                    onInput={(e) => setAiKey(e.currentTarget.value)}
                  />
                </Show>
              </div>
            </Show>
            <label class="row">
              <span>模型</span>
              <input
                type="text"
                autocomplete="off"
                spellcheck={false}
                placeholder={form().kind === "ollama" ? "留空用第一个已安装的模型" : "模型名"}
                value={form().model}
                onInput={(e) => edit("model", e.currentTarget.value)}
              />
            </label>
            <div class="row">
              <span></span>
              <Show
                when={models().length > 0}
                fallback={
                  <button type="button" class="link-btn" disabled={Boolean(aiBusy())} onClick={loadModels}>
                    {aiBusy() === "models" ? "获取中…" : "获取模型列表"}
                  </button>
                }
              >
                <select
                  aria-label="从列表选择模型"
                  onChange={(e) => edit("model", e.currentTarget.value)}
                >
                  <option value="" disabled selected={!models().includes(form().model)}>
                    从 {models().length} 个模型中选择
                  </option>
                  <For each={models()}>
                    {(model) => <option value={model} selected={form().model === model}>{model}</option>}
                  </For>
                </select>
              </Show>
            </div>
            <p class="note">
              文字会发送到 {hostOf(form().baseUrl || aiKind(form().kind).url) || "这个地址"}。
              <Show when={form().kind !== "ollama"}>Key 加密保存在本机。</Show>
            </p>
            <div class="row">
              <span></span>
              <span class="key-actions">
                <button type="button" class="primary-btn" disabled={Boolean(aiBusy())} onClick={saveService}>
                  {aiBusy() === "test" ? "测试中…" : "保存并测试"}
                </button>
                <button type="button" class="link-btn danger" disabled={Boolean(aiBusy())} onClick={removeService}>
                  {form().id ? "删除" : "取消"}
                </button>
              </span>
            </div>
            <Show when={aiMessage()}>
              <p class="note update-message" role="status">{aiMessage()}</p>
            </Show>
          </div>
        </Show>
      </section>

      <section class="group">
        <button type="button" class="advanced-toggle" onClick={() => setAdvancedOpen(!advancedOpen())} aria-expanded={advancedOpen()}>
          {advancedOpen() ? "▾" : "▸"} 高级
        </button>
        <Show when={advancedOpen()}>
          <label class="row">
            <span>完全本地模式</span>
            <input
              type="checkbox"
              class="switch"
              checked={localOnly()}
              onChange={(e) => setLocalOnlyMode(e.currentTarget.checked)}
            />
          </label>
          <p class="note">开启后只用离线翻译和本机的 Ollama，不把文字发到其他地方。</p>

          <label class="row">
            <span>剪贴板有无法备份的内容时仍取词</span>
            <input
              type="checkbox"
              class="switch"
              checked={allowPartialClipboard()}
              onChange={(e) => { setAllowPartialClipboard(e.currentTarget.checked); save({ allowPartialClipboard: e.currentTarget.checked }); }}
            />
          </label>
          <p class="note">可能丢失剪贴板内容，默认关闭。</p>
        </Show>
      </section>
    </div>
  );
}

export default Settings;
