<script lang="ts">
  import { onMount } from "svelte";
  import { goto } from "$app/navigation";
  import { vpn } from "$lib/stores/vpn.svelte";
  import { apiVpnMirrors, apiVpnPing, inTauri } from "$lib/api";

  let q = $state("");
  let modal = $state(false);
  let addType = $state<"sub" | "config" | "json" | "qr">("sub");
  let addName = $state("");
  let addValue = $state("");
  let addInsecure = $state(false);
  let addHidden = $state(false);
  let addEncrypted = $state(false);
  let mirrors = $state<string[]>([]);
  let mirrorPing = $state<Record<string, { ms?: number; status?: number; err?: string }>>({});
  let mirrorBusy = $state(false);

  const PING_MODES: { v: "get" | "head" | "tcp" | "icmp"; l: string; d: string }[] = [
    { v: "get", l: "via Proxy GET", d: "HTTP-запрос через прокси" },
    { v: "head", l: "via Proxy HEAD", d: "только заголовки, чуть легче" },
    { v: "tcp", l: "TCP", d: "время соединения с сервером" },
    { v: "icmp", l: "ICMP", d: "системный ping, напрямую" },
  ];

  const filtered = $derived(
    vpn.servers.filter(
      (s) =>
        !q.trim() ||
        s.name.toLowerCase().includes(q.toLowerCase()) ||
        (s.url ?? "").toLowerCase().includes(q.toLowerCase()) ||
        (s.host ?? "").toLowerCase().includes(q.toLowerCase())
    )
  );

  function host(url: string): string {
    try {
      const u = new URL(url.replace(/^socks5h?:\/\//i, "http://"));
      return u.host + (u.username ? " · auth" : "");
    } catch {
      return url;
    }
  }

  function openModal() {
    addType = "sub";
    addName = "";
    addValue = "";
    addInsecure = false;
    addHidden = false;
    addEncrypted = false;
    modal = true;
  }

  async function submitAdd() {
    let ok = false;
    if (addType === "sub") ok = await vpn.addSubscription(addValue, addName, addInsecure);
    else if (addType === "json") ok = vpn.addJson(addValue, addName);
    else if (/^(vless|trojan|ss|vmess):\/\//i.test(addValue.trim()))
      ok = vpn.addUri(addValue, addName, addInsecure);
    else ok = vpn.add(addName, addValue);
    if (ok) modal = false;
  }

  async function checkMirrors() {
    mirrorBusy = true;
    const url = vpn.enabled ? vpn.runtimeProxy : null;
    const next: typeof mirrorPing = {};
    await Promise.all(
      mirrors.map(async (m) => {
        try {
          const r = await apiVpnPing(url, {
            target: `${m}/release/random`,
            mode: vpn.pingMode === "tcp" || vpn.pingMode === "icmp" ? "get" : vpn.pingMode,
          });
          next[m] = { ms: r.ms, status: r.status };
        } catch (e) {
          next[m] = { err: String((e as Error)?.message ?? e) };
        }
      })
    );
    mirrorPing = next;
    mirrorBusy = false;
  }

  onMount(() => {
    void vpn.boot();
    if (inTauri) void apiVpnMirrors().then((m) => (mirrors = m)).catch(() => {});
  });
</script>

<svelte:head><title>Серверы — Anix</title></svelte:head>

<div class="page">
  <div class="pane left">
    <div class="head">
      <h1>Серверы</h1>
      <button class="round" title="Добавить сервер" aria-label="Добавить сервер" onclick={openModal}>
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="M12 5v14M5 12h14" /></svg>
      </button>
    </div>
    <div class="hint">
      Прокси только для API Anixart: каталог, профиль, вход. Видео и картинки идут напрямую.
    </div>
    <input class="search" bind:value={q} placeholder="Поиск по серверам" />

    <div class="list">
      {#if !filtered.length}
        <div class="empty">
          Пока пусто. Добавь подписку или прокси — «+» сверху.
        </div>
      {/if}
      {#each filtered as s (s.id)}
        <button
          class="srv"
          class:active={vpn.activeId === s.id}
          class:on={vpn.enabled && vpn.activeId === s.id}
          onclick={() => vpn.connect(s.id)}
        >
          <span class="flag" class:green={s.status === 200} class:red={s.status && s.status !== 200}></span>
          <span class="meta">
            <b>{s.name}</b>
            <small>
              {#if s.kind === "vless"}VLESS · {s.host}:{s.port}
              {:else if s.kind === "json"}JSON · Xray
              {:else}{host(s.url ?? "")}{/if}
            </small>
          </span>
          <span class="ms" class:bad={s.error || s.status === 403}>
            {s.error ? "ошибка" : s.ms != null ? `${s.ms} мс` : "—"}
          </span>
          <span class="del" role="button" tabindex="0" title="Удалить"
            onclick={(e) => { e.stopPropagation(); vpn.remove(s.id); }}
            onkeydown={(e) => { if (e.key === "Enter") { e.stopPropagation(); vpn.remove(s.id); } }}>×</span>
        </button>
      {/each}
    </div>

    {#if vpn.note}<div class="note">{vpn.note}</div>{/if}
  </div>

  <div class="pane right">
    <div class="mode-row">
      <span>Режим</span>
      <select disabled title="TUN требует драйвер и админ-права">
        <option>Прокси — только API Anixart</option>
        <option>TUN — Xray TUN (недоступно)</option>
      </select>
    </div>
    <div class="power-wrap">
      <button
        class="power"
        class:on={vpn.enabled}
        disabled={vpn.busy || !vpn.active}
        onclick={() => (vpn.enabled ? vpn.disconnect() : vpn.connect())}
      >
        <svg width="42" height="42" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round">
          <path d="M12 3v9" />
          <path d="M6.3 6.3a8 8 0 1 0 11.4 0" />
        </svg>
      </button>
      <div class="state">{vpn.enabled ? "Подключено" : "Отключено"}</div>
      <div class="srv-name">{vpn.active?.name ?? "Сервер не выбран"}</div>
      {#if vpn.active?.kind === "vless"}
        <div class="srv-url">VLESS · {vpn.active?.host}:{vpn.active?.port}</div>
      {:else if vpn.active?.url}
        <div class="srv-url">{host(vpn.active.url)}</div>
      {/if}
      <div class="actions">
        <button class="primary" disabled={!vpn.active || vpn.busy} onclick={async () => { if (vpn.active) { const id = vpn.active.id; await vpn.ping(id); } }}>
          Тест пинга
        </button>
        <button class="ghost" disabled={vpn.busy} onclick={() => vpn.pingAll()}>Проверить все</button>
      </div>
      {#if vpn.active?.ms != null}
        <div class="latency" class:bad={vpn.active.status === 403}>
          {vpn.active.ms} мс · HTTP {vpn.active.status ?? "?"}
        </div>
      {/if}
    </div>

    <div class="pingbox">
      <div class="row between">
        <h2>Тип пинга</h2>
        <span class="hint small">ICMP идёт напрямую, без прокси</span>
      </div>
      <div class="ping-list">
        {#each PING_MODES as p (p.v)}
          <button class="ping-opt" class:on={vpn.pingMode === p.v} onclick={() => vpn.setPingMode(p.v)}>
            <span class="radio"></span>
            <span class="ping-text"><b>{p.l}</b><small>{p.d}</small></span>
          </button>
        {/each}
      </div>
    </div>

    <div class="mirrors">
      <div class="row between">
        <h2>Зеркала API</h2>
        <button class="ghost sm" onclick={checkMirrors} disabled={mirrorBusy}>
          {mirrorBusy ? "Проверяю…" : "Пинг"}
        </button>
      </div>
      {#each mirrors as m (m)}
        {@const r = mirrorPing[m]}
        <div class="mirror">
          <span>{m.replace("https://", "")}</span>
          <span class="ms" class:bad={r?.status === 403 || r?.err}>
            {r?.err ? "нет" : r?.ms != null ? `${r.ms} мс` : "—"}
            {#if r?.status != null}<small>HTTP {r.status}</small>{/if}
          </span>
        </div>
      {/each}
      <div class="hint small">
        Пинг считается через {vpn.enabled ? "активный прокси" : "прямое соединение"} до /release/random.
      </div>
    </div>

    <div class="foot">
      Поддерживаются VLESS-подписки и HTTP/SOCKS5-прокси. Xray качается автоматически при первом подключении.
      <button class="link" onclick={() => goto("/")}>Готово</button>
    </div>
  </div>
</div>

{#if modal}
  <div class="ovl" onclick={() => (modal = false)} role="presentation"></div>
  <div class="modal" role="dialog" aria-modal="true" aria-label="Добавить сервер">
    <header>
      <h2>Добавить сервер</h2>
      <button class="x" onclick={() => (modal = false)} aria-label="Закрыть">×</button>
    </header>
    <label class="fl">
      <span>Тип</span>
      <select bind:value={addType}>
        <option value="sub">Подписка</option>
        <option value="config">Конфигурация</option>
        <option value="json">JSON</option>
        <option value="qr">QR-код</option>
      </select>
    </label>
    <label class="fl">
      <span>{addType === "sub" ? "Имя подписки" : "Имя сервера"}</span>
      <input bind:value={addName} placeholder="необязательно" />
    </label>
    {#if addType === "sub"}
      <label class="fl">
        <span>URL подписки</span>
        <input bind:value={addValue} placeholder="https://…/sub/…" />
      </label>
    {:else if addType === "json"}
      <label class="fl">
        <span>JSON Xray</span>
        <textarea bind:value={addValue} rows="6" placeholder="JSON Xray: outbounds, inbounds…"></textarea>
      </label>
    {:else if addType === "qr"}
      <label class="fl">
        <span>Содержимое QR-кода</span>
        <textarea bind:value={addValue} rows="4" placeholder="vless://…"></textarea>
      </label>
    {:else}
      <label class="fl">
        <span>Ссылка конфигурации или прокси</span>
        <textarea bind:value={addValue} rows="4" placeholder="vless://… или socks5://host:1080"></textarea>
      </label>
    {/if}

    <div class="opts">
      <label class="opt">
        <span><b>Скрыть настройки сервера</b><small>Вы не сможете редактировать настройки сервера в этой подписке</small></span>
        <input type="checkbox" bind:checked={addHidden} />
      </label>
      <label class="opt">
        <span><b>Зашифрованная подписка</b><small>Ссылка, которую вы добавляете, зашифрована</small></span>
        <input type="checkbox" bind:checked={addEncrypted} />
      </label>
      <label class="opt">
        <span><b>Разрешить небезопасное подключение</b><small>Разрешить незашифрованные подключения</small></span>
        <input type="checkbox" bind:checked={addInsecure} />
      </label>
    </div>
    <p class="hint small">
      Если вы включите скрытые настройки сервера или добавите зашифрованную подписку, вы больше не сможете редактировать эту подписку.
    </p>
    <div class="modal-foot">
      <button class="primary" onclick={submitAdd} disabled={vpn.busy}>
        {vpn.busy ? "Загружаю…" : "Добавить"}
      </button>
    </div>
  </div>
{/if}

<style>
  .page {
    display: grid;
    grid-template-columns: 390px 1fr;
    gap: 18px;
    padding: 22px 26px 30px;
    height: 100%;
  }
  .pane {
    background: color-mix(in srgb, var(--bg-2) 80%, transparent);
    border: 1px solid var(--border);
    border-radius: 18px;
    padding: 18px;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: 34px;
    gap: 12px;
  }
  h1 {
    font-size: 1.45em;
    line-height: 1.1;
  }
  h2 {
    font-size: 0.98em;
    color: var(--text-2);
  }
  .round {
    width: 34px;
    height: 34px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    padding: 0;
    line-height: 0;
    flex: none;
    background: color-mix(in srgb, var(--text) 8%, transparent);
  }
  .round svg {
    display: block;
  }
  .round:hover {
    background: color-mix(in srgb, var(--text) 14%, transparent);
  }
  .hint {
    margin: 8px 0 12px;
    color: var(--text-2);
    font-size: 0.85em;
    line-height: 1.4;
  }
  .hint.small {
    font-size: 0.78em;
  }
  .search {
    width: 100%;
    padding: 10px 12px;
    border-radius: 10px;
    border: 1px solid var(--border);
    background: color-mix(in srgb, var(--bg) 60%, transparent);
    margin-bottom: 12px;
  }
  .add {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin-bottom: 12px;
  }
  .tabs {
    display: flex;
    gap: 6px;
    margin-bottom: 2px;
  }
  .tabs button {
    padding: 6px 12px;
    border-radius: 8px;
    font-size: 0.85em;
    color: var(--text-2);
    background: color-mix(in srgb, var(--text) 6%, transparent);
  }
  .tabs button.on {
    color: var(--text);
    background: color-mix(in srgb, var(--accent) 30%, transparent);
  }
  .add input {
    width: 100%;
    padding: 9px 11px;
    border-radius: 9px;
    border: 1px solid var(--border);
    background: color-mix(in srgb, var(--bg) 65%, transparent);
    font-size: 0.9em;
  }
  .row {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .row.between {
    justify-content: space-between;
  }
  .list {
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin: 0 -6px;
    padding: 0 6px;
  }
  .empty {
    color: var(--text-2);
    font-size: 0.88em;
    padding: 18px 6px;
    line-height: 1.5;
  }
  .srv {
    position: relative;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px;
    border-radius: 10px;
    text-align: left;
    border: 1px solid transparent;
  }
  .srv:hover {
    background: color-mix(in srgb, var(--text) 5%, transparent);
  }
  .srv.active {
    background: color-mix(in srgb, var(--accent) 12%, transparent);
    border-color: color-mix(in srgb, var(--accent) 32%, transparent);
  }
  .flag {
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: color-mix(in srgb, var(--text) 30%, transparent);
    flex: none;
  }
  .flag.green {
    background: #43d17c;
  }
  .flag.red {
    background: #ff5d6c;
  }
  .meta {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    flex: 1;
  }
  .meta b {
    font-size: 0.94em;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  small {
    color: var(--text-2);
    font-size: 0.76em;
  }
  .meta small {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .ms {
    font-size: 0.8em;
    color: var(--text-2);
    flex: none;
  }
  .ms.bad {
    color: #ff8a94;
  }
  .del {
    position: absolute;
    right: 6px;
    top: 6px;
    width: 18px;
    height: 18px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    color: var(--text-2);
    opacity: 0;
    cursor: pointer;
  }
  .srv:hover .del {
    opacity: 1;
  }
  .del:hover {
    background: color-mix(in srgb, #ff4d5e 30%, transparent);
    color: #fff;
  }
  .note {
    margin-top: 10px;
    font-size: 0.85em;
    line-height: 1.4;
    color: var(--text-2);
  }
  .right {
    align-items: center;
    gap: 22px;
    overflow-y: auto;
  }
  .mode-row {
    width: min(560px, 100%);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    color: var(--text-2);
    font-size: 0.88em;
  }
  .mode-row select {
    width: 300px;
    padding: 9px 10px;
    border-radius: 9px;
    border: 1px solid var(--border);
    background: color-mix(in srgb, var(--bg) 65%, transparent);
    color: var(--text);
  }
  .pingbox {
    width: min(560px, 100%);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .ping-list {
    display: flex;
    flex-direction: column;
    border-radius: 12px;
    overflow: hidden;
    border: 1px solid var(--border);
  }
  .ping-opt {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
    text-align: left;
    border-bottom: 1px solid var(--border);
    background: color-mix(in srgb, var(--bg) 30%, transparent);
  }
  .ping-opt:last-child {
    border-bottom: 0;
  }
  .ping-opt:hover {
    background: color-mix(in srgb, var(--text) 6%, transparent);
  }
  .radio {
    width: 16px;
    height: 16px;
    border-radius: 50%;
    border: 2px solid color-mix(in srgb, var(--text) 35%, transparent);
    flex: none;
  }
  .ping-opt.on .radio {
    border-color: var(--accent);
    box-shadow: inset 0 0 0 4px var(--accent);
  }
  .ping-text {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .ping-text b {
    font-size: 0.9em;
    font-weight: 600;
  }
  .ping-text small {
    font-size: 0.76em;
  }
  .ovl {
    position: fixed;
    inset: 0;
    z-index: 200;
    background: rgba(0, 0, 0, 0.55);
    -webkit-backdrop-filter: blur(2px);
    backdrop-filter: blur(2px);
  }
  .modal {
    position: fixed;
    inset: 0;
    margin: auto;
    z-index: 210;
    width: min(560px, calc(100vw - 32px));
    max-height: calc(100vh - 60px);
    overflow-y: auto;
    padding: 20px;
    border-radius: 16px;
    background: color-mix(in srgb, var(--bg-2) 96%, transparent);
    border: 1px solid var(--border);
    box-shadow: 0 24px 70px rgba(0, 0, 0, 0.6);
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .modal header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .modal h2 {
    font-size: 1.15em;
    color: var(--text);
  }
  .modal .x {
    width: 30px;
    height: 30px;
    border-radius: 50%;
    font-size: 20px;
    line-height: 1;
    color: var(--text-2);
    background: color-mix(in srgb, var(--text) 7%, transparent);
  }
  .fl {
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: 0.86em;
    color: var(--text-2);
  }
  .fl input,
  .fl select,
  .fl textarea {
    width: 100%;
    padding: 9px 11px;
    border-radius: 9px;
    border: 1px solid var(--border);
    background: color-mix(in srgb, var(--bg) 65%, transparent);
    color: var(--text);
    font-size: 1.05em;
    resize: vertical;
  }
  .fl textarea {
    font-family: ui-monospace, Consolas, monospace;
    font-size: 0.9em;
  }
  .opts {
    display: flex;
    flex-direction: column;
    border-top: 1px solid var(--border);
  }
  .opt {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 14px;
    padding: 10px 0;
    border-bottom: 1px solid var(--border);
  }
  .opt span {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .opt b {
    font-size: 0.9em;
    font-weight: 600;
  }
  .opt small {
    font-size: 0.78em;
  }
  .opt input[type="checkbox"] {
    width: 38px;
    height: 20px;
    accent-color: var(--accent);
  }
  .modal-foot {
    display: flex;
    justify-content: flex-end;
    padding-top: 4px;
  }
  .power-wrap {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding-top: 18px;
  }
  .power {
    width: 132px;
    height: 132px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    color: var(--text-2);
    border: 2px solid color-mix(in srgb, var(--text) 16%, transparent);
    background: radial-gradient(circle at 50% 40%, color-mix(in srgb, var(--text) 6%, transparent), transparent 70%);
    transition: 0.25s ease;
  }
  .power:hover {
    border-color: color-mix(in srgb, var(--text) 30%, transparent);
    color: var(--text);
  }
  .power.on {
    color: #fff;
    border-color: transparent;
    background: var(--accent-grad);
    box-shadow: 0 0 0 10px color-mix(in srgb, var(--accent) 14%, transparent), 0 18px 50px color-mix(in srgb, var(--accent) 30%, transparent);
  }
  .power:disabled {
    opacity: 0.5;
  }
  .state {
    font-weight: 700;
  }
  .srv-name {
    font-size: 1.05em;
  }
  .srv-url {
    color: var(--text-2);
    font-size: 0.82em;
  }
  .actions {
    display: flex;
    gap: 8px;
    margin-top: 6px;
  }
  .primary,
  .ghost {
    padding: 9px 16px;
    border-radius: 9px;
    font-weight: 600;
    font-size: 0.9em;
  }
  .primary {
    background: var(--accent-grad);
    color: #fff;
  }
  .ghost {
    background: color-mix(in srgb, var(--text) 8%, transparent);
    color: var(--text);
  }
  .ghost.sm {
    padding: 5px 10px;
    font-size: 0.8em;
  }
  .primary:disabled,
  .ghost:disabled {
    opacity: 0.55;
  }
  .latency {
    font-size: 0.85em;
    color: var(--text-2);
  }
  .latency.bad {
    color: #ff8a94;
  }
  .mirrors {
    width: min(560px, 100%);
    border-top: 1px solid var(--border);
    padding-top: 14px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .mirror {
    display: flex;
    justify-content: space-between;
    font-size: 0.87em;
    padding: 6px 2px;
    border-bottom: 1px solid color-mix(in srgb, var(--border) 60%, transparent);
  }
  .mirror .ms {
    display: flex;
    gap: 6px;
    align-items: baseline;
  }
  .foot {
    margin-top: auto;
    color: var(--text-2);
    font-size: 0.8em;
    line-height: 1.5;
    display: flex;
    gap: 12px;
    align-items: center;
    flex-wrap: wrap;
  }
  .link {
    color: var(--accent);
    font-weight: 600;
  }
  @media (max-width: 900px) {
    .page {
      grid-template-columns: 1fr;
    }
  }
</style>
