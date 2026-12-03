<script lang="ts">
  import "../lib/design/app.css";
  import TitleBar from "$lib/components/TitleBar.svelte";
  import Nav from "$lib/components/Nav.svelte";
  import SettingsDrawer from "$lib/components/SettingsDrawer.svelte";
  import VpnDialog from "$lib/components/VpnDialog.svelte";
  import { settings } from "$lib/stores/settings.svelte";
  import { auth } from "$lib/stores/auth.svelte";
  import { vpn } from "$lib/stores/vpn.svelte";
  import { setImageProxyBase } from "$lib/images";
  import { page } from "$app/state";
  import { onMount } from "svelte";

  import { apiSetAdblock, apiImageBase, inTauri } from "$lib/api";

  let { children } = $props();

  let drawerOpen = $state(false);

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

  onMount(() => {
    void vpn.boot();
    if (inTauri) {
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
  });

  // синхронизируем блокировщик рекламы с настройкой
  $effect(() => {
    const on = settings.value.adblock;
    if (inTauri) void apiSetAdblock(on);
  });
</script>

<TitleBar />
{#if !watchRoute}
  <Nav onSettings={() => (drawerOpen = true)}>
    {@render children()}
  </Nav>
{:else}
  <div class="watch-host">
    {@render children()}
  </div>
{/if}
<SettingsDrawer open={drawerOpen} onClose={() => (drawerOpen = false)} />
<VpnDialog />

<style>
  .watch-host {
    position: fixed;
    inset: var(--titlebar-h) 0 0 0;
  }
</style>
