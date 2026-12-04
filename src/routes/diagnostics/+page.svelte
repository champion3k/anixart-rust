<script lang="ts">
  import { onMount } from "svelte";
  import {
    apiAuthStatus,
    apiDiscordStatus,
    apiDlDir,
    apiImageBase,
  } from "$lib/api";
  import { auth } from "$lib/stores/auth.svelte";
  import { vpn } from "$lib/stores/vpn.svelte";

  let appVersion = $state("—");
  let apiOk = $state<boolean | null>(null);
  let dlDir = $state("—");
  let imgBase = $state("—");
  let gpu = $state("проверяю…");
  let discord = $state(false);

  onMount(async () => {
    try {
      const { getVersion } = await import("@tauri-apps/api/app");
      appVersion = await getVersion();
    } catch {
      appVersion = "dev";
    }
    apiOk = await apiAuthStatus().catch(() => false);
    dlDir = await apiDlDir().catch(() => "—");
    imgBase = await apiImageBase().catch(() => "—");
    discord = await apiDiscordStatus().catch(() => false);
    try {
      const gpuApi = navigator.gpu;
      if (!gpuApi) {
        gpu = "WebGPU недоступен";
      } else {
        const adapter = await gpuApi.requestAdapter();
        if (!adapter) {
          gpu = "адаптер не найден";
        } else {
          const info = (adapter as GPUAdapter & { info?: { vendor?: string; architecture?: string; device?: string } }).info;
          gpu = [info?.vendor, info?.architecture, info?.device].filter(Boolean).join(" · ") || "WebGPU доступен";
        }
      }
    } catch {
      gpu = "ошибка WebGPU";
    }
  });
</script>

<div class="diag">
  <h1>Диагностика</h1>
  <p class="lead">Версия, WebView2, GPU, API, VPN и локальные пути.</p>

  <div class="grid">
    <div class="glass card">
      <h3>Приложение</h3>
      <div class="row"><span>Версия</span><b>{appVersion}</b></div>
      <div class="row"><span>Аккаунт</span><b>{auth.logged ? auth.login : "гость"}</b></div>
      <div class="row"><span>Discord</span><b>{discord ? "подключён" : "нет"}</b></div>
    </div>

    <div class="glass card">
      <h3>WebView2</h3>
      <div class="row"><span>User-Agent</span><code>{navigator.userAgent}</code></div>
    </div>

    <div class="glass card">
      <h3>GPU</h3>
      <div class="row"><span>WebGPU</span><b>{gpu}</b></div>
      <div class="row"><span>Anime4K</span><b>{gpu.includes("доступен") || gpu.includes("·") ? "доступен" : "нет"}</b></div>
    </div>

    <div class="glass card">
      <h3>Сеть</h3>
      <div class="row"><span>API</span><b class:ok={apiOk} class:bad={apiOk === false}>{apiOk ? "отвечает" : apiOk === false ? "нет ответа" : "…"}</b></div>
      <div class="row"><span>Картинки</span><code>{imgBase || "—"}</code></div>
      <div class="row"><span>VPN</span><b>{vpn.enabled && vpn.active ? `${vpn.active.name} · ${vpn.active.ms ?? "?"} мс` : "выкл"}</b></div>
    </div>

    <div class="glass card wide">
      <h3>Загрузки</h3>
      <div class="row"><span>Папка</span><code>{dlDir}</code></div>
    </div>
  </div>
</div>

<style>
  .diag {
    padding: 26px 34px 60px;
    max-width: 980px;
  }
  h1 {
    font-size: 1.6em;
    font-weight: 800;
    margin-bottom: 6px;
  }
  .lead {
    color: var(--text-2);
    font-size: 0.9em;
    margin: 0 0 18px;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }
  .card {
    padding: 16px 18px;
    border-radius: var(--radius);
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
  }
  .card.wide {
    grid-column: 1 / -1;
  }
  h3 {
    margin: 0 0 4px;
    font-size: 0.82em;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--text-2);
  }
  .row {
    display: flex;
    justify-content: space-between;
    gap: 14px;
    font-size: 0.88em;
    min-width: 0;
  }
  .row span {
    color: var(--text-2);
    flex: 0 0 auto;
  }
  .row b,
  .row code {
    text-align: right;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    user-select: text;
  }
  .row code {
    font-size: 0.82em;
    color: var(--text);
  }
  .ok {
    color: #2ecc71;
  }
  .bad {
    color: #ff5c6c;
  }
  @media (max-width: 760px) {
    .grid {
      grid-template-columns: 1fr;
    }
  }
</style>
