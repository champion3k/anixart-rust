<script lang="ts">
  import { apiFavorites, apiHistory, apiListPage, apiRawGet } from "$lib/api";
  import { auth } from "$lib/stores/auth.svelte";
  import { posterUrl, title, type Release } from "$lib/types";
  import { img } from "$lib/images";
  import Lightbox from "$lib/components/Lightbox.svelte";

  let { params }: { params: { id: string } } = $props();
  const pid = Number(params.id);

  let profile = $state<any>(null);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let tab = $state<"stats" | "votes" | "collections" | "comments">("stats");
  let loadedPid = 0;

  const CACHE_KEY = `anix.profile.${pid}`;

  function readCache(): any | null {
    try {
      const raw = localStorage.getItem(CACHE_KEY);
      if (!raw) return null;
      const p = JSON.parse(raw);
      return p && p.login ? p : null;
    } catch {
      return null;
    }
  }

  function saveCache(p: any): void {
    try {
      localStorage.setItem(CACHE_KEY, JSON.stringify(p));
    } catch {
      /* ignore */
    }
  }

  let votes = $state<Release[]>([]);
  let votesLoading = $state(false);
  let collections = $state<any[]>([]);
  let colLoading = $state(false);

  let genreGroups = $state<{ name: string; items: { name: string; pct: number }[] }[]>([]);
  let dynamics = $state<{ date: string; count: number }[]>([]);
  let recent = $state<Release[]>([]);
  let extraLoading = $state(true);

  const STATUS_META = [
    { key: "watching_count", label: "Смотрю", color: "#3ddc97" },
    { key: "completed_count", label: "Просмотрено", color: "#2bb5ff" },
    { key: "dropped_count", label: "Брошено", color: "#ff5c5c" },
    { key: "plan_count", label: "В планах", color: "#8b5cf6" },
    { key: "hold_on_count", label: "Отложено", color: "#ffd54a" },
  ];

  const counts = $derived(
    profile ? STATUS_META.map((s) => ({ ...s, n: profile[s.key] ?? 0 })) : []
  );
  const total = $derived(counts.reduce((a, c) => a + c.n, 0));

  function fmtDate(ts: number): string {
    if (!ts) return "—";
    return new Date(ts * 1000).toLocaleDateString("ru-RU", {
      day: "numeric",
      month: "short",
      year: "numeric",
    });
  }

  function fmtNum(n: number): string {
    return n.toLocaleString("ru-RU");
  }

  function fmtWatchTime(sec: number): string {
    if (!sec) return "0";
    const d = Math.floor(sec / 86400);
    const h = Math.floor((sec % 86400) / 3600);
    const m = Math.floor((sec % 3600) / 60);
    if (d > 0) return `~ ${d} ${plural(d, "день", "дня", "дней")}${h ? ` ${h} ${plural(h, "час", "часа", "часов")}` : ""}`;
    if (h > 0) return `~ ${h} ${plural(h, "час", "часа", "часов")}${m ? ` ${m} мин` : ""}`;
    return `~ ${m} мин`;
  }

  function plural(n: number, one: string, few: string, many: string): string {
    const m10 = n % 10;
    const m100 = n % 100;
    if (m10 === 1 && m100 !== 11) return one;
    if (m10 >= 2 && m10 <= 4 && (m100 < 12 || m100 > 14)) return few;
    return many;
  }

  const AUDIENCE = new Set(["сёнен", "сэйнэн", "сёдзё", "дзёсей", "детское"]);
  const THEMES = new Set([
    "школа", "магия", "война", "фантастика", "космос", "видеоигры",
    "исторический", "мистика", "супер сила", "выживание", "жестокость",
    "игра", "игра с высокими ставками", "путешествие во времени",
    "спорт", "командный спорт", "боевые искусства", "организованная преступность",
    "музыка", "пародия", "этти", "гарем", "махо-сёдзё", "гурман",
    "кулинария", "политика", "детектив", "тайна", "психология",
    "промышленность", "полиция", "хулиганы", "злодейка", "работа",
    "взрослые персонажи", "магическая смена пола", "любовный многоугольник",
    "романтический подтекст", "иная работа", "чудачества",
  ]);

  function classifyGenre(g: string): string {
    const t = g.toLowerCase();
    if (AUDIENCE.has(t)) return "Аудитория";
    if (THEMES.has(t)) return "Тематика";
    return "Жанры";
  }

  async function listPage(status: number, page: number): Promise<Release[]> {
    const res = await apiRawGet(`profile/list/all/${pid}/${status}/${page}`);
    if (res?.code !== 0) return [];
    return (res.content ?? []) as Release[];
  }

  async function load() {
    if (loadedPid === pid) return;
    loadedPid = pid;
    avatarFailed = false;
    // мгновенный рендер из кеша, если есть
    const cached = readCache();
    if (cached) {
      profile = cached;
      loading = false;
    }
    error = null;
    genreGroups = [];
    dynamics = [];
    recent = [];
    extraLoading = true;
    try {
      const res = await apiRawGet(`profile/${pid}`);
      if (res?.code !== 0 || !res.profile) throw new Error("Профиль не найден");
      profile = res.profile;
      saveCache(profile);
      loading = false;
      // жанры/динамика/недавно — в фоне
      void buildExtras();    } catch (e) {
      error = String(e);
      loading = false;
    }
  }

  async function buildExtras() {
    const tally = new Map<string, { n: number; group: string }>();
    let recentPool: Release[] = [];

    // списки (смотрю + просмотрено) и история — параллельно
    const listJobs = [1, 3].map((st) =>
      Promise.all([listPage(st, 0), listPage(st, 1), listPage(st, 2)])
    );
    const histJobs = [0, 1, 2].map((p) =>
      apiRawGet(`history/${p}`).catch(() => null)
    );
    const [l1, l3, h0, h1, h2] = await Promise.all([
      ...listJobs,
      ...histJobs,
    ]);

    for (const arr of [l1, l3].flat()) {
      for (const r of arr ?? []) {
        for (const g of (r.genres ?? "").split(",").map((s) => s.trim())) {
          if (!g) continue;
          const prev = tally.get(g);
          if (prev) prev.n += 1;
          else tally.set(g, { n: 1, group: classifyGenre(g) });
        }
      }
      recentPool.push(...(arr ?? []));
    }

    const totalTags = [...tally.values()].reduce((a, b) => a + b.n, 0) || 1;
    const byGroup = new Map<string, { name: string; pct: number; n: number }[]>();
    for (const [name, { n, group }] of tally) {
      const arr = byGroup.get(group) ?? [];
      arr.push({ name, pct: Math.round((n / totalTags) * 100), n });
      byGroup.set(group, arr);
    }
    const order = ["Жанры", "Аудитория", "Тематика"];
    genreGroups = order
      .filter((g) => byGroup.has(g))
      .map((g) => ({
        name: g,
        items: byGroup.get(g)!.sort((a, b) => b.n - a.n).slice(0, 6),
      }));

    // динамика: история просмотров по дням
    const hist: Release[] = [h0, h1, h2].filter(Boolean).flatMap((r) => (r?.content ?? []) as Release[]);
    const days = new Map<string, number>();
    const today = new Date();
    for (let i = 9; i >= 0; i--) {
      const d = new Date(today.getTime() - i * 86400000);
      days.set(d.toISOString().slice(0, 10), 0);
    }
    for (const it of hist) {
      const ts =
        (it as any).timestamp ??
        (it as any).added_date ??
        (it as any).created_at ??
        0;
      if (!ts) continue;
      const key = new Date(ts * 1000).toISOString().slice(0, 10);
      if (days.has(key)) days.set(key, (days.get(key) ?? 0) + 1);
    }
    dynamics = [...days.entries()].map(([date, count]) => ({
      date: date.slice(5).split("-").reverse().join("."),
      count,
    }));

    // недавно: история приоритетнее, иначе список завершённых
    if (hist.length) {
      const seen = new Set<number>();
      recent = hist.filter((r) => {
        if (seen.has(r.id)) return false;
        seen.add(r.id);
        return true;
      }).slice(0, 8);
    } else {
      const withView = recentPool.filter((r) => (r.last_view_timestamp ?? 0) > 0);
      withView.sort((a, b) => (b.last_view_timestamp ?? 0) - (a.last_view_timestamp ?? 0));
      recent = (withView.length ? withView : recentPool).slice(0, 8);
    }
    extraLoading = false;
  }

  async function openTab(t: typeof tab) {
    tab = t;
    if (t === "votes" && !votes.length && !votesLoading) {
      votesLoading = true;
      try {
        const res = await apiRawGet(`profile/vote/release/voted/${pid}/0`);
        votes = (res?.content ?? []) as Release[];
      } catch {
        votes = [];
      }
      votesLoading = false;
    }
    if (t === "collections" && !collections.length && !colLoading) {
      colLoading = true;
      try {
        const res = await apiRawGet(`search/profileCollections/${pid}/0`);
        collections = (res?.content ?? []) as any[];
      } catch {
        collections = [];
      }
      colLoading = false;
    }
  }

  let lbIndex = $state<number | null>(null);
  let avatarFailed = $state(false);

  const meAvatar = $derived(auth.profileId === pid ? auth.avatar : null);
  const avatarUrl = $derived.by(() => {
    const a = profile?.avatar || meAvatar;
    if (!a) return null;
    return img(a.startsWith("//") ? `https:${a}` : a);
  });

  // загрузка профиля при монтировании и при смене id в URL
  $effect(() => {
    void params.id;
    if (loadedPid !== 0 && loadedPid !== pid) loadedPid = 0;
    load();
  });

  const online = $derived(
    profile ? Date.now() / 1000 - (profile.last_activity_time ?? 0) < 60 * 15 : false
  );
  const maxDyn = $derived(Math.max(1, ...dynamics.map((d) => d.count)));
