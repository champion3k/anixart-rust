<script lang="ts">
  import { onMount } from "svelte";
  import { apiHome, apiSignIn, inTauri } from "$lib/api";
  import { auth } from "$lib/stores/auth.svelte";
  import { img } from "$lib/images";

  let { onGuest }: { onGuest?: () => void } = $props();

  const POSTER_CACHE = "anix.auth.posters";

  function cachedPosters(): string[] {
    try {
      const raw = localStorage.getItem(POSTER_CACHE);
      const list = raw ? (JSON.parse(raw) as unknown) : [];
      return Array.isArray(list)
        ? list.filter(
            (x): x is string =>
              typeof x === "string" && x.length > 0 && !x.includes("127.0.0.1:38471"),
          )
        : [];
    } catch {
      return [];
    }
  }

  let posters = $state<string[]>(cachedPosters());
  let login = $state("");
  let password = $state("");
  let showPass = $state(false);
  let busy = $state(false);
  let error = $state("");

  onMount(() => {
    if (!inTauri) return;
    apiHome()
      .then((h) => {
        const seen = new Set<string>();
        const list: string[] = [];
        for (const r of h.rails ?? []) {
          for (const x of r.items ?? []) {
            const u = x.image;
            if (u && !seen.has(u)) {
              seen.add(u);
              list.push(u);
            }
            if (list.length >= 56) break;
          }
          if (list.length >= 56) break;
        }
        if (list.length) {
          posters = list;
          try {
            localStorage.setItem(POSTER_CACHE, JSON.stringify(list));
          } catch {
            /* ignore */
          }
        }
      })
      .catch(() => {});
  });

  async function submit(e: Event) {
    e.preventDefault();
    if (busy) return;
    error = "";
    busy = true;
    try {
      const res = await apiSignIn(login.trim(), password);
      if (res.code !== 0 || !res.profile) {
        error = "Неверный логин или пароль";
      } else {
        auth.setProfile(res.profile.login ?? login, res.profile.id ?? null, res.profile.avatar);
        localStorage.removeItem("anix.guest");
      }
    } catch (err) {
      error = String((err as Error)?.message ?? err);
    }
    busy = false;
  }

  function guest() {
    if (onGuest) {
      onGuest();
      return;
    }
    localStorage.setItem("anix.guest", "1");
    auth.clear();
    location.reload();
  }
</script>

