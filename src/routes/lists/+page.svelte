<script lang="ts">
  import { apiFavorites, apiHistory, apiListPage, apiSignOut } from "$lib/api";
  import type { Release } from "$lib/types";
  import { auth } from "$lib/stores/auth.svelte";
  import { img } from "$lib/images";
  import Card from "$lib/components/Card.svelte";

  type Tab = "watching" | "plans" | "completed" | "dropped" | "hold" | "favorites" | "history";
  const TABS: { id: Tab; label: string; status?: number }[] = [
    { id: "watching", label: "Смотрю", status: 1 },
    { id: "plans", label: "В планах", status: 2 },
    { id: "completed", label: "Просмотрено", status: 3 },
    { id: "dropped", label: "Брошено", status: 5 },
    { id: "hold", label: "Отложено", status: 4 },
    { id: "favorites", label: "★ Избранное" },
    { id: "history", label: "История" },
  ];

  let tab = $state<Tab>("watching");
  let items = $state<Release[]>([]);
  let tabLoading = $state(false);
  let tabError = $state<string | null>(null);
  let bg = $state<string[]>([]);

  $effect(() => {
    try {
      const raw = localStorage.getItem("anix.auth.posters");
      const list = raw ? (JSON.parse(raw) as unknown) : [];
      if (Array.isArray(list)) {
        bg = list.filter((x): x is string => typeof x === "string" && x.length > 0).slice(0, 7);
      }
    } catch {
      /* ignore */
    }
  });

  function openAuth() {
    window.dispatchEvent(new CustomEvent("anix:login"));
  }

  async function logout() {
    await apiSignOut();
    auth.setProfile(null, null);
    items = [];
  }
  let loadedTabs = new Set<Tab>();

  async function switchTab(t: Tab) {
    tab = t;
    if (!auth.profileId) return;
    if (loadedTabs.has(t)) return;
    tabLoading = true;
    tabError = null;
    items = [];
    try {
      if (t === "favorites") {
        items = await apiFavorites(0);
      } else if (t === "history") {
        items = await apiHistory(0);
      } else {
        const meta = TABS.find((x) => x.id === t);
        items = await apiListPage(auth.profileId, meta!.status!, 0);
      }
      loadedTabs.add(t);
    } catch (e) {
      tabError = String(e);
    }
    tabLoading = false;
  }

  $effect(() => {
    if (auth.logged && auth.profileId) void switchTab(tab);
  });
</script>

