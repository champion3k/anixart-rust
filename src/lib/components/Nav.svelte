<script lang="ts">
  import { page } from "$app/state";
  import { auth } from "$lib/stores/auth.svelte";
  import { img } from "$lib/images";

  let { onSettings, onLogin, children }: { onSettings: () => void; onLogin: () => void; children: any } = $props();

  const links = [
    { href: "/", label: "Главная" },
    { href: "/catalog", label: "Каталог" },
    { href: "/schedule", label: "Расписание" },
    { href: "/downloads", label: "Загрузки" },
    { href: "/lists", label: "Мои списки" },
  ];

  const NAV_ICONS: Record<string, string> = {
    "/": `<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="m3 10 9-7 9 7v9a2 2 0 0 1-2 2h-4v-6H9v6H5a2 2 0 0 1-2-2z"/></svg>`,
    "/catalog": `<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="7.5" height="7.5" rx="2"/><rect x="13.5" y="3" width="7.5" height="7.5" rx="2"/><rect x="3" y="13.5" width="7.5" height="7.5" rx="2"/><rect x="13.5" y="13.5" width="7.5" height="7.5" rx="2"/></svg>`,
    "/schedule": `<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="5" width="18" height="16" rx="3"/><path d="M8 3v4M16 3v4M3 11h18"/></svg>`,
    "/downloads": `<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3v12"/><path d="m7 11 5 5 5-5"/><path d="M4 21h16"/></svg>`,
    "/lists": `<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M5 4h11a3 3 0 0 1 3 3v13H8a3 3 0 0 1-3-3z"/><path d="M9 9h7M9 13h7"/></svg>`,
  };

  let scrolled = $state(false);
  let hidden = $state(false);
  let lastY = 0;

  function onScroll(e: Event) {
    const y = (e.target as HTMLElement).scrollTop;
    scrolled = y > 24;
    hidden = y > lastY && y > 120;
    lastY = y;
  }
</script>

