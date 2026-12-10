<script lang="ts">
  import { goto } from "$app/navigation";
  import { apiRandom } from "$lib/api";
  import {
    posterUrl,
    screenshotUrls,
    title,
    type Release,
  } from "$lib/types";
  import Slideshow from "./Slideshow.svelte";
  import { img } from "$lib/images";

  let { r }: { r: Release } = $props();

  let fav = $state(false);
  let rolling = $state(false);

  const shots = $derived(screenshotUrls(r).map((u) => img(u)));
  const backdrop = $derived(shots[0] || posterUrl(r));

  async function lucky() {
    if (rolling) return;
    rolling = true;
    try {
      const nr = await apiRandom();
      await goto(`/release/${nr.id}`);
    } catch {
      /* ignore */
    }
    rolling = false;
  }
</script>

<section class="hero" style="--poster:url('{posterUrl(r)}')">
  <div class="stage">
    {#if shots.length > 1}
      <div class="anim"><Slideshow images={shots} interval={5000} fade={900} /></div>
    {:else}
      <div class="bg" style="--img:url('{backdrop}')"></div>
    {/if}
  </div>
  <div class="shade"></div>

  <div class="grid">
    <div class="content">
      <h1 class="logo" title={title(r)}>{title(r)}</h1>
      {#if r.title_original && r.title_original !== title(r)}
        <div class="sub">{r.title_original}</div>
      {/if}
      <div class="meta">
        {#if (r.grade ?? 0) > 0}
          <span class="badge grade">{(r.grade ?? 0).toFixed(2)}</span>
        {/if}
        {#if r.year}<span class="mchip">{r.year}</span>{/if}
        {#if r.category?.name}<span class="mchip">{r.category.name}</span>{/if}
        {#if r.episodes_total}
          <span class="mchip">{r.episodes_released ?? 0} / {r.episodes_total} эп.</span>
        {/if}
        {#if r.duration}<span class="mchip">{r.duration} мин</span>{/if}
      </div>
      <div class="actions">
        <a class="pill primary" href="/release/{r.id}/watch">
          <svg width="12" height="12" viewBox="0 0 24 24" fill="currentColor"><path d="M8 5v14l11-7z" /></svg>
          Смотреть сейчас
        </a>
        <button class="pill ghost" class:fav onclick={() => (fav = !fav)} title="В избранное">
          <svg width="14" height="14" viewBox="0 0 24 24" fill={fav ? "currentColor" : "none"} stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M12 21c-4.8-3.5-9-6.8-9-11a5 5 0 0 1 9-3 5 5 0 0 1 9 3c0 4.2-4.2 7.5-9 11Z" /></svg>
          {fav ? "В избранном" : "В избранное"}
        </button>
        <a class="pill ghost" href="/release/{r.id}">
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="12" cy="12" r="9" /><path d="M12 11v5M12 7.5v.5" /></svg>
          Подробнее
        </a>
        <button class="round" onclick={lucky} disabled={rolling} title="Случайный тайтл">
          {#if rolling}
            <span class="spin"></span>
          {:else}
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><rect x="3" y="3" width="18" height="18" rx="4" /><circle cx="8.5" cy="8.5" r="1.4" fill="currentColor" stroke="none" /><circle cx="15.5" cy="15.5" r="1.4" fill="currentColor" stroke="none" /><circle cx="15.5" cy="8.5" r="1.4" fill="currentColor" stroke="none" /><circle cx="8.5" cy="15.5" r="1.4" fill="currentColor" stroke="none" /><circle cx="12" cy="12" r="1.4" fill="currentColor" stroke="none" /></svg>
          {/if}
        </button>
      </div>
    </div>

    <div class="posterbox" aria-hidden="true">
      <div class="p"></div>
    </div>
  </div>

  <div class="aurora"></div>
</section>

<style>
  .hero {
    position: relative;
    height: var(--hero-h);
    margin-top: calc(-1 * var(--nav-h));
    overflow: hidden;
  }
  .stage {
    position: absolute;
    inset: 0;
    padding: 0;
    border: 0;
    background: none;
    text-align: left;
  }
  .stage.clickable {
    cursor: pointer;
  }
  .bgvid {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    filter: saturate(1.05);
  }
  .anim {
    animation: heroZoom 22s ease-in-out infinite alternate;
    transform-origin: 50% 50%;
  }
  @keyframes heroZoom {
    from {
      transform: scale(1);
    }
    to {
      transform: scale(1.06);
    }
  }
  .bg {
    position: absolute;
    inset: 0;
    background: var(--img) center 18% / cover no-repeat;
    filter: brightness(0.9) saturate(1.08);
    animation: kenburns 26s ease-in-out infinite alternate;
  }
  @keyframes kenburns {
    from {
      transform: scale(1.02) translateX(0);
    }
    to {
      transform: scale(1.1) translateX(-1.5%);
    }
  }
  .anim {
    position: absolute;
    inset: 0;
  }
  .shade {
    position: absolute;
    inset: 0;
    background:
      linear-gradient(to top, var(--bg) 2%, color-mix(in srgb, var(--bg) 45%, transparent) 36%, transparent 64%),
      linear-gradient(to right, color-mix(in srgb, var(--bg) 90%, transparent) 0%, color-mix(in srgb, var(--bg) 35%, transparent) 48%, color-mix(in srgb, var(--bg) 5%, transparent) 78%);
    pointer-events: none;
  }
  .grid {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 40px;
    padding: 0 34px 34px;
    pointer-events: none;
  }
  .grid :global(.pill),
  .grid .round {
    pointer-events: auto;
  }
  .content {
    max-width: 660px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .logo {
    font-weight: 900;
    font-size: clamp(28px, 3.6vw, 50px);
    line-height: 1.06;
    letter-spacing: 0.01em;
    text-shadow: 0 4px 34px rgba(0, 0, 0, 0.6);
    display: -webkit-box;
    -webkit-line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
    max-height: 3.4em;
  }
  .sub {
    color: var(--text-2);
    font-size: 0.95em;
    margin-top: -6px;
  }
  .meta {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }
  .mchip {
    display: inline-flex;
    padding: 6px 12px;
    border-radius: 999px;
    font-size: 0.85em;
    font-weight: 600;
    color: color-mix(in srgb, var(--text) 92%, transparent);
    background: color-mix(in srgb, var(--bg) 55%, transparent);
    border: 1px solid color-mix(in srgb, var(--text) 12%, transparent);
    -webkit-backdrop-filter: blur(var(--blur-px));
    backdrop-filter: blur(var(--blur-px));
  }
  .badge.grade {
    font-size: 12px;
    padding: 6px 10px;
    border-radius: 10px;
  }
  .actions {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 6px;
    flex-wrap: wrap;
  }
  .pill[disabled] {
    opacity: 0.5;
    cursor: default;
  }
  .pill.fav {
    color: color-mix(in srgb, var(--accent) 80%, var(--text));
    border: 1px solid color-mix(in srgb, var(--accent) 45%, transparent);
    background: color-mix(in srgb, var(--accent) 12%, transparent);
  }
  .round {
    width: 42px;
    height: 42px;
    border-radius: 50%;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--text-2);
    background: color-mix(in srgb, var(--text) 8%, transparent);
    transition: color 0.15s ease, background 0.15s ease, transform 0.3s ease;
  }
  .round:hover {
    color: var(--text);
    background: color-mix(in srgb, var(--text) 16%, transparent);
    transform: rotate(18deg);
  }
  .spin {
    width: 14px;
    height: 14px;
    border-radius: 50%;
    border: 2px solid color-mix(in srgb, var(--text) 30%, transparent);
    border-top-color: var(--text);
    animation: rot 0.8s linear infinite;
  }
  @keyframes rot {
    to {
      transform: rotate(360deg);
    }
  }
  .posterbox {
    align-self: center;
    flex: 0 0 auto;
    padding-right: 26px;
    pointer-events: none;
  }
  .p {
    width: 205px;
    aspect-ratio: 2 / 3;
    border-radius: var(--radius-lg);
    background: var(--poster) center / cover no-repeat, var(--bg-3);
    box-shadow:
      0 0 0 1px color-mix(in srgb, var(--accent) 55%, transparent),
      0 18px 50px rgba(0, 0, 0, 0.55),
      0 0 44px color-mix(in srgb, var(--accent) 28%, transparent);
    animation: floaty 7s ease-in-out infinite;
  }
  @keyframes floaty {
    0%,
    100% {
      transform: translateY(0);
    }
    50% {
      transform: translateY(-9px);
    }
  }
  .aurora {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 2px;
    background: var(--accent-grad);
    box-shadow: 0 0 16px 2px color-mix(in srgb, var(--accent) 55%, transparent);
    opacity: 0.95;
  }
  @media (max-width: 1050px) {
    .posterbox {
      display: none;
    }
  }
</style>
