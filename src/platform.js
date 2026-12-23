import { createSignal } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export const IS_MAC = navigator.userAgent.includes("Macintosh");

// 后端的 get_platform_info；取到之前先按「全部支持」显示，与 Windows 一致。
const [platform, setPlatform] = createSignal({
  os: "",
  selection: true,
  writeback: true,
  screenshot: true,
  speech: true,
  globalShortcut: true,
  needsAccessibility: false,
});

export { platform };

export function refreshPlatform() {
  return invoke("get_platform_info")
    .then((info) => info && setPlatform(info))
    .catch(() => {});
}

/** 读一次平台信息，并在 macOS 授权状态变化时刷新。返回取消监听的函数。 */
export function watchPlatform() {
  refreshPlatform();
  const unlisten = listen("accessibility-changed", refreshPlatform);
  return () => unlisten.then((stop) => stop());
}
