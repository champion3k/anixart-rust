<script lang="ts">
  import { fade } from "svelte/transition";

  let {
    images,
    caption = "",
    index = $bindable(),
    onclose,
  }: { images: string[]; caption?: string; index: number | null; onclose: () => void } = $props();

  let zoom = $state(1);
  let panX = $state(0);
  let panY = $state(0);
  let cover = $state(false);
  let dragging = $state(false);
  let playing = $state(false);
  let startX = 0;
  let startY = 0;
  let baseX = 0;
  let baseY = 0;

  const open = $derived(index !== null && images.length > 0);
  const src = $derived(index !== null ? images[index] : "");
  const MAX_Z = 6;

  function clampPan() {
    if (zoom <= 1) {
      panX = 0;
      panY = 0;
      return;
    }
    const lim = (zoom - 1) * 55;
    panX = Math.max(-lim, Math.min(lim, panX));
    panY = Math.max(-lim, Math.min(lim, panY));
  }

  function go(delta: number) {
    if (index === null) return;
    const n = images.length;
    index = (index + delta + n) % n;
    zoom = 1;
    panX = 0;
    panY = 0;
  }

  function setZoom(z: number, cx = 0, cy = 0) {
    const prev = zoom;
    zoom = Math.max(1, Math.min(MAX_Z, z));
    if (zoom === prev) return;
    if (zoom > 1 && prev > 1) {
      panX = panX * (zoom / prev) - (cx * (zoom - prev)) / prev;
      panY = panY * (zoom / prev) - (cy * (zoom - prev)) / prev;
    } else {
      panX = 0;
      panY = 0;
    }
    clampPan();
  }

  function onWheel(e: WheelEvent) {
    if (index === null) return;
    e.preventDefault();
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const cx = ((e.clientX - rect.left) / rect.width) * 100 - 50;
    const cy = ((e.clientY - rect.top) / rect.height) * 100 - 50;
    const factor = e.deltaY < 0 ? 1.18 : 1 / 1.18;
    setZoom(zoom * factor, cx, cy);
  }

  function onDown(e: PointerEvent) {
    if (zoom <= 1) return;
    dragging = true;
    startX = e.clientX;
    startY = e.clientY;
    baseX = panX;
    baseY = panY;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }

  function onMove(e: PointerEvent) {
    if (!dragging) return;
    panX = baseX + (e.clientX - startX);
    panY = baseY + (e.clientY - startY);
    clampPan();
  }

  function onUp(e: PointerEvent) {
    dragging = false;
    (e.currentTarget as HTMLElement)?.releasePointerCapture?.(e.pointerId);
  }

  function onDbl(e: MouseEvent) {
    if (zoom > 1) {
      zoom = 1;
      panX = 0;
      panY = 0;
    } else {
      const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
      const cx = ((e.clientX - rect.left) / rect.width) * 100 - 50;
      const cy = ((e.clientY - rect.top) / rect.height) * 100 - 50;
      setZoom(2.5, cx, cy);
    }
  }

  function keydown(e: KeyboardEvent) {
    if (index === null) return;
    if (e.key === "Escape") onclose();
    else if (e.key === "ArrowRight") go(1);
    else if (e.key === "ArrowLeft") go(-1);
    else if (e.key === "+" || e.key === "=") setZoom(zoom * 1.25);
    else if (e.key === "-") setZoom(zoom / 1.25);
    else if (e.key === "0") {
      zoom = 1;
      panX = 0;
      panY = 0;
    } else if (e.code === "Space") {
      e.preventDefault();
      playing = !playing;
    }
  }

  async function toggleOsFullscreen() {
    try {
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      const app = getCurrentWindow();
      await app.setFullscreen(!(await app.isFullscreen()));
    } catch {
      /* вне Tauri */
    }
  }

  $effect(() => {
    if (!playing || index === null) return;
    const t = setInterval(() => go(1), 3000);
    return () => clearInterval(t);
  });
</script>

<svelte:window onkeydown={keydown} />

