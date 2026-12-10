<script lang="ts">
  import { apiHdShots, apiRelease } from "$lib/api";
  import { posterUrl, screenshotUrls, title, type Release } from "$lib/types";
  import Lightbox from "$lib/components/Lightbox.svelte";

  let { params }: { params: { id: string } } = $props();

  let data = $state<Release | null>(null);
  let error = $state<string | null>(null);
  let loading = $state(true);
  let lbIndex = $state<number | null>(null);
  let hdShots = $state<string[]>([]);

  async function load(id: string) {
    loading = true;
    error = null;
    data = null;
    hdShots = [];
    try {
      data = await apiRelease(Number(id));
      // HD-кадры с Shikimori в фоне; при неудаче остаёмся на кадрах Anixart
      apiHdShots(data.title_original ?? "", data.title_ru ?? "")
        .then((list) => {
          if (list.length) hdShots = list;
        })
        .catch(() => {});
    } catch (e) {
      error = String(e);
    }
    loading = false;
  }

  $effect(() => {
    load(params.id);
  });

  const shots = $derived.by(() => {
    if (hdShots.length) return hdShots;
    return data ? screenshotUrls(data) : [];
  });
  const grade = $derived((data?.grade ?? 0) > 0 ? (data!.grade as number).toFixed(2) : null);
</script>

<div class="release">
  {#if loading}
    <div class="head">
      <div class="skeleton poster-sk"></div>
      <div class="meta">
        <div class="skeleton t-sk"></div>
        <div class="skeleton t-sk2"></div>
        <div class="skeleton d-sk"></div>
        <div class="skeleton d-sk"></div>
      </div>
    </div>
  {:else if error}
    <div class="error glass"><p>Не удалось загрузить релиз</p><code>{error}</code><a class="pill ghost" href="/">Назад</a></div>
  {:else if data}
    <div class="head">
      <a class="poster" href="/" style="--img:url('{posterUrl(data)}')">
        <img src={posterUrl(data)} alt={title(data)} loading="lazy" />
      </a>
      <div class="meta">
        <h1>{title(data)}</h1>
        {#if data.title_original}
          <div class="orig">{data.title_original}</div>
        {/if}
        <div class="chips">
          {#if grade}<span class="badge grade big">{grade}</span>{/if}
          {#if data.year}<span class="chip">{data.year}</span>{/if}
          {#if data.category?.name}<span class="chip">{data.category.name}</span>{/if}
          {#if data.status?.name}<span class="chip">{data.status.name}</span>{/if}
          {#if data.episodes_total}
            <span class="chip">Эпизоды: {data.episodes_released ?? 0} / {data.episodes_total}</span>
          {/if}
          {#if data.duration}<span class="chip">{data.duration} мин</span>{/if}
          {#if data.is_adult}<span class="badge adult">18+</span>{/if}
        </div>
        {#if data.genres}
          <div class="genres">{data.genres}</div>
        {/if}
        {#if data.description}
          <p class="desc">{data.description}</p>
        {/if}
        <div class="actions">
          <a class="pill accent" href="/release/{data.id}/watch">
            <svg width="12" height="12" viewBox="0 0 24 24" fill="currentColor"><path d="M8 5v14l11-7z" /></svg>
            Смотреть
          </a>
          <span class="chip">Кодик-плеер откроется во встроенном окне</span>
        </div>
      </div>
    </div>

    {#if shots.length}
      <h2>Кадры</h2>
      <div class="shots">
        {#each shots as s, i (i)}
          <button class="shot" onclick={() => (lbIndex = i)} title="Открыть кадр {i + 1}">
            <img src={s} alt="Кадр {i + 1}" loading="lazy" />
          </button>
        {/each}
      </div>
    {/if}
  {/if}

  <Lightbox images={shots} caption={data ? title(data) : ""} bind:index={lbIndex} onclose={() => (lbIndex = null)} />
</div>

<style>
  .release {
    padding: 10px 34px 60px;
  }
  .head {
    display: flex;
    gap: 30px;
    padding: 20px 0 30px;
  }
  .poster {
    flex: 0 0 230px;
    aspect-ratio: 2 / 3;
    border-radius: var(--radius);
    overflow: hidden;
    box-shadow: var(--shadow);
    background: var(--bg-3);
  }
  .poster img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .poster:hover img {
    filter: brightness(1.08);
  }
  .meta {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding-top: 8px;
  }
  h1 {
    font-size: clamp(24px, 3vw, 40px);
    font-weight: 900;
    line-height: 1.12;
  }
  .orig {
    color: var(--text-2);
    margin-top: -6px;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
  }
  .badge.big {
    font-size: 13px;
    padding: 5px 10px;
    border-radius: 10px;
  }
  .genres {
    color: var(--text-2);
    font-size: 0.92em;
  }
  .desc {
    color: color-mix(in srgb, var(--text) 86%, transparent);
    line-height: 1.65;
    max-width: 760px;
    user-select: text;
  }
  .actions {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 6px;
  }
  .actions .chip {
    color: var(--text-2);
    font-size: 0.85em;
  }
  h2 {
    font-size: 1.15em;
    font-weight: 800;
    margin: 10px 0 14px;
  }
  .shots {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
    gap: var(--gap);
  }
  .shot {
    padding: 0;
    border-radius: var(--radius);
    overflow: hidden;
    background: var(--bg-3);
    display: block;
    cursor: zoom-in;
  }
  .shot img {
    width: 100%;
    aspect-ratio: 16 / 9;
    object-fit: cover;
    display: block;
    transition: transform 0.2s ease;
  }
  .shot:hover img {
    transform: scale(1.04);
  }
  .poster-sk {
    flex: 0 0 230px;
    aspect-ratio: 2 / 3;
  }
  .t-sk {
    height: 34px;
    width: 70%;
  }
  .t-sk2 {
    height: 22px;
    width: 40%;
  }
  .d-sk {
    height: 14px;
    width: 90%;
  }
  .error {
    margin-top: 40px;
    padding: 26px;
    border-radius: var(--radius-lg);
    display: flex;
    flex-direction: column;
    gap: 12px;
    align-items: flex-start;
    max-width: 560px;
  }
  .error code {
    color: var(--text-2);
    font-size: 0.8em;
    user-select: text;
    word-break: break-all;
  }
  @media (pointer: coarse) {
    .release {
      padding-top: 10px;
    }
    .head {
      gap: 16px;
      padding: 10px 0 22px;
    }
    .poster,
    .poster-sk {
      flex: 0 0 118px;
    }
    .meta {
      gap: 10px;
      padding-top: 0;
    }
    h1 {
      font-size: 1.4em;
      line-height: 1.18;
    }
    .orig {
      font-size: 0.85em;
      margin-top: -4px;
    }
    .genres,
    .desc {
      font-size: 0.88em;
      line-height: 1.55;
    }
    .actions {
      flex-wrap: wrap;
      gap: 8px;
      margin-top: 2px;
    }
    .actions .pill.accent {
      flex: 1 1 100%;
      justify-content: center;
      padding: 14px 18px;
      font-size: 0.95em;
      min-height: 44px;
    }
    .actions .chip {
      width: 100%;
      justify-content: center;
      text-align: center;
      white-space: normal;
      line-height: 1.35;
    }
    .shots {
      grid-template-columns: repeat(auto-fill, minmax(160px, 1fr));
    }
  }
</style>
