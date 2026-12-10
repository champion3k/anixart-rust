<script lang="ts">
  import { apiHome, apiUhdList } from "$lib/api";
  import type { Home, Release } from "$lib/types";
  import Hero from "$lib/components/Hero.svelte";
  import Rail from "$lib/components/Rail.svelte";
  import PromoBanner from "$lib/components/PromoBanner.svelte";
  import { img } from "$lib/images";
  import { platform as tauriPlatform } from "@tauri-apps/plugin-os";

  const mobilePlatform = (() => {
    try {
      const p = tauriPlatform();
      return p === "android" || p === "ios";
    } catch {
      return /Android|iPhone|iPad|iPod/i.test(navigator.userAgent);
    }
  })();

  let data = $state<Home | null>(null);
  let uhd = $state<Release[]>([]);
  let uhdRow: HTMLElement | null = null;

  function scrollUhd(dir: number) {
    uhdRow?.scrollBy({ left: dir * (uhdRow.clientWidth * 0.8), behavior: "smooth" });
  }

  function wheelUhd(e: WheelEvent) {
    if (!uhdRow || Math.abs(e.deltaY) <= Math.abs(e.deltaX)) return;
    uhdRow.scrollLeft += e.deltaY;
    e.preventDefault();
  }
  let uhdLoading = $state(true);
  let error = $state<string | null>(null);
  let loading = $state(true);

  async function load() {
    loading = true;
    error = null;
    try {
      const d = await apiHome();
      const empty = (d.rails ?? []).every((r) => (r.items ?? []).length === 0);
      if (empty) {
        error = "Anixart API недоступен: включи VPN/прокси или смени сеть";
        data = null;
      } else {
        data = d;
      }
    } catch (e) {
      error = String(e);
    }
    loading = false;
  }

  async function loadUhd() {
    uhdLoading = true;
    try {
      uhd = await apiUhdList();
    } catch {
      uhd = [];
    }
    uhdLoading = false;
  }

  $effect(() => {
    load();
  });

  // 4K-рейл тянем фоном после главной; на телефонах апскейл недоступен, поэтому не грузим
  $effect(() => {
    if (loading || mobilePlatform) return;
    void (async () => {
      uhdLoading = true;
      try {
        uhd = await apiUhdList();
      } catch {
        uhd = [];
      }
      if (uhd.length === 0) {
        uhd = (data?.rails[1]?.items ?? []).slice(0, 6);
      }
      uhdLoading = false;
    })();
  });

  const promos = [
    {
      title: "Исекай",
      text: "Герои попадают в другие миры, получают новые силы и начинают приключения с чистого листа.",
      genre: "исэкай",
    },
    {
      title: "Сёнэн",
      text: "Динамичные истории про рост, соперничество, командную работу и битвы, где каждая арка поднимает ставки.",
      genre: "сёнен",
    },
    {
      title: "Романтика",
      text: "Тёплые, драматичные и трогательные истории о чувствах, выборе и отношениях между героями.",
      genre: "романтика",
    },
    {
      title: "Комедия",
      text: "Лёгкие и смешные истории, чтобы отдохнуть между серьёзными сюжетами.",
      genre: "комедия",
    },
  ];
</script>

