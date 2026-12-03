<script lang="ts">
  import { apiSchedule } from "$lib/api";
  import type { DayRail } from "$lib/types";
  import Card from "$lib/components/Card.svelte";

  let days = $state<DayRail[]>([]);
  let selected = $state(0);
  let loading = $state(true);
  let error = $state<string | null>(null);

  async function load() {
    loading = true;
    error = null;
    try {
      days = await apiSchedule();
      // выбрать ближайший непустой день
      const idx = days.findIndex((d) => d.items.length > 0);
      selected = idx === -1 ? 0 : idx;
    } catch (e) {
      error = String(e);
    }
    loading = false;
  }

  $effect(() => {
    load();
  });

  const current = $derived(days[selected]);
</script>

<div class="schedule">
  <h1>Расписание</h1>

  {#if loading}
    <div class="grid">
      {#each Array(12) as _, i (i)}
        <div class="skeleton sk"></div>
      {/each}
    </div>
  {:else if error}
    <div class="error glass"><p>Ошибка загрузки</p><code>{error}</code></div>
  {:else}
    <div class="chips">
      {#each days as d, i (d.day)}
        <button class="chip" class:active={i === selected} onclick={() => (selected = i)}>
          {d.day}
        </button>
      {/each}
    </div>
    {#if current}
      <div class="grid">
        {#each current.items as r (r.id)}
          <Card {r} />
        {/each}
      </div>
      {#if current.items.length === 0}
        <p class="empty">В этот день пусто</p>
      {/if}
    {/if}
  {/if}
</div>

<style>
  .schedule {
    padding: 26px 34px 60px;
  }
  h1 {
    font-size: 1.6em;
    font-weight: 800;
    margin-bottom: 18px;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-bottom: 24px;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(var(--card-w), 1fr));
    gap: var(--gap);
  }
  .sk {
    width: 100%;
    aspect-ratio: 16 / 9;
  }
  .error {
    padding: 22px;
    border-radius: var(--radius);
    max-width: 520px;
  }
  .error code {
    color: var(--text-2);
    font-size: 0.8em;
    user-select: text;
    word-break: break-all;
  }
  .empty {
    color: var(--text-2);
    padding: 40px 0;
  }
</style>
