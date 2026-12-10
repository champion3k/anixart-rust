<script lang="ts">
  import type { Release } from "$lib/types";
  import Card from "./Card.svelte";

  let { title, items, href = "/catalog" }: { title: string; items: Release[]; href?: string } =
    $props();

  let el = $state<HTMLDivElement | null>(null);

  function wheel(e: WheelEvent) {
    if (!el || Math.abs(e.deltaY) <= Math.abs(e.deltaX)) return;
    el.scrollLeft += e.deltaY;
    e.preventDefault();
  }

  function nudge(dir: number) {
    el?.scrollBy({ left: dir * el.clientWidth * 0.8, behavior: "smooth" });
  }
</script>

<section class="rail">
  <header class="section-head">
    <h2>{title}</h2>
    <a {href}>
      Показать все
      <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"><path d="m9 6 6 6-6 6" /></svg>
    </a>
  </header>
  <div class="wrap">
    <button class="arrow left" onclick={() => nudge(-1)} aria-label="Назад">
      <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"><path d="m15 6-6 6 6 6" /></svg>
    </button>
    <div class="scroller scroll-x" bind:this={el} onwheel={wheel}>
      {#each items as r (r.id)}
        <Card {r} />
      {/each}
    </div>
    <button class="arrow right" onclick={() => nudge(1)} aria-label="Вперёд">
      <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"><path d="m9 6 6 6-6 6" /></svg>
    </button>
  </div>
</section>

<style>
  .rail {
    margin-bottom: 34px;
  }
  .wrap {
    position: relative;
  }
  .scroller {
    display: flex;
    gap: var(--gap);
    overflow-x: auto;
    scroll-behavior: smooth;
    padding: 4px 2px 10px;
  }
  .arrow {
    position: absolute;
    top: 50%;
    transform: translateY(-50%);
    z-index: 5;
    width: 38px;
    height: 38px;
    border-radius: 50%;
    display: none;
    align-items: center;
    justify-content: center;
    background: color-mix(in srgb, var(--bg-2) 75%, transparent);
    -webkit-backdrop-filter: blur(var(--blur-px));
    backdrop-filter: blur(var(--blur-px));
    border: 1px solid var(--border);
    color: var(--text);
    box-shadow: var(--shadow-sm);
  }
  .arrow.left {
    left: 6px;
  }
  .arrow.right {
    right: 6px;
  }
  .wrap:hover .arrow {
    display: inline-flex;
  }
  .arrow:hover {
    background: var(--bg-3);
  }
</style>
