<script lang="ts">
  import "../lib/design/app.css";
  import TitleBar from "$lib/components/TitleBar.svelte";
  import Nav from "$lib/components/Nav.svelte";
  import SettingsDrawer from "$lib/components/SettingsDrawer.svelte";
  import VpnDialog from "$lib/components/VpnDialog.svelte";
  import AuthGate from "$lib/components/AuthGate.svelte";
  import { settings } from "$lib/stores/settings.svelte";
  import { auth } from "$lib/stores/auth.svelte";
  import { vpn } from "$lib/stores/vpn.svelte";
  import { setImageProxyBase } from "$lib/images";
  import { applyUiScale, getUiScale, nudgeUiScale, resetUiScale } from "$lib/uiScale";
  import { page } from "$app/state";
  import { goto } from "$app/navigation";
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";

  import { apiSetAdblock, apiSetCloseToTray, apiDiscordBrowsing, apiImageBase, apiTakeDeeplink, apiUpdateCheck, apiUpdateInstall, inTauri } from "$lib/api";
  import { load as loadPlayer } from "$lib/player/settings.svelte";

  let { children } = $props();

  let drawerOpen = $state(false);
  let guest = $state(false);
  let authOpen = $state(false);
  let updateVersion = $state<string | null>(null);
  let updateBusy = $state(false);

  function continueAsGuest() {
    if (authOpen) {
      authOpen = false;
      return;
    }
    localStorage.setItem("anix.guest", "1");
    guest = true;
  }

  async function installUpdate() {
    if (!updateVersion || updateBusy) return;
    const ok = confirm(`Установить Anix ${updateVersion}? Приложение закроется и запустит установщик.`);
    if (!ok) return;
    updateBusy = true;
    try {
      await apiUpdateInstall();
    } catch (e) {
      updateBusy = false;
      alert(`Не удалось установить обновление: ${String((e as Error)?.message ?? e)}`);
    }
  }

  // в плеере навигация не нужна
  const watchRoute = $derived(/\/release\/\d+\/watch/.test(page.url.pathname));

  $effect(() => {
    // применяет тему и сохраняет настройки при любом изменении
    void settings.value;
    settings.apply();
  });

  $effect(() => {
    auth.refresh();
  });

  $effect(() => {
    if (auth.logged) authOpen = false;
  });

  onMount(() => {
    guest = localStorage.getItem("anix.guest") === "1";
    applyUiScale(getUiScale());
    const onZoomKey = (e: KeyboardEvent) => {
      if (!e.ctrlKey || e.altKey || e.metaKey) return;
      if (e.code === "Equal" || e.code === "NumpadAdd") {
        e.preventDefault();
        nudgeUiScale(0.05);
      } else if (e.code === "Minus" || e.code === "NumpadSubtract") {
        e.preventDefault();
        nudgeUiScale(-0.05);
      } else if (e.code === "Digit0" || e.code === "Numpad0") {
        e.preventDefault();
        resetUiScale();
      }
    };
    window.addEventListener("keydown", onZoomKey);
    const onAuth = () => (authOpen = true);
    window.addEventListener("anix:login", onAuth);
    let unDeep: (() => void) | null = null;
    const openDeep = (path: string | null) => {
      if (path) void goto(path);
    };
    apiTakeDeeplink().then(openDeep).catch(() => {});
    listen<string>("deep-link", (e) => openDeep(e.payload))
      .then((u) => (unDeep = u))
      .catch(() => {});
    void vpn.boot();
    if (inTauri) {
      void apiSetCloseToTray(localStorage.getItem("anix.closeToTray") !== "0");
      apiUpdateCheck().then((v) => (updateVersion = v)).catch(() => {});
      const loadBase = (left: number) => {
        apiImageBase()
          .then((b) => {
            if (b) setImageProxyBase(b);
            else if (left > 0) setTimeout(() => loadBase(left - 1), 500);
          })
          .catch(() => {});
      };
      loadBase(6);
    }
    return () => {
      window.removeEventListener("keydown", onZoomKey);
      window.removeEventListener("anix:login", onAuth);
      unDeep?.();
    };
  });

  // синхронизируем блокировщик рекламы с настройкой
  $effect(() => {
    const on = settings.value.adblock;
    if (inTauri) void apiSetAdblock(on);
  });

  // Discord: на всех экранах, кроме плеера, показываем «в приложении».
  $effect(() => {
    const path = page.url.pathname;
    if (!inTauri || /\/release\/\d+\/watch/.test(path)) return;
    if (!loadPlayer().discordRpc) return;
    const label = path === "/"
      ? "Главная"
      : path.startsWith("/catalog")
        ? "Каталог"
        : path.startsWith("/schedule")
          ? "Расписание"
          : path.startsWith("/downloads")
            ? "Загрузки"
            : path.startsWith("/lists")
              ? "Мои списки"
              : path.startsWith("/profile")
                ? "Профиль"
                : "В приложении";
    void apiDiscordBrowsing(label);
  });
</script>

<TitleBar />
{#if updateVersion}
  <button class="update-toast" onclick={installUpdate} disabled={updateBusy}>
    {updateBusy ? "Устанавливаю обновление…" : `Доступно обновление ${updateVersion} — установить`}
  </button>
{/if}
{#if !watchRoute}
  <Nav onSettings={() => (drawerOpen = true)} onLogin={() => (authOpen = true)}>
    {@render children()}
  </Nav>
{:else}
  <div class="watch-host">
    {@render children()}
  </div>
{/if}
<SettingsDrawer open={drawerOpen} onClose={() => (drawerOpen = false)} />
<VpnDialog />
{#if !auth.logged && (!guest || authOpen)}
  <AuthGate onGuest={continueAsGuest} />
{/if}

<style>
  .watch-host {
    position: fixed;
    inset: var(--titlebar-h) 0 0 0;
  }
  @media (pointer: coarse) {
    .update-toast {
      right: 12px;
      left: 12px;
      bottom: calc(12px + var(--safe-bottom));
      padding: 14px;
      text-align: center;
    }
  }
  .update-toast {
    position: fixed;
    right: 18px;
    bottom: 18px;
    z-index: 300;
    padding: 11px 16px;
    border-radius: 10px;
    border: 1px solid color-mix(in srgb, var(--accent) 55%, transparent);
    background: color-mix(in srgb, var(--bg-2) 92%, transparent);
    color: var(--text);
    font: inherit;
    font-size: 0.88em;
    font-weight: 600;
    box-shadow: 0 12px 40px rgba(0, 0, 0, 0.5);
    -webkit-backdrop-filter: blur(12px);
    backdrop-filter: blur(12px);
    cursor: pointer;
  }
  .update-toast:hover {
    background: color-mix(in srgb, var(--accent) 18%, var(--bg-2));
  }
  .update-toast:disabled {
    opacity: 0.7;
    cursor: default;
  }
</style>
