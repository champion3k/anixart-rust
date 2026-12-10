<script lang="ts">
  import { fade, scale } from "svelte/transition";
  import { onMount } from "svelte";
  import { settings, PRESETS, PRESET_LABELS } from "$lib/stores/settings.svelte";
  import { applyUiScale, getUiScale } from "$lib/uiScale";
  import { load as loadPlayer, save as savePlayer } from "$lib/player/settings.svelte";
  import { goto } from "$app/navigation";
  import { vpn } from "$lib/stores/vpn.svelte";
  import {
    apiAutostartGet,
    apiAutostartSet,
    apiCloseToTray,
    apiDiscordBrowsing,
    apiDiscordClear,
    apiDiscordEnabled,
    apiSetAdblock,
    apiSetCloseToTray,
    inTauri,
  } from "$lib/api";
  import { platform as tauriPlatform } from "@tauri-apps/plugin-os";

  let { open, onClose }: { open: boolean; onClose: () => void } = $props();

  const platform = (() => {
    try {
      return tauriPlatform();
    } catch {
      const ua = navigator.userAgent;
      if (/Android/i.test(ua)) return "android";
      if (/iPhone|iPad|iPod/i.test(ua)) return "ios";
      return "unknown";
    }
  })();
  const isMobile = platform === "android" || platform === "ios";

  let autostart = $state(false);
  let closeToTray = $state(true);
  let uiScale = $state(1);
  let discordRpc = $state(true);

  onMount(async () => {
    uiScale = getUiScale();
    discordRpc = loadPlayer().discordRpc;
    if (!inTauri) return;
    autostart = await apiAutostartGet().catch(() => false);
    closeToTray = await apiCloseToTray().catch(() => true);
  });

  function toggleDiscord() {
    discordRpc = !discordRpc;
    const p = loadPlayer();
    savePlayer({ ...p, discordRpc });
    void apiDiscordEnabled(discordRpc);
    if (!discordRpc) void apiDiscordClear();
    else void apiDiscordBrowsing("В приложении");
  }

  function onScaleInput(e: Event) {
    uiScale = applyUiScale(Number((e.currentTarget as HTMLInputElement).value));
  }

  async function toggleAutostart() {
    const next = !autostart;
    try {
      await apiAutostartSet(next);
      autostart = next;
    } catch (e) {
      alert(String((e as Error)?.message ?? e));
    }
  }

  async function toggleCloseToTray() {
    const next = !closeToTray;
    try {
      await apiSetCloseToTray(next);
      closeToTray = next;
      localStorage.setItem("anix.closeToTray", next ? "1" : "0");
    } catch (e) {
      alert(String((e as Error)?.message ?? e));
    }
  }

  const presetNames = Object.keys(PRESETS);

  function exportTheme() {
    const blob = new Blob([settings.exportJson()], { type: "application/json" });
    const a = document.createElement("a");
    a.href = URL.createObjectURL(blob);
    a.download = "anix-theme.json";
    a.click();
    URL.revokeObjectURL(a.href);
  }

  async function importTheme(e: Event) {
    const input = e.target as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    const text = await file.text();
    if (!settings.importJson(text)) alert("Не удалось прочитать файл темы");
    input.value = "";
  }

  function exportBackup() {
    const data: Record<string, string> = {};
    for (let i = 0; i < localStorage.length; i++) {
      const k = localStorage.key(i);
      if (k && k.startsWith("anix.")) data[k] = localStorage.getItem(k) ?? "";
    }
    const blob = new Blob([JSON.stringify({ app: "anix", version: 1, data }, null, 2)], {
      type: "application/json",
    });
    const a = document.createElement("a");
    a.href = URL.createObjectURL(blob);
    a.download = "anix-backup.json";
    a.click();
    URL.revokeObjectURL(a.href);
  }

  async function importBackup(e: Event) {
    const input = e.target as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    try {
      const raw = JSON.parse(await file.text()) as { data?: Record<string, string> };
      if (!raw?.data) throw new Error("нет данных");
      for (const [k, v] of Object.entries(raw.data)) {
        if (k.startsWith("anix.") && typeof v === "string") localStorage.setItem(k, v);
      }
      location.reload();
    } catch (err) {
      alert(`Не удалось импортировать: ${String((err as Error)?.message ?? err)}`);
    }
    input.value = "";
  }
