<script lang="ts">
  import {
    fmtTime,
    type PlayerSettings,
    keyLabel,
  } from "$lib/player/settings.svelte";
  import type { SkipMarks } from "$lib/types";

  let {
    paused = $bindable(true),
    muted = $bindable(false),
    volume = $bindable(100),
    rate = $bindable(1),
    settings,
    currentTime = 0,
    duration = 0,
    buffered = [],
    quality = "",
    qualities = [],
    skip,
    hasNext = false,
    alwaysOnTop = $bindable(false),
    onTogglePlay,
    onSeek,
    onSeekBy,
    onRate,
    onQuality,
    onSkip,
    onNext,
    onPip,
    onFullscreen,
    onAlwaysOnTop,
    onSettings,
  }: {
    paused: boolean;
    muted: boolean;
    volume: number;
    rate: number;
    settings: PlayerSettings;
    currentTime?: number;
    duration?: number;
    buffered?: { start: number; end: number }[];
    quality?: string;
    qualities?: string[];
    skip?: SkipMarks | null;
    hasNext?: boolean;
    alwaysOnTop: boolean;
    onTogglePlay: () => void;
    onSeek: (t: number) => void;
    onSeekBy: (d: number) => void;
    onRate: (r: number) => void;
    onQuality: (q: string) => void;
    onSkip: (kind: "opening" | "ending") => void;
    onNext: () => void;
    onPip: () => void;
    onFullscreen: () => void;
    onAlwaysOnTop: () => void;
    onSettings: () => void;
  } = $props();

  let bar = $state<HTMLElement | null>(null);
  let hovering = $state(false);
  let hoverPct = $state(0);

  const progressPct = $derived(duration > 0 ? (currentTime / duration) * 100 : 0);
  const bufferedPcts = $derived(
    duration > 0
      ? buffered.map((r) => ({
          left: (r.start / duration) * 100,
          width: ((r.end - r.start) / duration) * 100,
        }))
      : []
  );

  const inOpening = $derived(
    !!skip?.opening && currentTime >= skip.opening.start - 0.4 && currentTime < skip.opening.end - 0.5
  );
  const inEnding = $derived(
    !!skip?.ending && currentTime >= skip.ending.start - 0.4 && currentTime < skip.ending.end - 0.5
  );

  function seekFromEvent(e: MouseEvent) {
    if (!bar || duration <= 0) return;
    const rect = bar.getBoundingClientRect();
    const pct = Math.min(1, Math.max(0, (e.clientX - rect.left) / rect.width));
    onSeek(pct * duration);
  }

  function fmtVol(v: number): string {
    return `${Math.round(v)}`;
  }
</script>

