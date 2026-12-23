import { createSignal, onCleanup, onMount } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { platform, watchPlatform } from "./platform";
import "./tokens.css";
import "./bar.css";

function Bar() {
  const actions = () => (platform().speech ? "译 / 释 / 润 / 读" : "译 / 释 / 润");
  const [near, setNear] = createSignal(false);
  let ignoreUntil = 0;

  function openPanel() {
    if (Date.now() < ignoreUntil) return;
    // 只取词并打开结果卡，不自动跑译/释/润——等用户在卡片上点四个字之一。
    invoke("bar_pick", { action: "choose" });
  }

  onMount(() => {
    const unsubs = [watchPlatform()];
    listen("bar:show", () => {
      ignoreUntil = Date.now() + 180;
      invoke("bar_layout", { mode: "collapsed" });
    }).then((u) => unsubs.push(u));

    const onKey = (e) => {
      if (e.key === "Escape") invoke("bar_hide");
    };
    window.addEventListener("keydown", onKey);
    onCleanup(() => {
      window.removeEventListener("keydown", onKey);
      unsubs.forEach((u) => u());
    });
  });

  return (
    <div
      class="bar"
      classList={{ near: near() }}
      onMouseEnter={() => setNear(true)}
      onMouseLeave={() => setNear(false)}
    >
      <button
        type="button"
        class="bar-glyph"
        aria-label="打开 Vela，选择功能"
        title={`打开后选择：${actions()}`}
        onClick={openPanel}
      >
        <span class="bar-glyph-mark" aria-hidden="true">
          V
        </span>
      </button>
    </div>
  );
}

export default Bar;
