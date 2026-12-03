<script lang="ts">
  import { posterUrl, title, type Release } from "$lib/types";
  import { settings } from "$lib/stores/settings.svelte";

  let { r, big = false }: { r: Release; big?: boolean } = $props();
</script>

<a class="card" class:big href="/release/{r.id}" style="--img:url('{posterUrl(r)}')">
  <div class="img"></div>
  <div class="fade"></div>
  <div class="badges">
    {#if settings.value.showGradeBadges && (r.grade ?? 0) > 0}
      <span class="badge grade">{(r.grade ?? 0).toFixed(2)}</span>
    {/if}
    {#if r.is_adult}
      <span class="badge adult">18+</span>
    {/if}
  </div>
  <div class="t">{title(r)}</div>
</a>

<style>
  .card {
    position: relative;
    flex: 0 0 auto;
    width: var(--card-w);
    aspect-ratio: 16 / 9;
    border-radius: var(--radius);
    overflow: hidden;
    background: var(--bg-3);
    box-shadow: var(--shadow-sm);
    transition: transform 0.18s ease, box-shadow 0.18s ease;
  }
  .card.big {
    width: calc(var(--card-w) * 1.3);
  }
  .card:hover {
    transform: translateY(-3px) scale(1.03);
    box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 70%, transparent), var(--shadow);
    z-index: 2;
  }
  .img {
    position: absolute;
    inset: 0;
    background: var(--img) center / cover no-repeat;
    transition: transform 0.3s ease;
  }
  .card:hover .img {
    transform: scale(1.06);
  }
  .fade {
    position: absolute;
    inset: 0;
    background: linear-gradient(to top, rgba(0, 0, 0, 0.78) 0%, rgba(0, 0, 0, 0.12) 42%, transparent 65%);
  }
  .badges {
    position: absolute;
    top: 8px;
    left: 8px;
    display: flex;
    gap: 5px;
  }
  .t {
    position: absolute;
    left: 10px;
    right: 10px;
    bottom: 8px;
    font-weight: 600;
    font-size: 0.88em;
    line-height: 1.25;
    color: #fff;
    text-shadow: 0 1px 6px rgba(0, 0, 0, 0.7);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
</style>