</script>

<div class="page">
  {#if loading}
    <div class="sk-head glass">
      <div class="skeleton av"></div>
      <div class="skeleton line w40"></div>
      <div class="skeleton line w60"></div>
    </div>
  {:else if error}
    <div class="error glass">
      <p>Профиль не загрузился</p>
      <code>{error}</code>
      <div class="errbtns">
        <button class="pill accent" onclick={load}>Повторить</button>
        <a class="pill ghost" href="/">← На главную</a>
      </div>
    </div>
  {:else if profile}
    <div class="head glass">
      <div class="avatar-wrap">
        {#if avatarUrl}
          {#if avatarFailed}
            <div class="avatar fallback">{(profile.login ?? "?").slice(0, 1).toUpperCase()}</div>
          {:else}
            <img
              class="avatar"
              src={avatarUrl}
              alt={profile.login}
              onerror={() => (avatarFailed = true)}
            />
          {/if}
        {:else}
          <div class="avatar fallback">{(profile.login ?? "?").slice(0, 1).toUpperCase()}</div>
        {/if}
        <span class="dot" class:on={online}></span>
      </div>
      <h1>{profile.login}</h1>
      {#if profile.badge}
        <span class="badge grade">
          {typeof profile.badge === "string"
            ? profile.badge
            : (profile.badge.name ?? profile.badge.title ?? profile.badge.text ?? "")}
        </span>
      {/if}
      <div class="sub">на проекте с {fmtDate(profile.register_date)}</div>
      {#if profile.status}
        <div class="status">«{profile.status}»</div>
      {:else}
        <div class="status dim">Статус не установлен</div>
      {/if}
      <div class="friends">
        {#if (profile.friend_count ?? 0) === 0}
          <b>Друзей пока нет</b> — наверное, ищут дорогу к тебе
        {:else}
          Друзей: {profile.friend_count}
        {/if}
      </div>
      <div class="actions">
        {#if auth.profileId === pid}
          <a class="pill ghost wide" href="/profile/edit">✎ Редактировать профиль</a>
        {:else}
          <button class="pill ghost wide" title="Скоро">✎ Редактировать профиль</button>
        {/if}
        <span class="chip">{online ? "в сети" : "был(а) недавно"}</span>
      </div>
    </div>

    <div class="tabs">
      <button class="chip" class:active={tab === "stats"} onclick={() => openTab("stats")}>📊 Статистика</button>
      <button class="chip" class:active={tab === "votes"} onclick={() => openTab("votes")}>★ Оценки</button>
      <button class="chip" class:active={tab === "collections"} onclick={() => openTab("collections")}>▤ Коллекции</button>
      <button class="chip" class:active={tab === "comments"} onclick={() => openTab("comments")}>💬 Комментарии</button>
    </div>

    {#if tab === "stats"}
      <section class="glass block">
        <div class="rowhead">
          <h2>В списках</h2>
          <span class="n">{total}</span>
        </div>
        {#if total > 0}
          <div class="bar">
            {#each counts as c (c.key)}
              {#if c.n > 0}
                <span style="width: {(c.n / total) * 100}%; background: {c.color}"></span>
              {/if}
            {/each}
          </div>
          <div class="legend">
            {#each counts as c (c.key)}
              <span class="li"><i style="background: {c.color}"></i>{c.label} <b>{c.n}</b></span>
            {/each}
          </div>
        {:else}
          <p class="dim">Списки пусты или приватны</p>
        {/if}
      </section>

      <div class="cards">
        <div class="glass card">
          <div class="big">{fmtNum(profile.watched_episode_count ?? 0)}</div>
          <div class="cap">серий просмотрено</div>
        </div>
        <div class="glass card">
          <div class="big">{fmtWatchTime(profile.watched_time ?? 0)}</div>
          <div class="cap">время просмотра</div>
        </div>
      </div>

      {#if genreGroups.length}
        <section class="glass block">
          <h2>Жанры и интересы</h2>
          {#each genreGroups as g (g.name)}
            <div class="grouplabel">{g.name}</div>
            {#each g.items as gi (gi.name)}
              <div class="grow">
                <span class="gname">{gi.name}</span>
                <span class="gbar"><span style="width: {gi.pct}%"></span></span>
                <span class="gpct">{gi.pct}%</span>
              </div>
            {/each}
          {/each}
        </section>
      {/if}

      {#if dynamics.length}
        <section class="glass block">
          <div class="rowhead">
            <h2>Динамика просмотра</h2>
            <span class="dim small">эпизодов в день</span>
          </div>
          <div class="dyn">
            {#each dynamics as d (d.date)}
              <div class="dcol" title="{d.date}: {d.count} эп.">
                <span class="dval">{d.count > 0 ? d.count : ""}</span>
                <span class="dbar" style="height: {Math.max(4, (d.count / maxDyn) * 48)}px" class:has={d.count > 0}></span>
                <span class="ddate">{d.date}</span>
              </div>
            {/each}
          </div>
        </section>
      {/if}

      <section class="block">
        <div class="rowhead">
          <h2>Просмотрено недавно</h2>
          {#if extraLoading}<span class="spin"></span>{/if}
        </div>
        {#if recent.length}
          <div class="recent">
            {#each recent as r (r.id)}
              <a class="poster" href="/release/{r.id}" title={title(r)}>
                <img src={posterUrl(r)} alt={title(r)} loading="lazy" />
              </a>
            {/each}
          </div>
        {:else if !extraLoading}
          <p class="dim">Пока пусто</p>
        {/if}
      </section>
    {:else if tab === "votes"}
      {#if votesLoading}
        <div class="grid"><div class="skeleton sk"></div><div class="skeleton sk"></div><div class="skeleton sk"></div></div>
      {:else if votes.length}
        <div class="votes-grid">
          {#each votes as r (r.id)}
            <div class="vote-item">
              <img src={posterUrl(r)} alt={title(r)} loading="lazy" />
              <div class="vname">{title(r)}</div>
              {#if (r.your_vote ?? 0) > 0}
                <span class="badge grade">★ {(r.your_vote ?? 0)}</span>
              {/if}
            </div>
          {/each}
        </div>
      {:else}
        <p class="dim center">Оценок пока нет</p>
      {/if}
    {:else if tab === "collections"}
      {#if colLoading}
        <div class="grid"><div class="skeleton sk"></div><div class="skeleton sk"></div><div class="skeleton sk"></div></div>
      {:else if collections.length}
        <div class="collections">
          {#each collections as c (c.id)}
            <a class="col glass" href="/catalog">
              {#if c.cover || c.image}
                <img src={c.cover ?? c.image} alt={c.name} loading="lazy" />
              {:else}
                <div class="ph">▤</div>
              {/if}
              <div class="cname">{c.name ?? c.title ?? "Коллекция"}</div>
              {#if c.releases_count != null || c.count != null}
                <span class="chip">{c.releases_count ?? c.count}</span>
              {/if}
            </a>
          {/each}
        </div>
      {:else}
        <p class="dim center">Коллекций пока нет</p>
      {/if}
    {:else}
      <p class="dim center">Комментарии появятся в следующей сборке</p>
    {/if}
  {/if}

  <Lightbox images={[]} caption="" bind:index={lbIndex} onclose={() => (lbIndex = null)} />
</div>

<style>
  .page {
    padding: 22px 34px 60px;
    max-width: 980px;
    margin: 0 auto;
  }
  .head {
    padding: 26px;
    border-radius: var(--radius-lg);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    text-align: center;
  }
  .avatar-wrap {
    position: relative;
  }
  .avatar {
    width: 96px;
    height: 96px;
    border-radius: 50%;
    object-fit: cover;
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 55%, transparent), var(--shadow-sm);
  }
  .avatar.fallback {
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--accent-grad);
    color: #fff;
    font-size: 2em;
    font-weight: 800;
  }
  .dot {
    position: absolute;
    right: 4px;
    bottom: 4px;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: #6b7280;
    border: 2px solid var(--bg-2);
  }
  .dot.on {
    background: #3ddc97;
  }
  h1 {
    font-size: 1.5em;
    font-weight: 800;
  }
  .sub {
    color: var(--text-2);
    font-size: 0.9em;
  }
  .status {
    font-weight: 600;
  }
  .friends {
    color: var(--text-2);
    font-size: 0.88em;
  }
  .friends b {
    color: var(--text);
  }
  .actions {
    display: flex;
    gap: 10px;
    margin-top: 8px;
    flex-wrap: wrap;
    justify-content: center;
  }
  .wide {
    min-width: 220px;
    justify-content: center;
  }
  .tabs {
    display: flex;
    gap: 8px;
    margin: 18px 0 14px;
    flex-wrap: wrap;
  }
  .block {
    padding: 20px;
    border-radius: var(--radius-lg);
    margin-bottom: 14px;
  }
  .rowhead {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    margin-bottom: 12px;
  }
  h2 {
    font-size: 1.05em;
    font-weight: 800;
  }
  .n {
    font-weight: 800;
    font-variant-numeric: tabular-nums;
  }
  .bar {
    height: 10px;
    border-radius: 999px;
    overflow: hidden;
    display: flex;
    background: color-mix(in srgb, var(--text) 8%, transparent);
  }
  .bar span {
    display: block;
    height: 100%;
  }
  .legend {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 6px 18px;
    margin-top: 12px;
    font-size: 0.92em;
  }
  .li {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    color: var(--text-2);
  }
  .li b {
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }
  .li i {
    width: 9px;
    height: 9px;
    border-radius: 50%;
    display: inline-block;
  }
  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: 12px;
    margin-bottom: 14px;
  }
  .card {
    padding: 18px 20px;
    border-radius: var(--radius-lg);
  }
  .big {
    font-size: 1.6em;
    font-weight: 900;
    font-variant-numeric: tabular-nums;
  }
  .cap {
    color: var(--text-2);
    font-size: 0.88em;
    margin-top: 2px;
  }
  .grouplabel {
    color: var(--text-2);
    font-size: 0.8em;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    margin: 12px 0 6px;
  }
  .grouplabel:first-of-type {
    margin-top: 4px;
  }
  .grow {
    display: grid;
    grid-template-columns: 180px 1fr 44px;
    align-items: center;
    gap: 10px;
    padding: 3px 0;
  }
  .gname {
    color: var(--text);
    font-size: 0.92em;
  }
  .gbar {
    height: 7px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--text) 8%, transparent);
    overflow: hidden;
    display: block;
  }
  .gbar span {
    display: block;
    height: 100%;
    background: var(--accent-grad);
    border-radius: 999px;
  }
  .gpct {
    text-align: right;
    font-size: 0.85em;
    color: var(--text-2);
    font-variant-numeric: tabular-nums;
  }
  .dyn {
    display: flex;
    justify-content: space-between;
    align-items: flex-end;
    gap: 4px;
    padding-top: 6px;
  }
  .dcol {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    flex: 1;
  }
  .dval {
    font-size: 0.75em;
    color: var(--text-2);
    font-variant-numeric: tabular-nums;
    min-height: 14px;
  }
  .dbar {
    width: 70%;
    border-radius: 4px 4px 0 0;
    background: color-mix(in srgb, var(--text) 10%, transparent);
    display: block;
  }
  .dbar.has {
    background: var(--accent-grad);
    box-shadow: 0 0 12px color-mix(in srgb, var(--accent) 40%, transparent);
  }
  .ddate {
    font-size: 0.68em;
    color: var(--text-2);
    font-variant-numeric: tabular-nums;
  }
  .recent {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(104px, 1fr));
    gap: 10px;
  }
  .poster {
    border-radius: 10px;
    overflow: hidden;
    background: var(--bg-3);
    transition: transform 0.18s ease, box-shadow 0.18s ease;
  }
  .poster img {
    width: 100%;
    aspect-ratio: 2 / 3;
    object-fit: cover;
    display: block;
  }
  .poster:hover {
    transform: translateY(-3px);
    box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 65%, transparent), var(--shadow-sm);
  }
  .votes-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(130px, 1fr));
    gap: 12px;
  }
  .vote-item {
    position: relative;
    border-radius: 10px;
    overflow: hidden;
    background: var(--bg-3);
  }
  .vote-item img {
    width: 100%;
    aspect-ratio: 2 / 3;
    object-fit: cover;
    display: block;
  }
  .vname {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    padding: 16px 8px 6px;
    background: linear-gradient(to top, rgba(0, 0, 0, 0.8), transparent);
    color: #fff;
    font-size: 0.78em;
    font-weight: 600;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .vote-item .badge.grade {
    position: absolute;
    top: 6px;
    left: 6px;
    font-size: 10px;
    padding: 3px 6px;
  }
  .collections {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(200px, 1fr));
    gap: var(--gap);
  }
  .col {
    border-radius: var(--radius);
    overflow: hidden;
    display: block;
    position: relative;
  }
  .col img {
    width: 100%;
    aspect-ratio: 16 / 9;
    object-fit: cover;
    display: block;
  }
  .ph {
    width: 100%;
    aspect-ratio: 16 / 9;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--text-2);
    font-size: 2em;
  }
  .cname {
    padding: 10px 12px;
    font-weight: 600;
  }
  .col .chip {
    position: absolute;
    top: 8px;
    right: 8px;
  }
  .sk-head {
    padding: 26px;
    border-radius: var(--radius-lg);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 12px;
  }
  .av {
    width: 96px;
    height: 96px;
    border-radius: 50%;
  }
  .line {
    height: 18px;
    border-radius: 8px;
  }
  .w40 { width: 240px; }
  .w60 { width: 320px; }
  .error {
    padding: 26px;
    border-radius: var(--radius-lg);
    display: flex;
    flex-direction: column;
    gap: 12px;
    align-items: flex-start;
    max-width: 560px;
  }
  .errbtns {
    display: flex;
    gap: 10px;
  }
  .error code {
    color: var(--text-2);
    font-size: 0.8em;
    user-select: text;
    word-break: break-all;
  }
  .dim {
    color: var(--text-2);
  }
  .small {
    font-size: 0.8em;
  }
  .center {
    text-align: center;
    padding: 40px 0;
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
  .spin {
    width: 16px;
    height: 16px;
    border-radius: 50%;
    border: 2px solid color-mix(in srgb, var(--text) 22%, transparent);
    border-top-color: var(--text);
    animation: rot 0.8s linear infinite;
    display: inline-block;
  }
  @keyframes rot {
    to {
      transform: rotate(360deg);
    }
  }
</style>
