<script lang="ts">
  import { onMount } from "svelte";
  import { goto } from "$app/navigation";
  import { auth } from "$lib/stores/auth.svelte";
  import {
    apiProfileAvatar,
    apiProfileForm,
    apiProfilePost,
    apiRawGet,
    apiSignOut,
    inTauri,
  } from "$lib/api";
  import { img } from "$lib/images";

  type Rec = Record<string, any>;

  let loading = $state(true);
  let error = $state("");
  let note = $state("");
  let busy = $state("");

  let st = $state<Rec>({});
  let profile = $state<Rec>({});
  let status = $state("");
  let nick = $state("");
  let social = $state({ vkPage: "", tgPage: "", instPage: "", ttPage: "", discordPage: "" });
  let privacy = $state({ stats: 0, counts: 0, social: 0, friendRequests: 0 });
  let blocklist = $state<Rec[]>([]);
  let muted = $state<Rec[]>([]);
  let health = $state<Rec | null>(null);
  let avatar = $state<string | null>(null);
  let panel = $state<"" | "nick" | "social" | "email" | "password" | "delete">("");
  let form = $state({ email: "", newEmail: "", pass: "", newPass: "", repPass: "", delPass: "" });

  const PRIV = [
    { v: 0, l: "Все пользователи" },
    { v: 1, l: "Только друзья" },
    { v: 2, l: "Только я" },
  ];
  const FR = [
    { v: 0, l: "Все пользователи" },
    { v: 1, l: "Никто" },
  ];

  function abs(u?: string | null): string | null {
    if (!u) return null;
    return u.startsWith("//") ? `https:${u}` : u;
  }

  function flash(msg: string) {
    note = msg;
    setTimeout(() => {
      if (note === msg) note = "";
    }, 4000);
  }

  async function load() {
    loading = true;
    error = "";
    try {
      const id = auth.profileId;
      if (!inTauri) throw new Error("Редактирование доступно только в приложении");
      if (!id) {
        await goto("/lists");
        return;
      }
      const s = await apiRawGet("profile/preference/my");
      if (s?.code !== 0) throw new Error(s?.message ?? "Не удалось загрузить настройки профиля");
      st = s;
      status = s.status ?? "";
      social = {
        vkPage: s.vkPage ?? s.vk_page ?? "",
        tgPage: s.tgPage ?? s.tg_page ?? "",
        instPage: s.instPage ?? s.inst_page ?? "",
        ttPage: s.ttPage ?? s.tt_page ?? "",
        discordPage: s.discordPage ?? s.discord_page ?? "",
      };
      privacy = {
        stats: s.privacy_stats ?? 0,
        counts: s.privacy_counts ?? 0,
        social: s.privacy_social ?? 0,
        friendRequests: s.privacy_friend_requests ?? 0,
      };
      avatar = abs(s.avatar) ?? auth.avatar;
      profile = (await apiRawGet(`profile/${id}`).catch(() => null))?.profile ?? {};
      nick = profile.login ?? auth.login ?? "";
      void loadExtra(id);
    } catch (e) {
      error = String((e as Error)?.message ?? e);
    }
    loading = false;
  }

  async function loadExtra(id: number) {
    void apiRawGet("profile/blocklist/all/1")
      .then((r) => (blocklist = (r?.content ?? []) as Rec[]))
      .catch(() => {});
    void apiRawGet("channel/mute/all/1")
      .then((r) => (muted = (r?.content ?? []) as Rec[]))
      .catch(() => {});
    void apiRawGet("profile/health/status")
      .then((r) => (health = r))
      .catch(() => {});
    void id;
  }

  async function saveStatus() {
    if (busy) return;
    busy = "status";
    try {
      const r = await apiProfilePost("profile/preference/status/edit", { status });
      if (r?.code !== 0) throw new Error(r?.message ?? "Не удалось сохранить статус");
      flash("Статус обновлён");
    } catch (e) {
      flash(String((e as Error)?.message ?? e));
    }
    busy = "";
  }

  async function saveNick() {
    const v = nick.trim();
    if (v.length < 3 || v.length > 20) return flash("Никнейм: от 3 до 20 символов");
    busy = "nick";
    try {
      const r = await apiProfilePost(
        `profile/preference/login/change?new_login=${encodeURIComponent(v)}`
      );
      if (r?.code !== 0) throw new Error(r?.message ?? "Не удалось изменить никнейм");
      auth.setProfile(v, auth.profileId, auth.avatar);
      flash("Никнейм изменён");
      panel = "";
    } catch (e) {
      flash(String((e as Error)?.message ?? e));
    }
    busy = "";
  }

  async function saveSocial() {
    busy = "social";
    try {
      const r = await apiProfilePost("profile/preference/social/edit", social);
      if (r?.code !== 0) throw new Error(r?.message ?? "Не удалось сохранить соцсети");
      flash("Социальные сети сохранены");
      panel = "";
    } catch (e) {
      flash(String((e as Error)?.message ?? e));
    }
    busy = "";
  }

  async function setPrivacy(key: "stats" | "counts" | "social" | "friendRequests", v: number) {
    const prev = privacy[key];
    privacy[key] = v;
    const path = {
      stats: "profile/preference/privacy/stats/edit",
      counts: "profile/preference/privacy/counts/edit",
      social: "profile/preference/privacy/social/edit",
      friendRequests: "profile/preference/privacy/friendRequests/edit",
    }[key];
    try {
      const r = await apiProfilePost(path, { permission: v });
      if (r?.code !== 0) throw new Error(r?.message ?? "Не удалось изменить приватность");
      flash("Приватность обновлена");
    } catch (e) {
      privacy[key] = prev;
      flash(String((e as Error)?.message ?? e));
    }
  }

  async function pickAvatar(e: Event) {
    const input = e.target as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (!file) return;
    busy = "avatar";
    try {
      const dataUrl = await resize(file, 512);
      avatar = dataUrl;
      const b64 = dataUrl.split(",")[1] ?? "";
      const r = await apiProfileAvatar(b64, "avatar.jpg");
      if (r?.code !== 0) throw new Error(r?.message ?? "Не удалось загрузить аватар");
      avatar = abs(r.avatar ?? r.url) ?? abs(r.content?.avatar ?? null) ?? dataUrl;
      auth.setProfile(auth.login, auth.profileId, avatar);
      flash("Аватар обновлён");
    } catch (err) {
      flash(String((err as Error)?.message ?? err));
    }
    busy = "";
  }

  function resize(file: File, max: number): Promise<string> {
    return new Promise((resolve, reject) => {
      const img = new Image();
      img.onload = () => {
        const k = Math.min(1, max / Math.max(img.width, img.height));
        const c = document.createElement("canvas");
        c.width = Math.round(img.width * k);
        c.height = Math.round(img.height * k);
        c.getContext("2d")!.drawImage(img, 0, 0, c.width, c.height);
        resolve(c.toDataURL("image/jpeg", 0.9));
      };
      img.onerror = () => reject(new Error("Не удалось прочитать изображение"));
      img.src = URL.createObjectURL(file);
    });
  }

  async function removeBlocked(id: number) {
    try {
      const r = await apiProfilePost(`profile/blocklist/remove/${id}`);
      if (r?.code !== 0) throw new Error(r?.message ?? "Не удалось убрать из блоклиста");
      blocklist = blocklist.filter((p) => p.id !== id);
    } catch (e) {
      flash(String((e as Error)?.message ?? e));
    }
  }

  async function unmute(id: number) {
    try {
      const r = await apiProfilePost(`channel/unmute/${id}`);
      if (r?.code !== 0) throw new Error(r?.message ?? "Не удалось вернуть канал");
      muted = muted.filter((c) => c.id !== id);
    } catch (e) {
      flash(String((e as Error)?.message ?? e));
    }
  }

  async function changeEmail() {
    busy = "email";
    try {
      const r = await apiProfileForm("profile/preference/email/change", {
        current_email: form.email,
        current_password: form.pass,
        new_email: form.newEmail,
      });
      if (r?.code !== 0) throw new Error(r?.message ?? "Не удалось изменить email");
      form = { ...form, email: "", newEmail: "", pass: "" };
      panel = "";
      flash("Письмо для подтверждения отправлено на новый email");
    } catch (e) {
      flash(String((e as Error)?.message ?? e));
    }
    busy = "";
  }

  async function changePassword() {
    if (form.newPass.length < 6) return flash("Новый пароль: минимум 6 символов");
    if (form.newPass !== form.repPass) return flash("Пароли не совпадают");
    busy = "pass";
    try {
      const r = await apiProfileForm("profile/preference/password/change", {
        current: form.pass,
        new: form.newPass,
      });
      if (r?.code !== 0) throw new Error(r?.message ?? "Не удалось изменить пароль");
      form = { ...form, pass: "", newPass: "", repPass: "" };
      panel = "";
      flash("Пароль изменён");
    } catch (e) {
      flash(String((e as Error)?.message ?? e));
    }
    busy = "";
  }

  async function requestDelete() {
    busy = "del";
    try {
      const r = await apiProfileForm("profile/deletion/request", { password: form.delPass });
      if (r?.code !== 0) throw new Error(r?.message ?? "Не удалось отправить запрос");
      form = { ...form, delPass: "" };
      panel = "";
      flash("Запрос на удаление отправлен");
    } catch (e) {
      flash(String((e as Error)?.message ?? e));
    }
    busy = "";
  }

  async function cancelDelete() {
    try {
      const r = await apiProfilePost("profile/deletion/cancel");
      if (r?.code !== 0) throw new Error(r?.message ?? "Не удалось отменить удаление");
      flash("Удаление отменено");
    } catch (e) {
      flash(String((e as Error)?.message ?? e));
    }
  }

  async function logout() {
    await apiSignOut().catch(() => {});
    auth.clear();
    await goto("/");
  }

  onMount(() => {
    void load();
  });
