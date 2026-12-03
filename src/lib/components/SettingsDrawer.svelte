<script lang="ts">
  import { fade, scale } from "svelte/transition";
  import { settings, PRESETS, PRESET_LABELS } from "$lib/stores/settings.svelte";
  import { goto } from "$app/navigation";
  import { vpn } from "$lib/stores/vpn.svelte";

  let { open, onClose }: { open: boolean; onClose: () => void } = $props();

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
</script>

{#if open}
  <div class="overlay" transition:fade={{ duration: 150 }} onclick={onClose}></div>
  <aside class="drawer" transition:scale={{ duration: 180, start: 0.98 }}>
    <header>
      <h3>Оформление</h3>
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

      <section>
        <h4>VPN для API</h4>
        <div class="row btns">
          <button class="pill ghost small" onclick={() => { onClose(); goto("/network"); }}>
            {vpn.enabled && vpn.active ? `${vpn.active.name} · ${vpn.active.ms ?? "?"} мс` : "Серверы и подписки"}
          </button>
        </div>
      </section>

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
    width: 380px;
    z-index: 100;
    background: color-mix(in srgb, var(--bg-2) 92%, transparent);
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
    padding: 16px 20px;
    border-bottom: 1px solid var(--border);
  }
  h3 {
    font-size: 1.05em;
    font-weight: 700;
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
    padding: 18px 20px 30px;
    display: flex;
    flex-direction: column;
    gap: 22px;
  }
  section h4 {
    margin: 0 0 10px;
    font-size: 0.78em;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--text-2);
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
    padding: 5px 0;
  }
  .row.col {
    flex-direction: column;
    align-items: stretch;
    gap: 6px;
  }
  .row span {
    color: var(--text-2);
    font-size: 0.9em;
    display: flex;
    justify-content: space-between;
  }
  .row span em {
    font-style: normal;
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }
  .row.check {
    justify-content: flex-start;
  }
  .row.check input {
    accent-color: var(--accent);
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
