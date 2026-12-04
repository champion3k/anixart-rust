<script lang="ts">
  import { apiDlCancel, apiDlList, apiDlOpen, apiDlRemove, type DownloadJob } from "$lib/api";
  import ProgressRing from "$lib/components/ProgressRing.svelte";

  let jobs = $state<DownloadJob[]>([]);
  let loading = $state(true);
  let dir = $state("");

  async function load() {
    try {
      jobs = await apiDlList();
    } catch {
      /* ignore */
    }
    loading = false;
  }

  $effect(() => {
    load();
    void dir;
  });

  // поллинг, пока есть активные задачи
  $effect(() => {
    const active = jobs.some((j) => j.status.status === "running" || j.status.status === "queued");
    if (!active) return;
    const t = setInterval(load, 1200);
    return () => clearInterval(t);
  });

  function pct(j: DownloadJob): number | null {
    if (j.status.status === "running" && j.status.total > 0) {
      return Math.round((j.status.done / j.status.total) * 100);
    }
    return null;
  }

  const stateLabel: Record<string, string> = {
    queued: "В очереди",
    running: "Скачивается",
    done: "Готово",
    failed: "Ошибка",
    canceled: "Отменено",
  };
</script>

<div class="downloads">
  <h1>Загрузки</h1>
  <div class="dir">Папка: <code>{dir || "~\\Videos\\Anix"}</code></div>

  {#if loading}
    <div class="glass block"><span class="spin"></span></div>
  {:else if jobs.length === 0}
    <p class="empty">Пока ничего не скачано. Кнопка «⬇» — в плеере рядом с серией.</p>
  {:else}
    {#each jobs as j (j.id)}
      <div class="glass job">
        <ProgressRing
          value={pct(j) ?? 0}
          state={j.status.status === "running"
            ? "running"
            : j.status.status === "queued"
              ? "queued"
              : j.status.status === "done"
                ? "done"
                : "failed"}
          size={54}
        />
        <div class="main">
          <div class="title">{j.releaseTitle} — {j.episodeName}</div>
          <div class="meta">
            {#if j.status.status === "running"}
              {stateLabel[j.status.status]} · {j.status.label}
              {#if j.quality > 0}· {j.quality}p{/if}
            {:else if j.status.status === "done"}
              {stateLabel.done} · {j.status.path.split("\\").pop()}
            {:else if j.status.status === "failed"}
              <span class="err">{j.status.message}</span>
            {:else}
              {stateLabel[j.status.status] ?? j.status.status}
            {/if}
          </div>
        </div>
        <div class="btns">
          {#if j.status.status === "done"}
            <a class="pill accent small" href="/release/{j.releaseId}/watch">Смотреть</a>
            <button class="pill ghost small" onclick={() => apiDlOpen(j.id)}>Папка</button>
            <button class="pill ghost small danger" onclick={() => { apiDlRemove(j.id, true); load(); }}>Удалить</button>
          {:else if j.status.status === "running" || j.status.status === "queued"}
            <button class="pill ghost small danger" onclick={() => { apiDlCancel(j.id); load(); }}>Отмена</button>
          {:else}
            <button class="pill ghost small danger" onclick={() => { apiDlRemove(j.id, true); load(); }}>Убрать</button>
          {/if}
        </div>
      </div>
    {/each}
  {/if}
</div>

<style>
  .downloads {
    padding: 26px 34px 60px;
    max-width: 900px;
  }
  h1 {
    font-size: 1.6em;
    font-weight: 800;
    margin-bottom: 8px;
  }
  .dir {
    color: var(--text-2);
    font-size: 0.85em;
    margin-bottom: 18px;
  }
  .dir code {
    user-select: text;
  }
  .job {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 14px 18px;
    border-radius: var(--radius);
    margin-bottom: 10px;
  }
  .main {
    min-width: 0;
    flex: 1;
  }
  .title {
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .meta {
    color: var(--text-2);
    font-size: 0.85em;
    margin-top: 2px;
  }
  .err {
    color: #ff6b81;
  }
  .bar {
    height: 6px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--text) 10%, transparent);
    margin-top: 8px;
    overflow: hidden;
  }
  .bar span {
    display: block;
    height: 100%;
    background: var(--accent-grad);
    border-radius: 999px;
    transition: width 0.3s ease;
  }
  .btns {
    display: flex;
    gap: 8px;
    flex: 0 0 auto;
  }
  .small {
    padding: 8px 14px;
    font-size: 0.85em;
  }
  .danger:hover {
    background: color-mix(in srgb, #e81123 25%, transparent);
  }
  .empty {
    color: var(--text-2);
    padding: 30px 0;
  }
  .block {
    padding: 30px;
    border-radius: var(--radius);
    display: flex;
    justify-content: center;
  }
  .spin {
    width: 22px;
    height: 22px;
    border-radius: 50%;
    border: 2px solid color-mix(in srgb, var(--text) 22%, transparent);
    border-top-color: var(--text);
    animation: rot 0.8s linear infinite;
  }
  @keyframes rot {
    to {
      transform: rotate(360deg);
    }
  }
</style>