{#if open}
  <div class="lb" transition:fade={{ duration: 130 }} role="dialog" aria-label="Просмотр кадров">
    <div class="counter">{(index ?? 0) + 1} / {images.length}</div>

    <div class="tools">
      <button class="tbtn" onclick={() => setZoom(zoom * 1.25)} title="Приблизить (+)">
        <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><circle cx="11" cy="11" r="7" /><path d="m20 20-3.5-3.5M8.5 11h5M11 8.5v5" /></svg>
      </button>
      <button class="tbtn" class:on={playing} onclick={() => (playing = !playing)} title="Слайдшоу (пробел)">
        {#if playing}
          <svg width="15" height="15" viewBox="0 0 24 24" fill="currentColor"><rect x="5" y="4" width="5" height="16" rx="1" /><rect x="14" y="4" width="5" height="16" rx="1" /></svg>
        {:else}
          <svg width="15" height="15" viewBox="0 0 24 24" fill="currentColor"><path d="M8 5v14l11-7z" /></svg>
        {/if}
      </button>
      <button class="tbtn" onclick={toggleOsFullscreen} title="Полный экран">
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="M8 3H5a2 2 0 0 0-2 2v3M16 3h3a2 2 0 0 1 2 2v3M8 21H5a2 2 0 0 1-2-2v-3M16 21h3a2 2 0 0 0 2-2v-3" /></svg>
      </button>
      <button class="tbtn" class:on={cover} onclick={() => (cover = !cover)} title="Вписать / Заполнить">
        <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><rect x="3" y="5" width="18" height="14" rx="2" /><path d="M3 9h18" /></svg>
      </button>
      <button class="tbtn" onclick={onclose} title="Закрыть (Esc)">
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="M18 6 6 18M6 6l12 12" /></svg>
      </button>
    </div>

    <div
      class="stage"
      class:grab={zoom > 1}
      class:dragging
      onwheel={onWheel}
      onpointerdown={onDown}
      onpointermove={onMove}
      onpointerup={onUp}
      ondblclick={onDbl}
    >
      <img
        {src}
        alt="Кадр {(index ?? 0) + 1}"
        draggable="false"
        class:cover
        style="transform: translate({panX}px, {panY}px) scale({zoom});"
      />
    </div>
    <div class="caption">Кадр {(index ?? 0) + 1}{caption ? ` — ${caption}` : ""}</div>

    {#if images.length > 1}
      <button class="nav left" onclick={() => go(-1)} aria-label="Предыдущий">
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round"><path d="m15 6-6 6 6 6" /></svg>
      </button>
      <button class="nav right" onclick={() => go(1)} aria-label="Следующий">
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round"><path d="m9 6 6 6-6 6" /></svg>
      </button>
    {/if}

    {#if images.length > 1}
      <div class="thumbs scroll-x">
        {#each images as u, i (u)}
          <button class="thumb" class:on={i === index} onclick={() => { index = i; zoom = 1; panX = 0; panY = 0; }}>
            <img src={u} alt="" loading="lazy" draggable="false" />
          </button>
        {/each}
      </div>
    {/if}
  </div>
{/if}

<style>
  .lb {
    position: fixed;
    inset: 0;
    z-index: 200;
    background: rgba(5, 5, 9, 0.68);
  }
  .stage {
    position: absolute;
    inset: 54px 100px 128px;
    display: flex;
    align-items: center;
    justify-content: center;
    overflow: hidden;
    touch-action: none;
    cursor: default;
  }
  .stage.grab {
    cursor: grab;
  }
  .stage.dragging {
    cursor: grabbing;
  }
  .stage img {
    max-width: 100%;
    max-height: 100%;
    object-fit: contain;
    border-radius: 6px;
    box-shadow: 0 24px 80px rgba(0, 0, 0, 0.55);
    user-select: none;
    transition: transform 0.12s ease-out;
    will-change: transform;
  }
  .stage img.cover {
    width: 100%;
    height: 100%;
    max-height: none;
    object-fit: cover;
  }
  .dragging .stage :global(img) {
    transition: none;
  }
  .counter {
    position: absolute;
    top: 20px;
    left: 22px;
    color: rgba(255, 255, 255, 0.9);
    font-weight: 700;
    font-variant-numeric: tabular-nums;
    z-index: 3;
  }
  .tools {
    position: absolute;
    top: 14px;
    right: 16px;
    z-index: 4;
    display: flex;
    gap: 6px;
  }
  .tbtn {
    width: 40px;
    height: 40px;
    border-radius: 12px;
    color: #fff;
    background: rgba(0, 0, 0, 0.4);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    transition: background 0.15s ease, transform 0.15s ease, color 0.15s ease;
  }
  .tbtn:hover {
    background: var(--accent);
    transform: translateY(-1px);
  }
  .tbtn.on {
    background: var(--accent-grad);
  }
  .caption {
    position: absolute;
    bottom: 96px;
    left: 0;
    right: 0;
    text-align: center;
    color: rgba(255, 255, 255, 0.85);
    font-size: 0.9em;
    z-index: 3;
    user-select: none;
  }
  .nav {
    position: absolute;
    top: 50%;
    transform: translateY(-50%);
    z-index: 4;
    width: 44px;
    height: 56px;
    border-radius: 12px;
    color: #fff;
    background: rgba(0, 0, 0, 0.4);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    transition: background 0.15s ease, transform 0.15s ease;
  }
  .nav:hover {
    background: var(--accent);
    transform: translateY(-50%) scale(1.05);
  }
  .nav.left {
    left: 34px;
  }
  .nav.right {
    right: 34px;
  }
  .thumbs {
    position: absolute;
    bottom: 18px;
    left: 50%;
    transform: translateX(-50%);
    max-width: min(74vw, 980px);
    display: flex;
    gap: 6px;
    padding: 6px;
    z-index: 4;
  }
  .thumb {
    flex: 0 0 auto;
    width: 92px;
    aspect-ratio: 16 / 9;
    border-radius: 8px;
    overflow: hidden;
    padding: 0;
    border: 2px solid transparent;
    opacity: 0.7;
    background: rgba(0, 0, 0, 0.4);
    transition: opacity 0.15s ease, border-color 0.15s ease, transform 0.15s ease;
  }
  .thumb img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .thumb:hover {
    opacity: 1;
    transform: translateY(-2px);
  }
  .thumb.on {
    opacity: 1;
    border-color: var(--accent);
  }
</style>