</script>

<svelte:head><title>Редактировать профиль — Anix</title></svelte:head>

<div class="wrap">
  <header>
    <button class="back" onclick={() => history.back()} aria-label="Назад">
      <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M19 12H5M12 19l-7-7 7-7" /></svg>
    </button>
    <h1>Редактировать профиль</h1>
  </header>

  {#if note}<div class="flash">{note}</div>{/if}

  {#if loading}
    <div class="dim pad">Загрузка…</div>
  {:else if error}
    <div class="err pad">{error}</div>
  {:else}
    <div class="avatar-block">
      <label class="avatar" title="Сменить аватар">
        {#if avatar}
          <img src={img(avatar)} alt="" />
        {:else}
          <span>{(auth.login ?? "?").slice(0, 1).toUpperCase()}</span>
        {/if}
        <i class="cam">
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M4 7h3l2-3h6l2 3h3v13H4z" /><circle cx="12" cy="13" r="3.5" /></svg>
        </i>
        <input type="file" accept="image/*" hidden onchange={pickAvatar} disabled={busy === "avatar"} />
      </label>
      {#if busy === "avatar"}<div class="dim small">Загружаю аватар…</div>{/if}
    </div>

    <section class="card">
      <label class="lbl" for="status">Статус</label>
      <textarea id="status" maxlength="80" bind:value={status} placeholder="Статус"></textarea>
      <div class="row between">
        <span class="dim small">{status.length}/80</span>
        <button class="btn" onclick={saveStatus} disabled={busy === "status"}>Сохранить</button>
      </div>
    </section>

    <section class="card list">
      <button class="line" onclick={() => (panel = panel === "nick" ? "" : "nick")}>
        <div><b>Никнейм</b><span class="dim">{nick || "не задан"}</span></div>
        <span class="chev">›</span>
      </button>
      {#if panel === "nick"}
        <div class="sub">
          <input bind:value={nick} maxlength="20" placeholder="Новый никнейм" />
          <div class="row between">
            <span class="dim small">{nick.length}/20 · от 3 до 20 символов</span>
            <button class="btn" onclick={saveNick} disabled={busy === "nick"}>Изменить</button>
          </div>
        </div>
      {/if}

      <button class="line" onclick={() => (panel = panel === "social" ? "" : "social")}>
        <div><b>Социальные сети</b><span class="dim">VK, Telegram, Discord, TikTok</span></div>
        <span class="chev">›</span>
      </button>
      {#if panel === "social"}
        <div class="sub">
          <label class="field">ВКонтакте<input bind:value={social.vkPage} placeholder="vk.com/никнейм" /></label>
          <label class="field">Telegram<input bind:value={social.tgPage} placeholder="t.me/никнейм" /></label>
          <label class="field">Discord<input bind:value={social.discordPage} placeholder="никнейм" /></label>
          <label class="field">TikTok<input bind:value={social.ttPage} placeholder="tiktok.com/@никнейм" /></label>
          <div class="row end"><button class="btn" onclick={saveSocial} disabled={busy === "social"}>Сохранить</button></div>
        </div>
      {/if}
    </section>

    <div class="group-title">Приватность</div>
    <section class="card list">
      <div class="priv">
        <b>Статистика, оценки и история просмотра</b>
        <div class="seg">
          {#each PRIV as o (o.v)}
            <button class:on={privacy.stats === o.v} onclick={() => setPrivacy("stats", o.v)}>{o.l}</button>
          {/each}
        </div>
      </div>
      <div class="priv">
        <b>Комментарии, коллекции, видео и друзья</b>
        <div class="seg">
          {#each PRIV as o (o.v)}
            <button class:on={privacy.counts === o.v} onclick={() => setPrivacy("counts", o.v)}>{o.l}</button>
          {/each}
        </div>
      </div>
      <div class="priv">
        <b>Социальные сети</b>
        <div class="seg">
          {#each PRIV as o (o.v)}
            <button class:on={privacy.social === o.v} onclick={() => setPrivacy("social", o.v)}>{o.l}</button>
          {/each}
        </div>
      </div>
      <div class="priv">
        <b>Заявки в друзья</b>
        <div class="seg">
          {#each FR as o (o.v)}
            <button class:on={privacy.friendRequests === o.v} onclick={() => setPrivacy("friendRequests", o.v)}>{o.l}</button>
          {/each}
        </div>
      </div>
    </section>

    <section class="card list">
      <div class="line static">
        <div><b>Блоклист</b><span class="dim">{blocklist.length ? `${blocklist.length} чел.` : "Пусто"}</span></div>
      </div>
      {#each blocklist as p (p.id)}
        <div class="mini">
          <span>{p.login}</span>
          <button onclick={() => removeBlocked(p.id)}>Убрать</button>
        </div>
      {/each}

      <div class="line static">
        <div><b>Скрытые каналы</b><span class="dim">{muted.length ? `${muted.length} шт.` : "Пусто"}</span></div>
      </div>
      {#each muted as c (c.id)}
        <div class="mini">
          <span>{c.name ?? c.login ?? `#${c.id}`}</span>
          <button onclick={() => unmute(c.id)}>Вернуть</button>
        </div>
      {/each}
    </section>

    <div class="group-title">Аккаунт</div>
    <section class="card list">
      <button class="line" onclick={() => (panel = panel === "email" ? "" : "email")}>
        <div><b>Email</b><span class="dim">Изменить адрес почты</span></div>
        <span class="chev">›</span>
      </button>
      {#if panel === "email"}
        <div class="sub">
          <input bind:value={form.email} placeholder="Текущий email" type="email" />
          <input bind:value={form.newEmail} placeholder="Новый email" type="email" />
          <input bind:value={form.pass} placeholder="Текущий пароль" type="password" />
          <div class="row end"><button class="btn" onclick={changeEmail} disabled={busy === "email"}>Продолжить</button></div>
        </div>
      {/if}

      <button class="line" onclick={() => (panel = panel === "password" ? "" : "password")}>
        <div><b>Пароль</b><span class="dim">Изменить пароль учётной записи</span></div>
        <span class="chev">›</span>
      </button>
      {#if panel === "password"}
        <div class="sub">
          <input bind:value={form.pass} placeholder="Текущий пароль" type="password" />
          <input bind:value={form.newPass} placeholder="Новый пароль" type="password" />
          <input bind:value={form.repPass} placeholder="Повторите пароль" type="password" />
          <div class="row end"><button class="btn" onclick={changePassword} disabled={busy === "pass"}>Изменить</button></div>
        </div>
      {/if}

      <div class="line static">
        <div>
          <b>Здоровье аккаунта</b>
          <span class="dim">
            {health?.is_banned || health?.is_perm_banned
              ? "Есть ограничения"
              : health
                ? "Всё в порядке"
                : "Нет данных"}
          </span>
        </div>
        {#if health?.is_banned || health?.is_perm_banned}<span class="dot-bad"></span>{/if}
      </div>
    </section>

    <section class="card list">
      <button class="line" onclick={logout}>
        <div><b>Выйти из учётной записи</b></div>
      </button>
      <button class="line danger" onclick={() => (panel = panel === "delete" ? "" : "delete")}>
        <div><b>Удаление аккаунта</b><span class="dim">Запрос удаления или отмена</span></div>
        <span class="chev">›</span>
      </button>
      {#if panel === "delete"}
        <div class="sub">
          <input bind:value={form.delPass} placeholder="Пароль" type="password" />
          <div class="row between">
            <button class="btn danger" onclick={requestDelete} disabled={busy === "del"}>Запросить удаление</button>
            <button class="btn ghost" onclick={cancelDelete}>Отменить запрос</button>
          </div>
        </div>
      {/if}
    </section>
  {/if}
</div>

<style>
  .wrap {
    max-width: 720px;
    margin: 0 auto;
    padding: 24px 24px 80px;
  }
  header {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-bottom: 18px;
  }
  h1 {
    font-size: 1.35em;
  }
  .back {
    width: 38px;
    height: 38px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: color-mix(in srgb, var(--text) 7%, transparent);
  }
  .back:hover {
    background: color-mix(in srgb, var(--text) 13%, transparent);
  }
  .pad {
    padding: 40px 0;
    text-align: center;
  }
  .dim {
    color: var(--text-2);
  }
  .small {
    font-size: 0.85em;
  }
  .flash {
    position: sticky;
    top: 8px;
    z-index: 20;
    margin-bottom: 14px;
    padding: 10px 14px;
    border-radius: 10px;
    background: color-mix(in srgb, var(--accent) 18%, var(--bg));
    border: 1px solid color-mix(in srgb, var(--accent) 40%, transparent);
    font-size: 0.92em;
  }
  .err {
    color: #ff7a86;
  }
  .avatar-block {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    margin-bottom: 20px;
  }
  .avatar {
    position: relative;
    width: 96px;
    height: 96px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: color-mix(in srgb, var(--text) 10%, transparent);
    cursor: pointer;
    font-size: 34px;
    font-weight: 800;
    overflow: visible;
  }
  .avatar img {
    width: 100%;
    height: 100%;
    border-radius: 50%;
    object-fit: cover;
  }
  .cam {
    position: absolute;
    right: -2px;
    bottom: -2px;
    width: 30px;
    height: 30px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: var(--accent-grad);
    color: #fff;
    border: 2px solid var(--bg);
  }
  .card {
    background: color-mix(in srgb, var(--bg-2) 78%, transparent);
    border: 1px solid var(--border);
    border-radius: 16px;
    padding: 16px;
    margin-bottom: 14px;
  }
  .card.list {
    padding: 0;
    overflow: hidden;
  }
  textarea {
    width: 100%;
    min-height: 74px;
    resize: vertical;
    border-radius: 10px;
    border: 1px solid var(--border);
    background: color-mix(in srgb, var(--bg) 60%, transparent);
    padding: 10px 12px;
  }
  .lbl {
    display: block;
    font-weight: 600;
    margin-bottom: 8px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 8px;
  }
  .row.between {
    justify-content: space-between;
  }
  .row.end {
    justify-content: flex-end;
  }
  .btn {
    padding: 8px 16px;
    border-radius: 9px;
    background: var(--accent-grad);
    color: #fff;
    font-weight: 600;
  }
  .btn:disabled {
    opacity: 0.55;
  }
  .btn.ghost {
    background: color-mix(in srgb, var(--text) 9%, transparent);
    color: var(--text);
  }
  .btn.danger {
    background: color-mix(in srgb, #ff4d5e 22%, transparent);
    color: #ff8a94;
  }
  .line {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 14px 16px;
    text-align: left;
    border-bottom: 1px solid var(--border);
  }
  .line:last-child {
    border-bottom: 0;
  }
  .line.static {
    cursor: default;
  }
  .line div {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .line b {
    font-weight: 600;
  }
  .line.danger b,
  .line.danger .dim {
    color: #ff7a86;
  }
  .chev {
    color: var(--text-2);
    font-size: 20px;
    line-height: 1;
  }
  .sub {
    padding: 12px 16px 16px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    border-bottom: 1px solid var(--border);
    background: color-mix(in srgb, var(--bg) 35%, transparent);
  }
  .sub input,
  .field input {
    width: 100%;
    padding: 10px 12px;
    border-radius: 9px;
    border: 1px solid var(--border);
    background: color-mix(in srgb, var(--bg) 65%, transparent);
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: 0.87em;
    color: var(--text-2);
  }
  .group-title {
    margin: 22px 0 10px;
    font-weight: 700;
    color: var(--text-2);
    font-size: 0.9em;
    letter-spacing: 0.02em;
  }
  .priv {
    padding: 14px 16px;
    border-bottom: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .priv:last-child {
    border-bottom: 0;
  }
  .seg {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .seg button {
    padding: 7px 12px;
    border-radius: 9px;
    font-size: 0.88em;
    color: var(--text-2);
    background: color-mix(in srgb, var(--text) 6%, transparent);
  }
  .seg button.on {
    color: var(--text);
    background: color-mix(in srgb, var(--accent) 30%, transparent);
  }
  .mini {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 16px;
    border-bottom: 1px solid var(--border);
    font-size: 0.92em;
  }
  .mini button {
    color: var(--accent);
    font-weight: 600;
  }
  .dot-bad {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: #ff4d5e;
  }
</style>
