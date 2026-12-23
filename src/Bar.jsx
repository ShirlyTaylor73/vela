import { createSignal, onCleanup, onMount } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import "./tokens.css";
import "./bar.css";

function Bar() {
  const [near, setNear] = createSignal(false);
  let ignoreUntil = 0;

  function openPanel() {
    if (Date.now() < ignoreUntil) return;
    // 点开就翻译；释 / 润 / 读在结果卡顶部切换。
    invoke("bar_pick", { action: "translate" });
  }

  onMount(() => {
    const unsubs = [];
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
        aria-label="用 Vela 翻译"
        title="翻译"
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
