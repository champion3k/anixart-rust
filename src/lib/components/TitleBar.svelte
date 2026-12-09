<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { inTauri } from "$lib/api";

  const app = inTauri ? getCurrentWindow() : null;
</script>

{#if app}
  <div class="titlebar">
    <div class="brand" data-tauri-drag-region><span class="mark"></span><span>Anix</span></div>
    <div class="btns">
      <button title="Свернуть" onclick={() => app.minimize()}>
        <svg width="10" height="10" viewBox="0 0 10 10"><path d="M0 5h10" stroke="currentColor" stroke-width="1" /></svg>
      </button>
      <button title="Развернуть" onclick={() => app.toggleMaximize()}>
        <svg width="10" height="10" viewBox="0 0 10 10"><rect x="0.5" y="0.5" width="9" height="9" fill="none" stroke="currentColor" /></svg>
      </button>
      <button class="close" title="Закрыть" onclick={() => app.close()}>
        <svg width="10" height="10" viewBox="0 0 10 10"><path d="M0 0l10 10M10 0L0 10" stroke="currentColor" stroke-width="1" /></svg>
      </button>
    </div>
  </div>
{/if}

<style>
  .titlebar {
    height: var(--titlebar-h);
    display: flex;
    align-items: center;
    justify-content: space-between;
    -webkit-app-region: drag;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 8px;
    padding-left: 16px;
    font-weight: 800;
    font-size: 15px;
    letter-spacing: 0.02em;
  }
  .brand .mark {
    width: 18px;
    height: 18px;
    pointer-events: none;
    background: var(--accent);
    -webkit-mask: url(/anix-mark.svg) center / contain no-repeat;
    mask: url(/anix-mark.svg) center / contain no-repeat;
  }
  .brand span {
    background: var(--accent-grad);
    -webkit-background-clip: text;
    background-clip: text;
    color: transparent;
  }
  .btns {
    display: flex;
    -webkit-app-region: no-drag;
  }
  .btns button {
    width: 46px;
    height: var(--titlebar-h);
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--text-2);
    transition: background 0.12s ease, color 0.12s ease;
  }
  .btns button:hover {
    background: color-mix(in srgb, var(--text) 12%, transparent);
    color: var(--text);
  }
  .btns .close:hover {
    background: #e81123;
    color: #fff;
  }
  @media (pointer: coarse) {
    .titlebar {
      display: none;
    }
  }
</style>