<div class="bar glass" onpointerdown={(e) => e.stopPropagation()}>
  <!-- seek -->
  <div
    class="seek"
    bind:this={bar}
    onpointerdown={seekFromEvent}
    onpointermove={(e) => {
      if (!bar) return;
      const rect = bar.getBoundingClientRect();
      hoverPct = Math.min(1, Math.max(0, (e.clientX - rect.left) / rect.width));
    }}
    role="slider"
    aria-label="Перемотка"
    aria-valuemin="0"
    aria-valuemax={duration}
    aria-valuenow={currentTime}
    tabindex="-1"
  >
    <div class="track">
      {#each bufferedPcts as b, i (i)}
        <span class="buf" style="left:{b.left}%; width:{b.width}%"></span>
      {/each}
      {#if duration > 0 && skip?.opening}
        <span class="op" style="left:{(skip.opening.start / duration) * 100}%; width:{((skip.opening.end - skip.opening.start) / duration) * 100}%"></span>
      {/if}
      {#if duration > 0 && skip?.ending}
        <span class="ed" style="left:{(skip.ending.start / duration) * 100}%; width:{((skip.ending.end - skip.ending.start) / duration) * 100}%"></span>
      {/if}
      <span class="fill" style="width:{progressPct}%"></span>
      <span class="head" style="left:{progressPct}%"></span>
      {#if hovering}
        <span class="tip" style="left:{hoverPct * 100}%">{fmtTime(hoverPct * duration)}</span>
      {/if}
    </div>
  </div>

  <div class="row">
    <div class="left">
      <button class="ctl" title="Пауза / воспроизведение ({keyLabel(settings.keys.playPause)})" onclick={onTogglePlay}>
        {#if paused}
          <svg width="18" height="18" viewBox="0 0 24 24" fill="currentColor"><path d="M8 5v14l11-7z" /></svg>
        {:else}
          <svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor"><rect x="5" y="4" width="5" height="16" rx="1" /><rect x="14" y="4" width="5" height="16" rx="1" /></svg>
        {/if}
      </button>

      <button class="ctl" title="Назад {settings.seekSeconds}с (←)" onclick={() => onSeekBy(-settings.seekSeconds)}>
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M3 12a9 9 0 1 0 3-6.7L3 8" /><path d="M3 3v5h5" /></svg>
      </button>
      <button class="ctl" title="Вперёд {settings.seekSeconds}с (→)" onclick={() => onSeekBy(settings.seekSeconds)}>
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M21 12a9 9 0 1 1-3-6.7L21 8" /><path d="M21 3v5h-5" /></svg>
      </button>

      <span class="time">{fmtTime(currentTime)} / {fmtTime(duration)}</span>

      {#if inOpening || inEnding}
        <button class="skipbtn" onclick={() => onSkip(inOpening ? "opening" : "ending")}>
          Пропустить {inOpening ? "опенинг" : "эндинг"} ⏭
        </button>
      {/if}
    </div>

    <div class="right">
      {#if inOpening || inEnding}
        <span class="sr"></span>
      {/if}
      {#if hasNext}
        <button class="ctl" title="Следующая серия (N)" onclick={onNext}>
          <svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor"><path d="M6 5v14l8-7z" /><rect x="16" y="5" width="3" height="14" rx="1" /></svg>
        </button>
      {/if}

      <div class="vol">
        <button class="ctl" onclick={() => (muted = !muted)} title="{muted ? 'Включить звук' : 'Без звука'} (M)">
          {#if muted || volume === 0}
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M11 5 6 9H3v6h3l5 4V5Z" /><path d="m22 9-6 6M16 9l6 6" /></svg>
          {:else}
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M11 5 6 9H3v6h3l5 4V5Z" /><path d="M15.5 8.5a5 5 0 0 1 0 7M18.5 5.5a9 9 0 0 1 0 13" /></svg>
          {/if}
        </button>
        <input
          class="volrange"
          type="range"
          min="0"
          max="100"
          step="1"
          bind:value={volume}
          title="Громкость (↑/↓)"
        />
      </div>

      <select class="mini" bind:value={rate} onchange={() => onRate(rate)} title="Скорость">
        {#each [0.5, 0.75, 1, 1.25, 1.5, 1.75, 2] as r (r)}
          <option value={r}>{r === 1 ? "1×" : `${r}×`}</option>
        {/each}
      </select>

      {#if qualities.length}
        <select class="mini" value={quality} onchange={(e) => onQuality((e.currentTarget as HTMLSelectElement).value)} title="Качество">
          <option value="auto">Авто</option>
          {#each qualities as q (q)}
            <option value={q}>{q}p</option>
          {/each}
        </select>
      {/if}

      <button class="ctl" title="Картинка в картинке" onclick={onPip}>
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><rect x="2" y="4" width="20" height="16" rx="2" /><rect x="12" y="12" width="8" height="6" rx="1" fill="currentColor" stroke="none" /></svg>
      </button>
      <button class="ctl" class:on={alwaysOnTop} title="Поверх всех окон (P)" onclick={onAlwaysOnTop}>
        <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M12 17V5M7 10l5-5 5 5" /><path d="M5 21h14" /></svg>
      </button>
      <button class="ctl" title="Полный экран (F)" onclick={onFullscreen}>
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="M8 3H5a2 2 0 0 0-2 2v3M16 3h3a2 2 0 0 1 2 2v3M8 21H5a2 2 0 0 1-2-2v-3M16 21h3a2 2 0 0 0 2-2v-3" /></svg>
      </button>
      <button class="ctl" title="Настройки" onclick={onSettings}>
        <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="12" cy="12" r="3" /><path d="M19.4 15a1.7 1.7 0 0 0 .34 1.87l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.7 1.7 0 0 0-1.87-.34 1.7 1.7 0 0 0-1 1.55V21a2 2 0 1 1-4 0v-.09a1.7 1.7 0 0 0-1-1.55 1.7 1.7 0 0 0-1.87.34l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.7 1.7 0 0 0 .34-1.87 1.7 1.7 0 0 0-1.55-1H3a2 2 0 1 1 0-4h.09a1.7 1.7 0 0 0 1.55-1 1.7 1.7 0 0 0-.34-1.87l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.7 1.7 0 0 0 1.87.34h.01a1.7 1.7 0 0 0 1-1.55V3a2 2 0 1 1 4 0v.09a1.7 1.7 0 0 0 1 1.55 1.7 1.7 0 0 0 1.87-.34l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.7 1.7 0 0 0-.34 1.87v.01a1.7 1.7 0 0 0 1.55 1H21a2 2 0 1 1 0 4h-.09a1.7 1.7 0 0 0-1.55 1Z" /></svg>
      </button>
    </div>
  </div>
</div>

<style>
  .bar {
    padding: 6px 12px 8px;
    user-select: none;
  }
  .seek {
    padding: 6px 0 4px;
    cursor: pointer;
  }
  .track {
    position: relative;
    height: 5px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--text) 14%, transparent);
    overflow: visible;
  }
  .track :global(span) {
    position: absolute;
    top: 0;
    height: 100%;
    border-radius: 999px;
  }
  .buf {
    background: color-mix(in srgb, var(--text) 22%, transparent);
  }
  .op {
    background: color-mix(in srgb, #8b5cf6 55%, transparent);
  }
  .ed {
    background: color-mix(in srgb, #ffd54a 55%, transparent);
  }
  .fill {
    left: 0;
    background: var(--accent-grad);
  }
  .head {
    top: 50%;
    width: 13px;
    height: 13px;
    transform: translate(-50%, -50%);
    background: #fff;
    border-radius: 50%;
    box-shadow: 0 1px 6px rgba(0, 0, 0, 0.6);
  }
  .tip {
    top: -26px;
    transform: translateX(-50%);
    background: rgba(0, 0, 0, 0.8);
    color: #fff;
    font-size: 0.75em;
    padding: 3px 7px;
    border-radius: 6px;
    white-space: nowrap;
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }
  .left,
  .right {
    display: flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
  }
  .ctl {
    width: 34px;
    height: 34px;
    border-radius: 9px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--text);
    transition: background 0.12s ease;
    flex: 0 0 auto;
  }
  .ctl:hover {
    background: color-mix(in srgb, var(--text) 12%, transparent);
  }
  .ctl.on {
    color: var(--accent);
    background: color-mix(in srgb, var(--accent) 14%, transparent);
  }
  .time {
    font-size: 0.82em;
    color: var(--text-2);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .skipbtn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 7px 14px;
    border-radius: 999px;
    font-size: 0.85em;
    font-weight: 700;
    color: #fff;
    background: var(--accent-grad);
    box-shadow: 0 4px 18px color-mix(in srgb, var(--accent) 40%, transparent);
    white-space: nowrap;
  }
  .sr {
    flex: 1;
  }
  .vol {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .volrange {
    width: 70px;
    accent-color: var(--accent);
  }
  .mini {
    background: color-mix(in srgb, var(--text) 8%, transparent);
    border: 0;
    border-radius: 9px;
    padding: 6px 8px;
    font-size: 0.85em;
    color: var(--text);
    max-width: 92px;
  }
  .mini option {
    background: var(--bg-2);
  }
  @media (max-width: 1100px) {
    .time {
      display: none;
    }
  }
  @media (pointer: coarse) {
    .bar {
      padding: 8px 12px calc(10px + var(--safe-bottom));
    }
    .seek {
      padding: 10px 0 8px;
    }
    .track {
      height: 7px;
    }
    .head {
      width: 17px;
      height: 17px;
    }
    .ctl {
      width: 42px;
      height: 42px;
      border-radius: 12px;
    }
    .left,
    .right {
      gap: 2px;
    }
    .mini {
      height: 40px;
      padding: 6px 9px;
      font-size: 0.9em;
    }
    .skipbtn {
      padding: 12px 16px;
      font-size: 0.9em;
    }
    .volrange {
      display: none;
    }
    .vol .ctl {
      margin-right: 2px;
    }
    .ctl[title="Картинка в картинке"],
    .ctl[title^="Поверх всех окон"] {
      display: none;
    }
  }
</style>
