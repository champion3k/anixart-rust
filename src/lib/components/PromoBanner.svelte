<script lang="ts">
  import { apiBanner, inTauri } from "$lib/api";
  import { BANNER_VIDEOS } from "$lib/banners";
  import { screenshotUrls, type Release } from "$lib/types";
  import Slideshow from "./Slideshow.svelte";

  let { title, text, genre }: { title: string; text: string; genre: string } = $props();

  let release = $state<Release | null>(null);
  let videoFailed = $state(false);

  const video = $derived(BANNER_VIDEOS[genre] ?? null);
  const images = $derived(release ? screenshotUrls(release).slice(0, 4) : []);

  $effect(() => {
    load();
  });

  async function load() {
    if (!inTauri) return;
    try {
      release = (await apiBanner(genre)).release;
    } catch {
      /* остаёмся на градиенте */
    }
  }
</script>

<a class="promo" href="/catalog?genre={genre}">
  {#if video && !videoFailed}
    <div class="media">
      <video src={video} autoplay muted loop playsinline onerror={() => (videoFailed = true)}></video>
    </div>
    <div class="shade"></div>
  {:else if images.length > 1}
    <div class="media"><Slideshow {images} interval={1600} fade={500} /></div>
    <div class="shade"></div>
  {:else if images.length === 1}
    <div class="media static" style="background-image:url('{images[0]}')"></div>
    <div class="shade"></div>
  {:else}
    <div class="art"></div>
  {/if}
  <div class="body">
    <h3>{title}</h3>
    <p>{text}</p>
    <span class="pill ghost small">Перейти в категорию</span>
  </div>
</a>

<style>
  .promo {
    position: relative;
    display: block;
    height: 225px;
    border-radius: var(--radius-lg);
    overflow: hidden;
    margin: 6px 0 34px;
    background: var(--bg-3);
    border: 1px solid var(--border);
    transition: transform 0.2s ease, box-shadow 0.2s ease;
  }
  .promo:hover {
    transform: translateY(-2px);
    box-shadow: var(--shadow);
  }
  .media {
    position: absolute;
    inset: 0;
    overflow: hidden;
    background: var(--bg-3);
  }
  .media video {
    position: absolute;
    inset: 0;
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
    filter: saturate(1.05);
  }
  .media.static {
    background-position: center 22%;
    background-size: cover;
    filter: saturate(1.05);
  }
  .art {
    position: absolute;
    inset: 0;
    background:
      radial-gradient(120% 160% at 85% 10%, color-mix(in srgb, var(--accent) 30%, transparent), transparent 60%),
      radial-gradient(100% 140% at 10% 90%, color-mix(in srgb, var(--accent-2) 26%, transparent), transparent 55%),
      repeating-linear-gradient(135deg, color-mix(in srgb, var(--text) 4%, transparent) 0 2px, transparent 2px 14px);
  }
  .shade {
    position: absolute;
    inset: 0;
    background:
      linear-gradient(to right, color-mix(in srgb, var(--bg) 92%, transparent) 0%, color-mix(in srgb, var(--bg) 55%, transparent) 38%, color-mix(in srgb, var(--bg) 8%, transparent) 75%),
      linear-gradient(to top, color-mix(in srgb, var(--bg) 65%, transparent), transparent 40%);
  }
  .body {
    position: absolute;
    left: 30px;
    top: 50%;
    transform: translateY(-50%);
    max-width: 480px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  h3 {
    font-size: clamp(24px, 3vw, 38px);
    font-weight: 900;
    text-transform: uppercase;
    letter-spacing: 0.02em;
    text-shadow: 0 2px 20px rgba(0, 0, 0, 0.5);
  }
  p {
    margin: 0;
    color: color-mix(in srgb, var(--text) 80%, transparent);
    font-size: 0.95em;
    line-height: 1.5;
    text-shadow: 0 1px 12px rgba(0, 0, 0, 0.55);
  }
  .small {
    align-self: flex-start;
    padding: 9px 18px;
    font-size: 0.88em;
  }
</style>