<div class="lists">
  <h1>Мои списки</h1>

  {#if auth.logged}
    <div class="glass profilebar">
      <a class="avatar" href="/profile/{auth.profileId}">{(auth.login ?? "?").slice(0, 1).toUpperCase()}</a>
      <div class="who">
        <a class="name" href="/profile/{auth.profileId}">{auth.login}</a>
        <div class="sub">Закладки, история и избранное синхронизируются с Anixart</div>
      </div>
      <button class="pill ghost" onclick={logout}>Выйти</button>
    </div>

    <div class="tabs scroll-x">
      {#each TABS as t (t.id)}
        <button class="chip" class:active={tab === t.id} onclick={() => switchTab(t.id)}>{t.label}</button>
      {/each}
    </div>

    {#if tabLoading}
      <div class="grid">
        {#each Array(12) as _, i (i)}<div class="skeleton sk"></div>{/each}
      </div>
    {:else if tabError}
      <div class="glass block err">
        <p>Не удалось загрузить</p>
        <code>{tabError}</code>
        <button class="pill accent" onclick={() => { loadedTabs.delete(tab); void switchTab(tab); }}>Повторить</button>
      </div>
    {:else if items.length === 0}
      <div class="glass emptybox">
        <div class="emptyicon">✦</div>
        <b>В этом списке пока пусто</b>
        <p>{tab === "history" ? "Посмотри несколько серий — история появится здесь." : "Добавь тайтл из каталога, и он появится в этом списке."}</p>
        <a class="pill accent" href="/catalog">Открыть каталог</a>
      </div>
    {:else}
      <div class="grid">
        {#each items as r (r.id)}
          <Card {r} />
        {/each}
      </div>
    {/if}
  {:else}
    <div class="guest">
      <div class="guest-copy">
        <div class="eyebrow">Anixart · синхронизация</div>
        <h2>Твоя библиотека аниме</h2>
        <p class="lead">Смотри, отмечай серии и собирай списки — прогресс сохранится в аккаунте Anixart и будет доступен на других устройствах.</p>
        <div class="features">
          <div class="feature"><b>Смотрю</b><span>Продолжай с того же места</span></div>
          <div class="feature"><b>В планах</b><span>Список на будущее</span></div>
          <div class="feature"><b>История</b><span>Всё, что уже посмотрел</span></div>
          <div class="feature"><b>Избранное</b><span>Любимые тайтлы</span></div>
        </div>
        <div class="actions">
          <button class="pill accent" type="button" onclick={openAuth}>Войти в Anixart</button>
          <a class="pill ghost" href="/catalog">Открыть каталог</a>
        </div>
        <p class="note">Токен хранится только на этом устройстве. Можно продолжить без входа — списки будут доступны после авторизации.</p>
      </div>
      <div class="posters" aria-hidden="true">
        {#each Array(6) as _, i (i)}
          <div class="poster" style="--i:{i}; --img:url('{bg[i] ? img(bg[i]) : ""}')">
            {#if !bg[i]}<span>✦</span>{/if}
          </div>
        {/each}
      </div>
    </div>
  {/if}
</div>

<style>
  .lists {
    padding: 26px 34px 60px;
  }
  h1 {
    font-size: 1.6em;
    font-weight: 800;
    margin-bottom: 18px;
  }
  .profilebar {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 14px 18px;
    border-radius: var(--radius);
    margin-bottom: 16px;
  }
  .avatar {
    width: 46px;
    height: 46px;
    border-radius: 50%;
    background: var(--accent-grad);
    color: #fff;
    font-weight: 800;
    font-size: 1.2em;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .who {
    flex: 1;
    min-width: 0;
  }
  .name {
    font-weight: 700;
  }
  .name:hover {
    color: var(--accent);
  }
  .sub {
    color: var(--text-2);
    font-size: 0.85em;
  }
  .tabs {
    display: flex;
    gap: 8px;
    margin-bottom: 20px;
    overflow-x: auto;
    padding-bottom: 4px;
  }
  .tabs .chip {
    flex: 0 0 auto;
  }
  .card {
    max-width: 460px;
    padding: 24px;
    border-radius: var(--radius-lg);
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  h2 {
    font-size: 1.2em;
    margin: 0;
  }
  .sub {
    color: var(--text-2);
    font-size: 0.9em;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  label span {
    color: var(--text-2);
    font-size: 0.85em;
  }
  .err {
    color: #ff6b81;
    font-size: 0.9em;
  }
  button[type="submit"] {
    justify-content: center;
    align-self: flex-start;
  }
  .hint {
    color: var(--text-2);
    font-size: 0.8em;
    margin: 0;
  }
  .block {
    padding: 22px;
    border-radius: var(--radius);
    display: flex;
    flex-direction: column;
    gap: 10px;
    align-items: flex-start;
    max-width: 560px;
  }
  .block code {
    color: var(--text-2);
    font-size: 0.8em;
    user-select: text;
    word-break: break-all;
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
  .empty {
    color: var(--text-2);
    padding: 40px 0;
  }
  .guest {
    display: grid;
    grid-template-columns: minmax(0, 1.1fr) minmax(280px, 0.9fr);
    gap: 34px;
    align-items: center;
    min-height: 520px;
    padding: 8px 0 20px;
  }
  .guest-copy {
    max-width: 560px;
  }
  .eyebrow {
    color: var(--accent);
    font-size: 0.74em;
    font-weight: 800;
    letter-spacing: 0.12em;
    text-transform: uppercase;
    margin-bottom: 10px;
  }
  .guest h2 {
    font-size: 2.1em;
    line-height: 1.1;
    margin: 0 0 12px;
  }
  .lead {
    color: var(--text-2);
    font-size: 0.95em;
    line-height: 1.55;
    max-width: 520px;
  }
  .features {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 10px;
    margin: 22px 0;
  }
  .feature {
    padding: 12px 14px;
    border-radius: 12px;
    border: 1px solid color-mix(in srgb, var(--border) 75%, transparent);
    background: color-mix(in srgb, var(--text) 4%, transparent);
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .feature b {
    font-size: 0.92em;
  }
  .feature span {
    color: var(--text-2);
    font-size: 0.78em;
  }
  .actions {
    display: flex;
    gap: 10px;
    flex-wrap: wrap;
  }
  .actions .pill {
    padding: 11px 20px;
  }
  .note {
    margin: 16px 0 0;
    color: var(--text-2);
    font-size: 0.76em;
    line-height: 1.45;
  }
  .posters {
    position: relative;
    height: 460px;
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 12px;
    transform: rotate(-5deg);
  }
  .poster {
    border-radius: 14px;
    min-height: 150px;
    background: var(--img) center / cover no-repeat, linear-gradient(140deg, color-mix(in srgb, var(--accent) 25%, #15151c), #101017);
    border: 1px solid color-mix(in srgb, var(--text) 10%, transparent);
    box-shadow: 0 18px 40px rgba(0, 0, 0, 0.35);
    transform: translateY(calc((var(--i) - 2) * 14px));
    display: grid;
    place-items: center;
    color: color-mix(in srgb, var(--text) 25%, transparent);
    font-size: 2em;
  }
  .poster:nth-child(2n) {
    transform: translateY(calc((var(--i) - 1) * 10px)) rotate(3deg);
  }
  .poster:nth-child(3n) {
    grid-row: span 2;
  }
  .emptybox {
    margin-top: 8px;
    padding: 30px;
    border-radius: var(--radius);
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 8px;
    max-width: 520px;
  }
  .emptyicon {
    width: 40px;
    height: 40px;
    border-radius: 12px;
    display: grid;
    place-items: center;
    background: color-mix(in srgb, var(--accent) 16%, transparent);
    color: var(--accent);
    font-size: 1.2em;
  }
  .emptybox p {
    margin: 0 0 6px;
    color: var(--text-2);
    font-size: 0.86em;
  }
  @media (max-width: 860px) {
    .guest {
      grid-template-columns: 1fr;
    }
    .posters {
      display: none;
    }
  }
</style>
