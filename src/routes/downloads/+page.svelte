<script lang="ts">
  import { onMount } from "svelte";
  import { apiDlCancel, apiDlDir, apiDlList, apiDlOpen, apiDlRemove, type DownloadJob } from "$lib/api";
  import ProgressRing from "$lib/components/ProgressRing.svelte";

  let jobs = $state<DownloadJob[]>([]);
  let loading = $state(true);
  let dir = $state("");
  let listError = $state<string | null>(null);
  let actionError = $state<string | null>(null);
  let pending = $state<number | null>(null);
  let refreshing = false;
  let listRequest = 0;

  async function load(force = false) {
    if (refreshing && !force) return;
    const request = ++listRequest;
    refreshing = true;
    try {
      const currentJobs = await apiDlList();
      if (request !== listRequest) return;
      jobs = currentJobs;
      listError = null;
    } catch (e) {
      if (request === listRequest) listError = String(e);
    } finally {
      if (request === listRequest) {
        refreshing = false;
        loading = false;
      }
    }
  }

  onMount(() => {
    void load();
    void apiDlDir().then((path) => { dir = path; }).catch(() => {});
  });

  $effect(() => {
    const active = jobs.some((j) => j.status.status === "running" || j.status.status === "queued");
    if (!active) return;
    const t = setInterval(() => {
      if (pending === null) void load();
    }, 1200);
    return () => clearInterval(t);
  });

  async function run(id: number, action: () => Promise<void>, refresh = false) {
    pending = id;
    actionError = null;
    try {
      await action();
      if (refresh) await load(true);
    } catch (e) {
      actionError = String(e);
    } finally {
      pending = null;
    }
  }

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
  {#if dir}<div class="dir">Папка: <code>{dir}</code></div>{/if}

  {#if listError}
    <div class="notice" role="alert">
      <span>Не удалось обновить загрузки. {listError}</span>
      <button class="pill ghost small" onclick={() => load()}>Повторить</button>
    </div>
  {/if}
  {#if actionError}<p class="notice" role="alert">{actionError}</p>{/if}

  {#if loading}
    <div class="glass block"><span class="spin"></span></div>
  {:else if jobs.length === 0}
    {#if !listError}<p class="empty">Пока ничего не скачано. Кнопка «⬇» — в плеере рядом с серией.</p>{/if}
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
              {stateLabel.done} · {j.status.path.split(/[\\/]/).pop()}
            {:else if j.status.status === "failed"}
              <span class="err">{j.status.message}</span>
            {:else}
              {stateLabel[j.status.status] ?? j.status.status}
            {/if}
          </div>
        </div>
        <div class="btns">
          {#if j.status.status === "done"}
            <a class="pill accent small" href="/release/{j.releaseId}/watch?download={j.id}">Смотреть</a>
            <button class="pill ghost small" disabled={pending !== null} onclick={() => run(j.id, () => apiDlOpen(j.id))}>Папка</button>
            <button class="pill ghost small danger" disabled={pending !== null} onclick={() => run(j.id, () => apiDlRemove(j.id, true), true)}>Удалить</button>
          {:else if j.status.status === "running" || j.status.status === "queued"}
            <button class="pill ghost small danger" disabled={pending !== null} onclick={() => run(j.id, () => apiDlCancel(j.id), true)}>Отмена</button>
          {:else}
            <button class="pill ghost small danger" disabled={pending !== null} onclick={() => run(j.id, () => apiDlRemove(j.id, true), true)}>Убрать</button>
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
  .notice {
    color: #ff6b81;
    margin-bottom: 12px;
    overflow-wrap: anywhere;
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
