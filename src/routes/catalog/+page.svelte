<script lang="ts">
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { apiFilter, apiUhdMore } from "$lib/api";
  import type { Release } from "$lib/types";
  import Card from "$lib/components/Card.svelte";
  import { platform as tauriPlatform } from "@tauri-apps/plugin-os";

  const mobilePlatform = (() => {
    try {
      const p = tauriPlatform();
      return p === "android" || p === "ios";
    } catch {
      return /Android|iPhone|iPad|iPod/i.test(navigator.userAgent);
    }
  })();

  let statusId = $state<number | null>(null);
  let categoryId = $state<number | null>(null);
  let sort = $state<number>(3);
  let genres = $state<string[]>([]);
  let yearFrom = $state<number | null>(null);
  let yearTo = $state<number | null>(null);
  let query = $state("");

  let items = $state<Release[]>([]);
  let only4k = $state(false);
  let uhdItems = $state<Release[]>([]);
  let uhdLoading = $state(false);
  let uhdPage = 1;
  let uhdHasMore = true;
  let uhdMoreLoading = $state(false);
  let uhdLoaded = false;
  let page_ = $state(1);
  let loading = $state(true);
  let loadingMore = $state(false);
  let error = $state<string | null>(null);
  let hasMore = $state(true);

  const GENRES = [
    "экшен",
    "фэнтези",
    "приключения",
    "комедия",
    "романтика",
    "сёнен",
    "исэкай",
    "драма",
    "фантастика",
    "сверхъестественное",
    "спорт",
    "школа",
    "магия",
    "боевые искусства",
    "исторический",
    "детектив",
  ];

  const SORTS: { v: number; label: string }[] = [
    { v: 3, label: "Популярное" },
    { v: 1, label: "По рейтингу" },
    { v: 0, label: "По обновлению" },
    { v: 2, label: "По году" },
  ];

  const YEARS = Array.from({ length: 2026 - 1990 + 1 }, (_, i) => 2026 - i);

  // жанр из ссылки баннера категории (только при реальном изменении)
  const genreParam = $derived(page.url.searchParams.get("genre"));

  $effect(() => {
    const g = genreParam;
    const want = g ? [g] : [];
    if (genres.join("\u0000") !== want.join("\u0000")) {
      genres = want;
    }
  });

  $effect(() => {
    if (mobilePlatform) return;
    if (page.url.searchParams.get("uhd") === "1" && !only4k) {
      void toggle4k();
    }
  });

  async function load(reset: boolean) {
    if (only4k) {
      loading = false;
      loadingMore = false;
      return;
    }
    if (reset) {
      page_ = 1;
      hasMore = true;
      loading = true;
    } else {
      if (loadingMore || !hasMore) return;
      loadingMore = true;
    }
    error = null;
    try {
      const fresh = await apiFilter(page_, {
        statusId,
        categoryId,
        sort,
        genres,
        startYear: yearFrom,
        endYear: yearTo,
      });
      items = reset ? fresh : [...items, ...fresh];
      hasMore = fresh.length >= 20;
      page_ += 1;
    } catch (e) {
      error = String(e);
    }
    loading = false;
    loadingMore = false;
  }

  $effect(() => {
    void statusId;
    void categoryId;
    void sort;
    void genres;
    void yearFrom;
    void yearTo;
    // дебаунс: быстрые щелчки по фильтрам не бомбят API
    const t = setTimeout(() => load(true), 250);
    return () => clearTimeout(t);
  });

  // бесконечная лента
  let sentinel = $state<HTMLElement | null>(null);
  $effect(() => {
    const el = sentinel;
    if (!el) return;
    const io = new IntersectionObserver(
      (entries) => {
        if (entries[0].isIntersecting && !loading && !loadingMore && hasMore && !error) {
          load(false);
        }
      },
      { rootMargin: "600px" }
    );
    io.observe(el);
    return () => io.disconnect();
  });

  const activeFilters = $derived.by(() => {
    const chips: { label: string; clear: () => void }[] = [];
    if (statusId !== null) {
      const name = { 1: "Завершён", 2: "Выходит", 3: "Анонс" }[statusId] ?? String(statusId);
      chips.push({ label: name, clear: () => (statusId = null) });
    }
    if (categoryId !== null) {
      const name = { 1: "Сериал", 2: "Фильм", 3: "OVA", 6: "Спешл" }[categoryId] ?? String(categoryId);
      chips.push({ label: name, clear: () => (categoryId = null) });
    }
    for (const g of genres) {
      chips.push({ label: g, clear: () => (genres = genres.filter((x) => x !== g)) });
    }
    if (yearFrom !== null) chips.push({ label: `с ${yearFrom}`, clear: () => (yearFrom = null) });
    if (yearTo !== null) chips.push({ label: `по ${yearTo}`, clear: () => (yearTo = null) });
    return chips;
  });

  function toggleGenre(g: string) {
    genres = genres.includes(g) ? genres.filter((x) => x !== g) : [...genres, g];
  }

  function resetAll() {
    statusId = null;
    categoryId = null;
    genres = [];
    yearFrom = null;
    yearTo = null;
    sort = 3;
    if (genreParam) goto("/catalog");
  }

  async function loadUhdMore(pages = 1) {
    if (uhdMoreLoading || !uhdHasMore) return;
    uhdMoreLoading = true;
    const seen = new Set(uhdItems.map((r) => r.id));
    for (let i = 0; i < pages && uhdHasMore; i++) {
      try {
        const fresh = await apiUhdMore(uhdPage);
        uhdPage += 1;
        if (!fresh.length && i > 6) {
          /* пустые страницы бывают часто — не останавливаемся */
        }
        for (const r of fresh) {
          if (!seen.has(r.id)) {
            seen.add(r.id);
            uhdItems.push(r);
          }
        }
      } catch {
        uhdHasMore = false;
      }
    }
    uhdMoreLoading = false;
  }

  async function toggle4k() {
    only4k = !only4k;
    if (only4k && !uhdLoaded) {
      uhdLoading = true;
      uhdLoaded = true;
      await loadUhdMore(8);
      uhdLoading = false;
    }
  }

  const filtered = $derived.by(() => {
    const src = only4k ? uhdItems : items;
    const q = query.trim().toLowerCase();
    if (!q) return src;
    return src.filter((r) =>
      [r.title_ru, r.title_original, r.title_alt, r.genres]
        .filter(Boolean)
        .some((s) => (s as string).toLowerCase().includes(q))
    );
  });
