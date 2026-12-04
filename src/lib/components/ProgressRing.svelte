<script lang="ts">
  let {
    value = 0,
    state = "running",
    size = 48,
    stroke = 4,
  }: {
    value?: number;
    state?: "queued" | "running" | "done" | "failed" | "canceled";
    size?: number;
    stroke?: number;
  } = $props();

  const pct = $derived(Math.max(0, Math.min(100, Math.round(value))));
</script>

<div
  class="ring"
  class:queued={state === "queued"}
  class:done={state === "done"}
  class:failed={state === "failed" || state === "canceled"}
  style="--size:{size}px; --stroke:{stroke}px; --p:{pct}"
  role="progressbar"
  aria-valuemin="0"
  aria-valuemax="100"
  aria-valuenow={state === "running" ? pct : undefined}
>
  <div class="inner">
    {#if state === "done"}
      <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"><path d="m5 12 4 4L19 6" /></svg>
    {:else if state === "failed" || state === "canceled"}
      <span class="bang">!</span>
    {:else if state === "queued"}
      <span class="dots">···</span>
    {:else}
      <span class="num">{pct}<small>%</small></span>
    {/if}
  </div>
</div>

<style>
  .ring {
    width: var(--size);
    height: var(--size);
    flex: 0 0 auto;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: conic-gradient(
      from -90deg,
      var(--accent) 0%,
      color-mix(in srgb, var(--accent) 60%, var(--accent-2, var(--accent))) calc(var(--p) * 1%),
      color-mix(in srgb, var(--text) 12%, transparent) calc(var(--p) * 1%)
    );
    position: relative;
  }
  .ring::before {
    content: "";
    position: absolute;
    inset: var(--stroke);
    border-radius: 50%;
    background: color-mix(in srgb, var(--bg-2) 92%, transparent);
  }
  .inner {
    position: relative;
    z-index: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--text);
    line-height: 1;
  }
  .num {
    font-size: calc(var(--size) * 0.25);
    font-weight: 800;
    font-variant-numeric: tabular-nums;
  }
  .num small {
    font-size: 0.6em;
    font-weight: 600;
    color: var(--text-2);
  }
  .done {
    background: conic-gradient(#2ecc71 0 100%);
    color: #fff;
  }
  .done .inner {
    color: #2ecc71;
  }
  .failed {
    background: conic-gradient(#ff5c6c 0 100%);
  }
  .failed .inner {
    color: #ff5c6c;
  }
  .queued {
    background: conic-gradient(from 0deg, transparent 0 35%, var(--accent) 70%, transparent 100%);
    animation: spin 1s linear infinite;
  }
  .queued .inner {
    color: var(--text-2);
  }
  .bang {
    font-size: calc(var(--size) * 0.32);
    font-weight: 900;
  }
  .dots {
    font-size: calc(var(--size) * 0.26);
    letter-spacing: 1px;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