<div class="gate">
  <div class="collage" aria-hidden="true">
    {#each posters as p, i (p)}
      <div class="tile" style="--i:{i}"><div class="im" style="background-image:url('{img(p)}')"></div></div>
    {/each}
  </div>
  <div class="veil"></div>

  <form class="card" onsubmit={submit}>
    <h1>Anix</h1>
    <p class="hint">Нужно войти по почте или никнейму Anixart.</p>

    <input bind:value={login} placeholder="Почта или никнейм" autocomplete="username" />
    <div class="pass">
      <input
        bind:value={password}
        type={showPass ? "text" : "password"}
        placeholder="Пароль"
        autocomplete="current-password"
      />
      <button type="button" class="eye" onclick={() => (showPass = !showPass)} aria-label="Показать пароль">
        {#if showPass}
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M3 3l18 18M10.6 10.6a2 2 0 0 0 2.8 2.8" /><path d="M9.9 4.2A10.8 10.8 0 0 1 12 4c7 0 10 8 10 8a17 17 0 0 1-3 4.3M6.1 6.1A17 17 0 0 0 2 12s3 8 10 8c1.2 0 2.3-.2 3.3-.6" /></svg>
        {:else}
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M2 12s3-8 10-8 10 8 10 8-3 8-10 8S2 12 2 12Z" /><circle cx="12" cy="12" r="3" /></svg>
        {/if}
      </button>
    </div>
    <div class="forgot"><a href="https://anixart.tv/recovery" target="_blank">Забыли пароль?</a></div>

    {#if error}<div class="err">{error}</div>{/if}

    <button class="submit" type="submit" disabled={busy || !login.trim() || !password}>
      {busy ? "Вхожу…" : "Войти"}
    </button>

    <div class="reg">
      Нет аккаунта? <a href="https://anixart.tv/registration" target="_blank">Регистрация</a>
    </div>
    <button class="guest" type="button" onclick={guest}>Продолжить без входа</button>

    <p class="legal">
      Регистрируясь или продолжая пользоваться приложением, вы принимаете условия
      <a href="https://anixart.tv/terms" target="_blank">Пользовательского соглашения</a> и
      <a href="https://anixart.tv/privacy" target="_blank">Политики конфиденциальности</a> Anixart.
    </p>
  </form>
</div>

<style>
  .gate {
    position: fixed;
    inset: 0;
    z-index: 2000;
    display: grid;
    place-items: center;
    overflow: hidden;
    background: #09090d;
    padding: var(--safe-top) 12px calc(var(--safe-bottom) + 12px);
  }
  .collage {
    position: absolute;
    inset: -8%;
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    grid-auto-rows: 170px;
    gap: 10px;
    transform: rotate(-6deg) scale(1.06);
    opacity: 0.9;
    filter: saturate(0.9) brightness(0.7);
  }
  .tile {
    border-radius: 10px;
    overflow: hidden;
    background: linear-gradient(135deg, hsl(calc(var(--i, 0) * 37deg) 22% 20%), #15151c 65%);
  }
  .tile:nth-child(3n) {
    grid-row: span 2;
  }
  .tile:nth-child(5n) {
    grid-column: span 2;
  }
  .im {
    width: 100%;
    height: 100%;
    background: center / cover no-repeat;
  }
  .veil {
    position: absolute;
    inset: 0;
    background: radial-gradient(circle at 50% 45%, rgba(0, 0, 0, 0.55), rgba(0, 0, 0, 0.86) 70%);
  }
  .card {
    position: relative;
    z-index: 2;
    width: min(420px, 100%);
    max-height: 100%;
    overflow-y: auto;
    -webkit-overflow-scrolling: touch;
    padding: 24px 22px 18px;
    border-radius: 18px;
    background: color-mix(in srgb, #141419 92%, transparent);
    border: 1px solid rgba(255, 255, 255, 0.08);
    box-shadow: 0 30px 90px rgba(0, 0, 0, 0.7);
    -webkit-backdrop-filter: blur(14px);
    backdrop-filter: blur(14px);
    display: flex;
    flex-direction: column;
    gap: 10px;
    text-align: center;
  }
  @media (pointer: coarse) {
    .card {
      padding: 20px 18px 16px;
      border-radius: 22px;
    }
    input {
      font-size: 16px;
      padding: 14px 14px;
      border-radius: 14px;
    }
    .submit {
      padding: 15px 18px;
      font-size: 1em;
      border-radius: 14px;
    }
    .guest {
      padding: 15px 18px;
      font-size: 0.95em;
      border-radius: 14px;
    }
  }
  h1 {
    font-size: 1.6em;
    font-weight: 800;
    margin: 0;
  }
  .hint {
    margin: 0 0 6px;
    color: #a2a2ad;
    font-size: 0.88em;
  }
  input {
    width: 100%;
    padding: 12px 14px;
    border-radius: 10px;
    border: 1px solid rgba(255, 255, 255, 0.1);
    background: #1a1a21;
    color: #fff;
    outline: none;
  }
  input:focus {
    border-color: color-mix(in srgb, var(--accent) 60%, transparent);
  }
  .pass {
    position: relative;
  }
  .pass input {
    padding-right: 44px;
  }
  .eye {
    position: absolute;
    right: 8px;
    top: 50%;
    transform: translateY(-50%);
    width: 30px;
    height: 30px;
    display: grid;
    place-items: center;
    color: #8b8b96;
    background: none;
  }
  .forgot {
    text-align: right;
    font-size: 0.8em;
  }
  .forgot a,
  .reg a,
  .legal a {
    color: #ff5c6c;
  }
  .err {
    color: #ff8a94;
    font-size: 0.82em;
    text-align: left;
  }
  .submit {
    width: 100%;
    padding: 12px;
    border-radius: 10px;
    background: #ff4d5e;
    color: #fff;
    font-weight: 700;
    font-size: 0.95em;
  }
  .submit:disabled {
    opacity: 0.6;
  }
  .reg {
    color: #a2a2ad;
    font-size: 0.85em;
    margin-top: 4px;
  }
  .guest {
    width: 100%;
    padding: 11px;
    border-radius: 10px;
    background: #23232b;
    color: #e8e8ee;
    font-weight: 600;
  }
  .legal {
    margin: 8px 0 0;
    color: #6d6d78;
    font-size: 0.68em;
    line-height: 1.45;
  }
</style>
