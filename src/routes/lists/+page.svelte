<script lang="ts">
  import { apiFavorites, apiHistory, apiListPage, apiSignIn, apiSignOut, inTauri } from "$lib/api";
  import type { Release } from "$lib/types";
  import { auth } from "$lib/stores/auth.svelte";
  import Card from "$lib/components/Card.svelte";

  let login = $state("");
  let password = $state("");
  let busy = $state(false);
  let error = $state<string | null>(null);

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

  const codes: Record<number, string> = {
    1: "Неверный логин или пароль",
    3: "Аккаунт заблокирован",
    4: "Слишком много попыток, попробуйте позже",
  };

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (!login || !password || busy) return;
    busy = true;
    error = null;
    try {
      const res = await apiSignIn(login.trim(), password);
      if (res.code === 0) {
        auth.setProfile(
          res.profile?.login ?? login.trim(),
          res.profile?.id ?? null,
          res.profile?.avatar ?? null
        );
        void switchTab(tab);
      } else {
        error = codes[res.code] ?? `Код ошибки: ${res.code}`;
      }
    } catch (e) {
      error = String(e);
    }
    busy = false;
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
      <p class="empty">Пусто</p>
    {:else}
      <div class="grid">
        {#each items as r (r.id)}
          <Card {r} />
        {/each}
      </div>
    {/if}
  {:else}
    <form class="glass card" onsubmit={submit}>
      <h2>Вход</h2>
      <p class="sub">Аккаунт Anixart. Токен хранится только на этом устройстве.</p>
      <label>
        <span>Логин</span>
        <input type="text" autocomplete="username" bind:value={login} />
      </label>
      <label>
        <span>Пароль</span>
        <input type="password" autocomplete="current-password" bind:value={password} />
      </label>
      {#if error}<div class="err">{error}</div>{/if}
      <button class="pill accent" type="submit" disabled={busy}>
        {busy ? "Входим…" : "Войти"}
      </button>
      {#if !inTauri}
        <p class="hint">Вне Tauri вход недоступен (демо-режим).</p>
      {/if}
    </form>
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
</style>