</script>

<div class="catalog">
  <h1>Каталог</h1>

  <div class="filters">
    <input class="search" type="text" placeholder="Поиск по названию…" bind:value={query} />
    <select bind:value={statusId}>
      <option value={null}>Любой статус</option>
      <option value={1}>Завершён</option>
      <option value={2}>Выходит</option>
      <option value={3}>Анонс</option>
    </select>
    <select bind:value={categoryId}>
      <option value={null}>Любой тип</option>
      <option value={1}>Сериал</option>
      <option value={2}>Фильм</option>
      <option value={3}>OVA</option>
      <option value={6}>Спешл</option>
    </select>
    <div class="year">
      <select bind:value={yearFrom}>
        <option value={null}>Год от</option>
        {#each YEARS as y (y)}<option value={y}>{y}</option>{/each}
      </select>
      <span class="dash">—</span>
      <select bind:value={yearTo}>
        <option value={null}>до</option>
        {#each YEARS as y (y)}<option value={y}>{y}</option>{/each}
      </select>
    </div>
  </div>

  <div class="genres scroll-x">
    {#if !mobilePlatform}
      <button class="chip chip-4k" class:active={only4k} onclick={toggle4k}>
        {uhdLoading ? "4K…" : "4K"}
      </button>
    {/if}
    {#each GENRES as g (g)}
      <button class="chip" class:active={genres.includes(g)} onclick={() => toggleGenre(g)}>
        {g}
      </button>
    {/each}
  </div>

  <div class="sortrow">
    <div class="sorts">
      {#each SORTS as s (s.v)}
        <button class="chip" class:active={sort === s.v} onclick={() => (sort = s.v)}>
          {s.label}
        </button>
      {/each}
    </div>
    {#if activeFilters.length}
      <button class="reset" onclick={resetAll}>Сбросить всё ✕</button>
    {/if}
  </div>

  {#if activeFilters.length}
    <div class="active-genres">
      {#each activeFilters as f, i (i)}
        <span class="chip active">
          {f.label}
          <button onclick={f.clear} aria-label="Убрать фильтр">✕</button>
        </span>
      {/each}
    </div>
  {/if}

  {#if loading}
    <div class="grid">
      {#each Array(18) as _, i (i)}
        <div class="skeleton sk"></div>
      {/each}
    </div>
  {:else if error}
    <div class="error glass">
      <p>Ошибка загрузки</p>
      <code>{error}</code>
      <button class="pill accent" onclick={() => load(true)}>Повторить</button>
    </div>
  {:else}
    <div class="grid">
      {#each filtered as r (r.id)}
        <Card {r} />
      {/each}
    </div>
    {#if filtered.length === 0}
      <p class="empty">Ничего не найдено</p>
    {/if}
    {#if only4k}
      <div class="uhd-more">
        <button class="pill accent" onclick={() => loadUhdMore(10)} disabled={uhdMoreLoading}>
          {uhdMoreLoading ? "Ищу…" : "Показать ещё"}
        </button>
      </div>
    {/if}
    <div bind:this={sentinel} class="sentinel">
      {#if loadingMore}
        <span class="spin"></span>
      {:else if !hasMore}
        <span class="end">Это все результаты</span>
      {/if}
    </div>
  {/if}
</div>

<style>
  .catalog {
    padding: 26px 34px 60px;
  }
  h1 {
    font-size: 1.6em;
    font-weight: 800;
    margin-bottom: 18px;
  }
  .filters {
    display: flex;
    gap: 10px;
    margin-bottom: 12px;
    flex-wrap: wrap;
  }
  .search {
    flex: 1 1 260px;
    min-width: 220px;
  }
  select {
    width: 170px;
  }
  .year {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .year select {
    width: 120px;
  }
  .dash {
    color: var(--text-2);
  }
  .genres {
    display: flex;
    gap: 8px;
    margin-bottom: 12px;
    overflow-x: auto;
    padding-bottom: 2px;
  }
  .genres .chip {
    flex: 0 0 auto;
  }
  .chip-4k {
    background: color-mix(in srgb, #8b5cf6 22%, transparent);
    color: #fff;
    font-weight: 700;
  }
  .chip-4k.active {
    background: #8b5cf6;
  }
  .uhd-more {
    display: flex;
    justify-content: center;
    padding: 18px 0 8px;
  }
  .sortrow {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 12px;
  }
  .sorts {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  .reset {
    color: var(--text-2);
    font-size: 0.88em;
    padding: 6px 10px;
    border-radius: 8px;
    transition: color 0.15s ease, background 0.15s ease;
  }
  .reset:hover {
    color: #ff6b81;
    background: color-mix(in srgb, #ff6b81 12%, transparent);
  }
  .active-genres {
    display: flex;
    gap: 8px;
    margin-bottom: 16px;
    flex-wrap: wrap;
  }
  .active-genres .chip button {
    color: inherit;
    margin-left: 4px;
    opacity: 0.8;
  }
  .active-genres .chip button:hover {
    opacity: 1;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(var(--card-w), 1fr));
    gap: var(--gap);
  }
  .sk {
    width: 100%;
    aspect-ratio: 16 / 9;
  }
  .error {
    padding: 22px;
    border-radius: var(--radius);
    display: flex;
    flex-direction: column;
    gap: 10px;
    align-items: flex-start;
    max-width: 520px;
  }
  .error code {
    color: var(--text-2);
    font-size: 0.8em;
    user-select: text;
    word-break: break-all;
  }
  .empty {
    color: var(--text-2);
    padding: 40px 0;
    text-align: center;
  }
  .sentinel {
    display: flex;
    justify-content: center;
    padding: 26px 0 6px;
    color: var(--text-2);
    font-size: 0.85em;
  }
  .spin {
    width: 22px;
    height: 22px;
    border-radius: 50%;
    border: 2px solid color-mix(in srgb, var(--text) 22%, transparent);
    border-top-color: var(--text);
    animation: rot 0.8s linear infinite;
  }
  @keyframes rot {
    to {
      transform: rotate(360deg);
    }
  }
</style>
