<script lang="ts">
  import { onMount } from "svelte";
  import { startA4k, targetHeight, type A4kSession } from "$lib/player/anime4k";
  import { apiImageBase } from "$lib/api";

  const SRC =
    "https://test-videos.co.uk/vids/bigbuckbunny/mp4/h264/1080/Big_Buck_Bunny_1080_10s_5MB.mp4";

  let videoEl: HTMLVideoElement;
  let canvasEl: HTMLCanvasElement;
  let session: A4kSession | null = null;
  let status = $state("Загружаю 4K демо…");

  onMount(() => {
    (async () => {
      const base = await apiImageBase().catch(() => "");
      videoEl.crossOrigin = "anonymous";
      videoEl.src = base ? base + encodeURIComponent(SRC) : SRC;
      try {
        await videoEl.play();
      } catch {
        /* ждём кнопку */
      }
      session = await startA4k({
        video: videoEl,
        canvas: canvasEl,
        type: "balance",
        targetHeight: targetHeight("2160"),
        container: videoEl.parentElement,
      });
      status = session ? "2160p · Anime4K" : "2160p · исходник";
    })();
    return () => session?.stop();
  });
</script>

<svelte:head><title>4K демо — Anix</title></svelte:head>

<div class="page">
  <div class="stage">
    <video bind:this={videoEl} muted playsinline autoplay loop></video>
    <canvas bind:this={canvasEl}></canvas>
    <div class="badge">{status}</div>
  </div>
  <p class="hint">
    Демонстрация апскейла: исходник 3840×2160, Anime4K включён. В реальном плеере кнопка «2160p».
  </p>
</div>

<style>
  .page {
    min-height: calc(100vh - var(--titlebar-h) - var(--nav-h) - 40px);
    display: flex;
    flex-direction: column;
    background: #000;
    border-radius: 14px;
    overflow: hidden;
  }
  .stage {
    position: relative;
    flex: 1;
    min-height: 60vh;
    display: grid;
    place-items: center;
    overflow: hidden;
    background: #000;
  }
  video,
  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: contain;
  }
  canvas {
    pointer-events: none;
  }
  .badge {
    position: absolute;
    top: 14px;
    right: 16px;
    padding: 6px 12px;
    border-radius: 8px;
    background: var(--accent-grad);
    color: #fff;
    font-weight: 700;
    font-size: 0.82em;
    z-index: 3;
  }
  .hint {
    margin: 0;
    padding: 10px 16px;
    background: #000;
    color: #888;
    font-size: 0.82em;
  }
</style>
