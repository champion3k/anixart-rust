<script lang="ts">
  import { goto } from "$app/navigation";
  import { net } from "$lib/stores/net.svelte";
  import { vpn } from "$lib/stores/vpn.svelte";
  import { apiRawGet } from "$lib/api";

  let busy = $state<"retry" | null>(null);
  let note = $state("");

  async function retry() {
    busy = "retry";
    note = "";
    try {
      await apiRawGet("release/random");
      note = "API снова доступен.";
    } catch (e) {
      note = String((e as Error)?.message ?? e);
    }
    busy = null;
  }
</script>

{#if net.blocked && !net.dismissed}
  <div class="vpn" role="alert">
    <div class="head">
      <span class="dot"></span>
      <b>Anixart API вернул 403</b>
    </div>
    <p>
      IP заблокирован сервисом. Подключи свой сервер или VLESS-подписку в Anix — прокси пойдёт только на API.
    </p>
    {#if note}<div class="note">{note}</div>{/if}
    <div class="actions">
      <button class="primary" onclick={() => goto("/network")}>
        {vpn.active ? "Открыть серверы" : "Добавить сервер"}
      </button>
      <button onclick={retry} disabled={busy !== null}>
        {busy === "retry" ? "Проверяю…" : "Проверить"}
      </button>
      <button class="ghost" onclick={() => net.dismiss()}>Скрыть</button>
    </div>
  </div>
{/if}

<style>
  .vpn {
    position: fixed;
    right: 16px;
    bottom: calc(16px + var(--safe-bottom));
    left: auto;
    z-index: 300;
    width: min(400px, calc(100vw - 32px));
    padding: 16px 18px;
    border-radius: 16px;
    background: color-mix(in srgb, var(--bg) 88%, transparent);
    border: 1px solid color-mix(in srgb, var(--accent) 45%, transparent);
    box-shadow: 0 18px 50px rgba(0, 0, 0, 0.5);
    -webkit-backdrop-filter: blur(18px) saturate(1.2);
    backdrop-filter: blur(18px) saturate(1.2);
    font-size: 0.92em;
  }
  @media (pointer: coarse) {
    .vpn {
      right: 12px;
      left: 12px;
      bottom: calc(12px + var(--safe-bottom));
      width: auto;
      padding: 16px;
      border-radius: 18px;
    }
    .actions button {
      flex: 1 1 auto;
      padding: 12px 14px;
      font-size: 0.9em;
    }
  }
  .head {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 6px;
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: #ff4d5e;
    box-shadow: 0 0 0 4px color-mix(in srgb, #ff4d5e 22%, transparent);
  }
  p {
    margin: 0 0 10px;
    color: var(--text-2);
    line-height: 1.45;
  }
  .note {
    margin: 0 0 10px;
    color: var(--text);
    font-size: 0.9em;
    line-height: 1.4;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .actions button {
    padding: 8px 14px;
    border-radius: 9px;
    background: color-mix(in srgb, var(--text) 9%, transparent);
    color: var(--text);
    font-weight: 600;
    font-size: 0.92em;
  }
  .actions button:hover {
    background: color-mix(in srgb, var(--text) 15%, transparent);
  }
  .actions button:disabled {
    opacity: 0.55;
    cursor: default;
  }
  .actions .primary {
    background: var(--accent-grad);
    color: #fff;
  }
  .actions .ghost {
    background: none;
    color: var(--text-2);
  }
</style>