</script>

{#if open}
  <div class="overlay" transition:fade={{ duration: 150 }} onclick={onClose}></div>
  <aside class="drawer" transition:scale={{ duration: 180, start: 0.98 }}>
    <header>
      <div class="head">
        <div class="logo">A</div>
        <div>
          <h3>Настройки</h3>
          <p>Anix · внешний вид и поведение</p>
        </div>
      </div>
      <button class="x" onclick={onClose} aria-label="Закрыть">
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M18 6 6 18M6 6l12 12" /></svg>
      </button>
    </header>

    <div class="body">
      <section>
        <h4>Пресеты</h4>
        <div class="chips">
          {#each presetNames as p (p)}
            <button
              class="chip preset"
              class:active={settings.value.preset === p}
              onclick={() => settings.applyPreset(p)}
            >
              <span class="dot" style="background: linear-gradient(135deg, {PRESETS[p].accent}, {PRESETS[p].accent2})"></span>
              {PRESET_LABELS[p] ?? p}
            </button>
          {/each}
        </div>
      </section>

      <section>
        <h4>Цвета</h4>
        <label class="row"><span>Акцент</span><input type="color" bind:value={settings.value.accent} /></label>
        <label class="row"><span>Градиент</span><input type="color" bind:value={settings.value.accent2} /></label>
        <label class="row"><span>Фон</span><input type="color" bind:value={settings.value.bg} /></label>
        <label class="row"><span>Панели</span><input type="color" bind:value={settings.value.bg2} /></label>
        <label class="row"><span>Текст</span><input type="color" bind:value={settings.value.text} /></label>
        <label class="row"><span>Текст-2</span><input type="color" bind:value={settings.value.text2} /></label>
      </section>

      <section>
        <h4>Интерфейс</h4>
        <label class="row col">
          <span>Скругление <em>{settings.value.radius}px</em></span>
          <input type="range" min="0" max="28" step="1" bind:value={settings.value.radius} />
        </label>
        <label class="row col">
          <span>Размытие <em>{settings.value.blur}px</em></span>
          <input type="range" min="0" max="40" step="1" bind:value={settings.value.blur} />
        </label>
        <label class="row col">
          <span>Ширина карточки <em>{settings.value.cardWidth}px</em></span>
          <input type="range" min="150" max="320" step="10" bind:value={settings.value.cardWidth} />
        </label>
        <label class="row col">
          <span>Высота баннера <em>{settings.value.heroHeight}px</em></span>
          <input type="range" min="380" max="760" step="20" bind:value={settings.value.heroHeight} />
        </label>
        <label class="row col">
          <span>Масштаб текста <em>{Math.round(settings.value.fontScale * 100)}%</em></span>
          <input type="range" min="0.8" max="1.4" step="0.05" bind:value={settings.value.fontScale} />
        </label>
        <label class="row col">
          <span>Масштаб интерфейса <em>{Math.round(uiScale * 100)}%</em></span>
          <input type="range" min="0.8" max="1.4" step="0.05" value={uiScale} oninput={onScaleInput} />
        </label>
        <p class="hint">Ctrl + / Ctrl − / Ctrl 0 — быстрый масштаб.</p>
        <label class="row col">
          <span>Плотность</span>
          <select bind:value={settings.value.density}>
            <option value="compact">Компактно</option>
            <option value="comfortable">Комфортно</option>
            <option value="spacious">Просторно</option>
          </select>
        </label>
        <label class="row check">
          <input type="checkbox" bind:checked={settings.value.showGradeBadges} />
          <span>Бейджи рейтинга на карточках</span>
        </label>
      </section>

      <section>
        <h4>Фон</h4>
        <label class="row col">
          <span>Ссылка на изображение</span>
          <input type="text" placeholder="https://..." bind:value={settings.value.bgImage} />
        </label>
        <label class="row check">
          <input type="checkbox" bind:checked={settings.value.showBgImage} />
          <span>Показывать свой фон</span>
        </label>
        <label class="row col">
          <span>Прозрачность фона <em>{Math.round(settings.value.bgImageOpacity * 100)}%</em></span>
          <input type="range" min="0.05" max="1" step="0.05" bind:value={settings.value.bgImageOpacity} />
        </label>
      </section>

      <section>
        <h4>Плеер</h4>
        <label class="row check">
          <input type="checkbox" bind:checked={settings.value.adblock} onchange={() => void apiSetAdblock(settings.value.adblock)} />
          <span>Блокировщик рекламы в плеере</span>
        </label>
        <p class="hint">Режет рекламные домены и прячет баннеры Kodik. Включается сразу.</p>
      </section>

      {#if isMobile}
        <section>
          <h4>Сеть</h4>
          <p class="hint">Если ничего не грузится — включи VPN на самом устройстве. Anixart блокирует часть IP-адресов.</p>
        </section>
      {:else}
        <section>
          <h4>Система</h4>
          <label class="row check">
            <input type="checkbox" checked={autostart} onchange={toggleAutostart} />
            <span>Запускать Anix с Windows</span>
          </label>
          <label class="row check">
            <input type="checkbox" checked={closeToTray} onchange={toggleCloseToTray} />
            <span>Закрывать в трей</span>
          </label>
          <label class="row check">
            <input type="checkbox" checked={discordRpc} onchange={toggleDiscord} />
            <span>Discord Rich Presence</span>
          </label>
          <p class="hint">Крестик прячет окно в трей; в Discord видно, что ты смотришь. Нужен запущенный Discord.</p>
        </section>

        <section>
          <h4>VPN для API</h4>
          <div class="row btns">
            <button class="pill ghost small" onclick={() => { onClose(); goto("/network"); }}>
              {vpn.enabled && vpn.active ? `${vpn.active.name} · ${vpn.active.ms ?? "?"} мс` : "Серверы и подписки"}
            </button>
          </div>
        </section>
      {/if}

      <section>
        <h4>Файл темы</h4>
        <div class="row btns">
          <button class="pill ghost small" onclick={exportTheme}>Экспорт</button>
          <label class="pill ghost small">
            Импорт
            <input type="file" accept=".json" hidden onchange={importTheme} />
          </label>
          <button class="pill ghost small danger" onclick={() => settings.reset()}>Сброс</button>
        </div>
      </section>

      <section>
        <h4>Бэкап Anix</h4>
        <p class="hint">Настройки, плеер, VPN, таймкоды и тема в одном файле.</p>
        <div class="row btns">
          <button class="pill ghost small" onclick={exportBackup}>Экспорт</button>
          <label class="pill ghost small">
            Импорт
            <input type="file" accept=".json" hidden onchange={importBackup} />
          </label>
          <button class="pill ghost small" onclick={() => { onClose(); goto("/diagnostics"); }}>Диагностика</button>
        </div>
      </section>
    </div>
  </aside>
{/if}

<style>
  .overlay {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.45);
    z-index: 90;
  }
  .drawer {
    position: fixed;
    top: 0;
    right: 0;
    bottom: 0;
    width: min(380px, 100%);
    z-index: 100;
    background: color-mix(in srgb, var(--bg-2) 92%, transparent);
    -webkit-backdrop-filter: blur(calc(var(--blur-px) * 1.5));
    backdrop-filter: blur(calc(var(--blur-px) * 1.5));
    border-left: 1px solid var(--border);
    box-shadow: -18px 0 50px rgba(0, 0, 0, 0.45);
    display: flex;
    flex-direction: column;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: calc(14px + var(--safe-top)) 20px 14px;
    border-bottom: 1px solid var(--border);
    background: linear-gradient(180deg, color-mix(in srgb, var(--accent) 9%, transparent), transparent);
  }
  .head {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .logo {
    width: 38px;
    height: 38px;
    border-radius: 12px;
    display: grid;
    place-items: center;
    background: var(--accent-grad);
    color: #fff;
    font-weight: 900;
    font-size: 1.15em;
    box-shadow: 0 8px 24px color-mix(in srgb, var(--accent) 35%, transparent);
  }
  h3 {
    font-size: 1.05em;
    font-weight: 750;
    margin: 0;
  }
  header p {
    margin: 2px 0 0;
    color: var(--text-2);
    font-size: 0.72em;
  }
  .x {
    width: 32px;
    height: 32px;
    border-radius: 50%;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--text-2);
  }
  .x:hover {
    color: var(--text);
    background: color-mix(in srgb, var(--text) 10%, transparent);
  }
  .body {
    overflow-y: auto;
    -webkit-overflow-scrolling: touch;
    padding: 14px 14px calc(28px + var(--safe-bottom));
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  section {
    padding: 13px 14px 11px;
    border-radius: 14px;
    border: 1px solid color-mix(in srgb, var(--border) 75%, transparent);
    background: color-mix(in srgb, var(--text) 3%, transparent);
  }
  section h4 {
    margin: 0 0 8px;
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 0.7em;
    font-weight: 750;
    text-transform: uppercase;
    letter-spacing: 0.09em;
    color: var(--text-2);
  }
  section h4::before {
    content: "";
    width: 4px;
    height: 12px;
    border-radius: 99px;
    background: var(--accent-grad);
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .chip.preset {
    display: inline-flex;
    gap: 8px;
    padding: 7px 14px;
  }
  .dot {
    width: 14px;
    height: 14px;
    border-radius: 50%;
    display: inline-block;
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 7px 0;
  }
  .row + .row {
    border-top: 1px solid color-mix(in srgb, var(--border) 45%, transparent);
  }
  .row.col {
    flex-direction: column;
    align-items: stretch;
    gap: 7px;
  }
  .row span {
    color: var(--text-2);
    font-size: 0.88em;
    display: flex;
    justify-content: space-between;
    gap: 8px;
  }
  .row span em {
    font-style: normal;
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }
  .row.check {
    justify-content: space-between;
    gap: 14px;
    padding: 10px 0;
    cursor: pointer;
  }
  .row.check span {
    order: 1;
    flex: 1;
    color: var(--text);
    font-size: 0.9em;
  }
  .row.check input {
    order: 2;
  }
  input[type="checkbox"] {
    appearance: none;
    -webkit-appearance: none;
    width: 42px;
    height: 24px;
    flex: 0 0 auto;
    border-radius: 999px;
    border: 1px solid color-mix(in srgb, var(--text) 22%, transparent);
    background: color-mix(in srgb, var(--text) 12%, transparent);
    position: relative;
    cursor: pointer;
    transition: background 0.18s ease, border-color 0.18s ease;
  }
  input[type="checkbox"]::after {
    content: "";
    position: absolute;
    top: 3px;
    left: 3px;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.35);
    transition: transform 0.18s ease;
  }
  input[type="checkbox"]:checked {
    background: var(--accent-grad);
    border-color: transparent;
  }
  input[type="checkbox"]:checked::after {
    transform: translateX(18px);
  }
  input[type="text"],
  select {
    width: 100%;
    padding: 8px 10px;
    border-radius: 10px;
    border: 1px solid color-mix(in srgb, var(--text) 16%, transparent);
    background: color-mix(in srgb, var(--text) 6%, transparent);
    color: var(--text);
    font: inherit;
    font-size: 0.86em;
    outline: none;
  }
  input[type="text"]:focus,
  select:focus {
    border-color: var(--accent);
  }
  input[type="range"] {
    width: 100%;
    accent-color: var(--accent);
    cursor: pointer;
  }
  .btns {
    gap: 10px;
  }
  .small {
    padding: 9px 16px;
    font-size: 0.88em;
  }
  .danger:hover {
    background: color-mix(in srgb, #e81123 25%, transparent);
  }
  .hint {
    margin: 4px 0 0;
    color: var(--text-2);
    font-size: 0.78em;
    line-height: 1.4;
  }
</style>