<div class="home">
  {#if loading}
    <div class="skeleton hero-sk"></div>
    <div class="sk-rails">
      {#each Array(4) as _, i (i)}
        <div class="sk-row">
          <div class="skeleton sk-title"></div>
          <div class="sk-cards">
            {#each Array(9) as _, j (j)}
              <div class="skeleton sk-card"></div>
            {/each}
          </div>
        </div>
      {/each}
    </div>
  {:else if error}
    <div class="error glass">
      <p>Не удалось загрузить каталог</p>
      <code>{error}</code>
      <button class="pill accent" onclick={load}>Повторить</button>
    </div>
  {:else if data}
    {#if data.hero}
      <Hero r={data.hero} />
    {/if}
    <div class="rails">
      {#each data.rails as rail, i (rail.title)}
        <Rail title={rail.title} items={rail.items} />
        {#if i === 1}
          <PromoBanner {...promos[0]} />
        {/if}
        {#if i === 2}
          <PromoBanner {...promos[1]} />
        {/if}
        {#if i === 4}
          <PromoBanner {...promos[2]} />
        {/if}
        {#if i === 5}
          <PromoBanner {...promos[3]} />
          {#if !mobilePlatform}
            <div class="rail4k">
              <header class="section-head">
                <h2>В 4K</h2>
                <a class="uhd-all" href="/catalog?uhd=1">Показать все ›</a>
              </header>
              {#if uhdLoading}
                <div class="sk-cards">
                  {#each Array(6) as _, j (j)}
                    <div class="skeleton sk-card"></div>
                  {/each}
                </div>
              {:else if uhd.length}
                <div class="uhd-wrap">
                  <div class="uhd-row" bind:this={uhdRow} onwheel={wheelUhd}>
                    {#each uhd as r (r.id)}
                      <a class="uhd-card" href="/release/{r.id}">
                        <div class="img" style="background-image:url('{img(r.image || r.poster || "")}')"></div>
                        <div class="fade"></div>
                        <span class="badge uhdbadge">4K</span>
                        <div class="t">{r.title_ru || "—"}</div>
                      </a>
                    {/each}
                  </div>
                  <button class="uhd-arrow left" onclick={() => scrollUhd(-1)} aria-label="Назад">
                    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"><path d="m15 18-6-6 6-6" /></svg>
                  </button>
                  <button class="uhd-arrow right" onclick={() => scrollUhd(1)} aria-label="Вперёд">
                    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"><path d="m9 6 6 6-6 6" /></svg>
                  </button>
                </div>
              {:else}
                <p class="dim">В источниках пока нет нативного 1080p+ — но любой тайтл можно смотреть в 4K через Anime4K (⚙ в плеере)</p>
              {/if}
            </div>
          {/if}
        {/if}
      {/each}
    </div>
  {/if}
</div>

<style>
  .rails {
    padding: 10px 34px 60px;
  }
  .hero-sk {
    height: var(--hero-h);
    border-radius: 0;
  }
  .sk-rails {
    padding: 30px 34px;
    display: flex;
    flex-direction: column;
    gap: 36px;
  }
  .sk-title {
    height: 22px;
    width: 220px;
    margin-bottom: 14px;
  }
  .sk-cards {
    display: flex;
    gap: var(--gap);
    overflow: hidden;
  }
  .sk-card {
    flex: 0 0 auto;
    width: var(--card-w);
    aspect-ratio: 16 / 9;
  }
  .rail4k {
    margin-bottom: 34px;
  }
  .uhd-wrap {
    position: relative;
  }
  .uhd-row {
    display: flex;
    gap: var(--gap);
    overflow-x: auto;
    scroll-behavior: smooth;
    scrollbar-width: none;
    padding: 2px;
  }
  .uhd-row::-webkit-scrollbar {
    display: none;
  }
  .uhd-row .uhd-card {
    flex: 0 0 var(--card-w);
  }
  .uhd-arrow {
    position: absolute;
    top: 50%;
    transform: translateY(-50%);
    width: 34px;
    height: 34px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    color: #fff;
    background: rgba(0, 0, 0, 0.62);
    border: 1px solid rgba(255, 255, 255, 0.22);
    -webkit-backdrop-filter: blur(8px);
    backdrop-filter: blur(8px);
    opacity: 0;
    transition: opacity 0.15s ease, background 0.15s ease;
    z-index: 3;
  }
  .uhd-wrap:hover .uhd-arrow {
    opacity: 1;
  }
  .uhd-arrow:hover {
    background: rgba(0, 0, 0, 0.8);
  }
  .uhd-arrow.left {
    left: -8px;
  }
  .uhd-arrow.right {
    right: -8px;
  }
  .uhd-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(var(--card-w), 1fr));
    gap: var(--gap);
  }
  .uhd-card {
    position: relative;
    aspect-ratio: 16 / 9;
    border-radius: var(--radius);
    overflow: hidden;
    background: var(--bg-3);
    box-shadow: var(--shadow-sm);
    transition: transform 0.18s ease, box-shadow 0.18s ease;
  }
  .uhd-card:hover {
    transform: translateY(-3px) scale(1.02);
    box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 70%, transparent), var(--shadow);
  }
  .img {
    position: absolute;
    inset: 0;
    background: center / cover no-repeat;
  }
  .fade {
    position: absolute;
    inset: 0;
    background: linear-gradient(to top, rgba(0, 0, 0, 0.78), rgba(0, 0, 0, 0.1) 45%, transparent 65%);
  }
  .uhdbadge {
    position: absolute;
    top: 8px;
    right: 8px;
    background: var(--badge-4k, #8b5cf6);
    color: #fff;
  }
  .uhd-all {
    margin-left: auto;
    background: none;
    color: var(--text-2);
    font-size: 0.85em;
    font-weight: 600;
  }
  .uhd-all:hover {
    color: var(--accent);
  }
  .t {
    position: absolute;
    left: 10px;
    right: 10px;
    bottom: 8px;
    font-weight: 600;
    font-size: 0.88em;
    color: #fff;
    text-shadow: 0 1px 6px rgba(0, 0, 0, 0.7);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .dim {
    color: var(--text-2);
  }
  .error {
    margin: 80px auto;
    max-width: 560px;
    padding: 28px;
    border-radius: var(--radius-lg);
    display: flex;
    flex-direction: column;
    gap: 12px;
    align-items: center;
    text-align: center;
  }
  .error code {
    color: var(--text-2);
    font-size: 0.8em;
    word-break: break-all;
    user-select: text;
  }
</style>