<div class="content" onscroll={onScroll}>
  <header class="nav" class:scrolled class:hidden>
    <a class="logo" href="/"><span class="mark"></span><span>Anix</span></a>
    <nav class="topnav">
      {#each links as l (l.href)}
        <a href={l.href} class:active={page.url.pathname === l.href}>{l.label}</a>
      {/each}
    </nav>
    <div class="right">
      <a class="icon" href="/network" title="VPN для API">
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="12" cy="12" r="9" /><path d="M3 12h18M12 3c3 3.5 3 14.5 0 18M12 3c-3 3.5-3 14.5 0 18" /></svg>
      </a>
      <a class="icon" href="/catalog" title="Поиск">
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="11" cy="11" r="7" /><path d="m20 20-3.5-3.5" /></svg>
      </a>
      <button class="icon" title="Настройки оформления" onclick={onSettings}>
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="12" cy="12" r="3" /><path d="M19.4 15a1.7 1.7 0 0 0 .34 1.87l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.7 1.7 0 0 0-1.87-.34 1.7 1.7 0 0 0-1 1.55V21a2 2 0 1 1-4 0v-.09a1.7 1.7 0 0 0-1-1.55 1.7 1.7 0 0 0-1.87.34l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.7 1.7 0 0 0 .34-1.87 1.7 1.7 0 0 0-1.55-1H3a2 2 0 1 1 0-4h.09a1.7 1.7 0 0 0 1.55-1 1.7 1.7 0 0 0-.34-1.87l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.7 1.7 0 0 0 1.87.34h.01a1.7 1.7 0 0 0 1-1.55V3a2 2 0 1 1 4 0v.09a1.7 1.7 0 0 0 1 1.55 1.7 1.7 0 0 0 1.87-.34l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.7 1.7 0 0 0-.34 1.87v.01a1.7 1.7 0 0 0 1.55 1H21a2 2 0 1 1 0 4h-.09a1.7 1.7 0 0 0-1.55 1Z" /></svg>
      </button>
      {#if auth.logged}
        <a class="avatar" href="/profile/{auth.profileId}" title={auth.login ?? ""}>
          {#if auth.avatar}
            <img
              src={img(auth.avatar)}
              alt=""
              onerror={(e) => {
                const el = e.currentTarget as HTMLImageElement;
                el.replaceWith(document.createTextNode((auth.login ?? "?").slice(0, 1).toUpperCase()));
              }}
            />
          {:else}
            {(auth.login ?? "?").slice(0, 1).toUpperCase()}
          {/if}
        </a>
      {:else}
        <button class="login" type="button" onclick={onLogin}>Войти</button>
      {/if}
    </div>
  </header>

  <nav class="bottomnav">
    {#each links as l (l.href)}
      <a href={l.href} class:active={page.url.pathname === l.href}>
        <span class="ic">{@html NAV_ICONS[l.href]}</span>
        <span>{l.label}</span>
      </a>
    {/each}
  </nav>

  <div class="page">
    {@render children()}
  </div>
</div>

<style>
  .content {
    position: fixed;
    top: var(--titlebar-h);
    left: 0;
    right: 0;
    bottom: 0;
    overflow-y: auto;
    overflow-x: hidden;
    padding-bottom: calc(var(--bottomnav-h) + var(--safe-bottom));
  }
  .nav {
    position: sticky;
    top: 0;
    z-index: 50;
    height: var(--nav-h);
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
    padding: 0 28px;
    transition: background 0.25s ease, box-shadow 0.25s ease, transform 0.25s ease;
  }
  .nav.hidden {
    transform: translateY(-100%);
  }
  .nav.scrolled {
    background: color-mix(in srgb, var(--bg) calc(var(--glass) * 100%), transparent);
    -webkit-backdrop-filter: blur(var(--blur-px)) saturate(1.2);
    backdrop-filter: blur(var(--blur-px)) saturate(1.2);
    box-shadow: 0 6px 24px rgba(0, 0, 0, 0.25);
  }
  .logo {
    display: flex;
    align-items: center;
    gap: 9px;
    font-weight: 800;
    font-size: 22px;
    justify-self: start;
  }
  .logo .mark {
    width: 26px;
    height: 26px;
    background: var(--accent);
    -webkit-mask: url(/anix-mark.svg) center / contain no-repeat;
    mask: url(/anix-mark.svg) center / contain no-repeat;
  }
  .logo span {
    background: var(--accent-grad);
    -webkit-background-clip: text;
    background-clip: text;
    color: transparent;
  }
  nav {
    display: flex;
    gap: 34px;
  }
  nav a {
    color: var(--text-2);
    font-weight: 600;
    font-size: 0.95em;
    padding: 6px 2px;
    position: relative;
    transition: color 0.15s ease;
  }
  nav a:hover {
    color: var(--text);
  }
  nav a.active {
    color: var(--text);
  }
  nav a.active::after {
    content: "";
    position: absolute;
    left: 0;
    right: 0;
    bottom: -2px;
    height: 2px;
    border-radius: 2px;
    background: var(--accent-grad);
  }
  .nav nav {
    grid-column: 2;
  }
  .nav .right {
    grid-column: 3;
    justify-self: end;
  }
  .right {
    justify-self: end;
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .icon {
    width: 36px;
    height: 36px;
    border-radius: 50%;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--text);
    background: color-mix(in srgb, var(--text) 8%, transparent);
    transition: background 0.15s ease, transform 0.15s ease;
  }
  .icon:hover {
    background: color-mix(in srgb, var(--text) 16%, transparent);
    transform: scale(1.06);
  }
  .avatar {
    width: 34px;
    height: 34px;
    border-radius: 50%;
    background: var(--accent-grad);
    color: #fff;
    font-weight: 700;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    overflow: hidden;
  }
  .avatar img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .login {
    color: var(--text);
    font: inherit;
    font-size: 0.9em;
    font-weight: 600;
    padding: 8px 18px;
    border: 0;
    border-radius: 999px;
    background: color-mix(in srgb, var(--text) 10%, transparent);
    cursor: pointer;
    transition: background 0.15s ease;
  }
  .login:hover {
    background: color-mix(in srgb, var(--text) 18%, transparent);
  }
  .page {
    min-height: calc(100vh - var(--titlebar-h) - var(--nav-h));
  }
  .bottomnav {
    display: none;
  }
  @media (pointer: coarse) {
    .nav {
      grid-template-columns: auto minmax(0, 1fr) auto;
      gap: 10px;
      padding: 0 12px;
    }
    .topnav {
      display: none;
    }
    .logo {
      font-size: 18px;
    }
    .right {
      gap: 6px;
    }
    .right .icon:nth-child(-n + 2) {
      display: none;
    }
    .login {
      padding: 7px 12px;
      font-size: 0.8em;
    }
    .bottomnav {
      position: fixed;
      left: 0;
      right: 0;
      bottom: 0;
      z-index: 60;
      height: calc(var(--bottomnav-h) + var(--safe-bottom));
      padding: 0 calc(4px + var(--safe-left)) var(--safe-bottom) calc(4px + var(--safe-right));
      display: flex;
      align-items: stretch;
      justify-content: space-evenly;
      gap: 4px;
      background: color-mix(in srgb, var(--bg) calc(var(--glass) * 100%), transparent);
      -webkit-backdrop-filter: blur(var(--blur-px)) saturate(1.2);
      backdrop-filter: blur(var(--blur-px)) saturate(1.2);
      border-top: 1px solid var(--border);
    }
    .bottomnav a {
      flex: 1 1 0;
      min-width: 0;
      display: flex;
      flex-direction: column;
      align-items: center;
      justify-content: center;
      gap: 3px;
      color: var(--text-2);
      font-size: 0.68em;
      font-weight: 600;
      padding: 4px 2px;
    }
    .bottomnav a.active {
      color: var(--text);
    }
    .bottomnav .ic {
      display: grid;
      place-items: center;
    }
    .bottomnav .ic :global(svg) {
      width: 20px;
      height: 20px;
      display: block;
    }
  }
</style>
