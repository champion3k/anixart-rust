<script lang="ts">
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { onMount } from "svelte";
  import {
    apiAniboomFind,
    apiAniboomByRelease,
    apiAniboomStream,
    apiAniboomVoices,
    apiDlList,
    apiDlOffline,
    apiDlStart,
    apiDiscordClear,
    apiDiscordSet,
    apiEpisodeTypes,
    apiEpisodes,
    apiExternalOpen,
    apiExternalPlayers,
    apiKodikResolve,
    apiMarkWatched,
    apiPlayerMap,
    apiRelease,
    inTauri,
    type DownloadJob,
    type ExternalPlayer,
  } from "$lib/api";
  import {
    title,
    type AniboomStream,
    type AniboomVoice,
    type Episode,
    type KodikResolved,
    type PlayerEntry,
    type Release,
    type SkipMarks,
  } from "$lib/types";
  import {
    clampRate,
    fmtTime,
    HOTKEY_DEFAULTS,
    HOTKEY_ITEMS,
    keyLabel,
    load as loadPSettings,
    save as savePSettings,
    tcClear,
    tcGet,
    tcSave,
    type PlayerHotkey,
    type PlayerSettings,
  } from "$lib/player/settings.svelte";
  import Controls from "$lib/components/player/Controls.svelte";
  import ProgressRing from "$lib/components/ProgressRing.svelte";
  import { platform as tauriPlatform } from "@tauri-apps/plugin-os";
  import { A4K_INTENSITY, startA4k, targetHeight as a4kHeight, type A4kSession } from "$lib/player/anime4k";
  import { probeWebGpuAvailable } from "$lib/player/webgpu";
  import { Surround, SURROUND_LABELS, EQ_BANDS, type SurroundMode } from "$lib/player/surround";

  let { params }: { params: { id: string } } = $props();

  const releaseId = Number(params.id);
  const mobilePlatform = (() => {
    try {
      const p = tauriPlatform();
      return p === "android" || p === "ios";
    } catch {
      const ua = navigator.userAgent;
      return /Android|iPhone|iPad|iPod/i.test(ua);
    }
  })();
  const PROGRESS_KEY = "anix.progress.v1";

  let release = $state<Release | null>(null);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let fullscreen = $state(false);

  /* ── источник ── */
  let mode = $state<"api" | "aniboom" | "local">("api");
  let players = $state<PlayerEntry[]>([]);
  let playerIdx = $state(0);
  let player = $derived(players[playerIdx] ?? null);
  let episodes = $state<Episode[]>([]);
  let epIndex = $state(0);

  /* ── воспроизведение ── */
  let ps = $state<PlayerSettings>(loadPSettings());
  let paused = $state(true);
  let currentTime = $state(0);
  let duration = $state(0);
  let buffered = $state<{ start: number; end: number }[]>([]);
  let qualities = $state<string[]>([]);
  let quality = $state("auto");
  let sourceKind = $state<"video" | "iframe">("video");
  let iframeUrl = $state("");
  let videoUrl = $state("");
  let skipMarks = $state<SkipMarks | null>(null);
  let alwaysOnTop = $state(false);
  let settingsOpen = $state(false);
  let menu = $state<"main" | "quality" | "a4k" | "aspect" | "sound" | "eq" | "speed" | "playback">("main");
  const A4K_LABELS: Record<string, string> = {
    off: "Выкл", sharp: "Чёткость", balance: "Баланс", clean: "Очистка",
    sharpPlus: "Чёткость+", balancePlus: "Баланс+", cleanPlus: "Очистка+",
  };
  const A4K_RES_OPTS: [string, string][] = [["auto", "Авто"], ["1080", "1080p"], ["1440", "2K"], ["2160", "4K"]];
  const qualityLabel = $derived(quality === "auto" || !quality ? "Авто" : `${quality}p`);
  let resolving = $state(false);
  let resumePrompt = $state<{ sec: number } | null>(null);
  let nextCountdown = $state<number | null>(null);
  let canvasEl = $state<HTMLCanvasElement | null>(null);
  let a4kSession: A4kSession | null = null;
  let a4kBusy = $state(false);
  let a4kActive = $state(false);
  let a4kTick = $state(0);
  let extPlayers = $state<ExternalPlayer[]>([]);
  let capturing = $state<PlayerHotkey | null>(null);
  let stats = $state({
    res: "—",
    codec: "—",
    quality: "—",
    bitrate: "—",
    buf: "0.0 с",
    dropped: 0,
    frames: 0,
    mode: "—",
    speed: "1.00×",
  });
  const surround = new Surround();

  /* ── aniboom ── */
  let aniboomId = $state<string | null>(null);
  let abVoices = $state<AniboomVoice[]>([]);
  let abVoiceIdx = $state(0);
  let abEpisodesCount = $state(0);
  let abEpisode = $state(1);
  let abStream = $state<AniboomStream | null>(null);
  let modeSwitching = false;

  /* ── загрузки ── */
  let dlJobs = $state<DownloadJob[]>([]);
  let localId = $state<number | null>(null);
  const localDone = $derived(
    dlJobs.filter((j) => j.releaseId === releaseId && j.status.status === "done")
      .sort((a, b) => a.position - b.position || a.id - b.id)
  );
  const localForCurrent = $derived(localDone.find((j) => j.id === localId));

  const entry = $derived(player);
  const current = $derived(mode === "api" ? episodes[epIndex] ?? null : null);
  const curPosition = $derived(mode === "api" ? current?.position : abEpisode);

  function readProgress(rid: number): { mode?: string; typeId: number; sourceId: number; position: number; name: string } | null {
    try {
      const raw = JSON.parse(localStorage.getItem(PROGRESS_KEY) ?? "{}");
      const e = raw[rid];
      return e && typeof e.position === "number" ? e : null;
    } catch {
      return null;
    }
  }
  const saved = $derived(readProgress(releaseId));

  function writeProgress() {
    try {
      const raw = JSON.parse(localStorage.getItem(PROGRESS_KEY) ?? "{}");
      if (mode === "api" && entry && current) {
        raw[releaseId] = { mode, typeId: entry.typeId, sourceId: entry.sourceId, position: current.position, name: current.name };
      } else if (mode === "aniboom") {
        raw[releaseId] = { mode, typeId: -1, sourceId: -1, position: abEpisode, name: `${abEpisode} серия` };
      }
      localStorage.setItem(PROGRESS_KEY, JSON.stringify(raw));
    } catch {
      /* ignore */
    }
  }

  function tcKey(): string {
    if (mode === "api" && entry && current) return `api:${entry.typeId}:${entry.sourceId}:${current.position}`;
    if (mode === "aniboom") return `ab:${abVoices[abVoiceIdx]?.translation ?? 0}:${abEpisode}`;
    return `local:${releaseId}:${localId}`;
  }

  /* ── hls ── */
  let hlsInstance: any = null;
  let videoEl = $state<HTMLVideoElement | null>(null);
  let hlsGen = 0;
  let resolveGen = 0;

  function detachHls() {
    hlsGen++;
    if (hlsInstance) {
      try { hlsInstance.destroy(); } catch { /* ignore */ }
      hlsInstance = null;
    }
  }

  async function attachVideo(url: string, isHls: boolean, resumeSec?: number | null) {
    const el = videoEl;
    if (!el) return;
    detachHls();
    el.crossOrigin = "anonymous";
    qualities = [];
    quality = "auto";
    const myGen = hlsGen;
    if (isHls) {
      try {
        const HlsMod = (await import("hls.js")).default;
        if (myGen !== hlsGen) return;
        if (HlsMod.isSupported()) {
          const startPos = resumeSec && resumeSec > 0 ? resumeSec : 0;
          const hls = new HlsMod({ enableWorker: true, startPosition: startPos });
          const applyStart = () => {
            if (myGen !== hlsGen) return;
            const d = el.duration;
            if (!Number.isFinite(d) || d <= 0) return;
            if (resumeSec && resumeSec < d * 0.9) {
              el.currentTime = Math.min(resumeSec, Math.max(0, d - 5));
            } else {
              el.currentTime = 0;
            }
          };
          hls.on(HlsMod.Events.MANIFEST_PARSED, () => {
            if (myGen !== hlsGen) return;
            const byH = new Map<string, number>();
            hls.levels.forEach((lv: any, i: number) => {
              if (lv.height > 0) {
                const k = String(lv.height);
                const prev = byH.get(k);
                if (prev == null || hls.levels[prev].bitrate < lv.bitrate) byH.set(k, i);
              }
            });
            qualities = [...byH.keys()];
            applyStart();
            el.addEventListener("loadedmetadata", applyStart, { once: true });
            el.play().catch(() => {});
          });
          hls.on(HlsMod.Events.ERROR, (_: any, data: any) => {
            if (data?.fatal) {
              // мягкий перезапуск загрузки с текущего места
              try {
                const t = el.currentTime;
                hls.startLoad(t > 0.25 ? t : -1);
              } catch { /* ignore */ }
            }
          });
          hls.loadSource(url);
          hls.attachMedia(el);
          hlsInstance = hls;
          return;
        }
      } catch {
        /* fallback к src */
      }
    }
    el.src = url;
    if (resumeSec) {
      el.addEventListener("loadedmetadata", () => {
        if (myGen !== hlsGen) return;
        if (Number.isFinite(el.duration) && el.duration > 0)
          el.currentTime = resumeSec > el.duration * 0.9 ? 0 : Math.min(resumeSec, Math.max(0, el.duration - 5));
      }, { once: true });
    }
    el.play().catch(() => {});
  }

  async function playNative(url: string, kind: "hls" | "mp4", skip?: SkipMarks | null, resumeSec?: number | null) {
    sourceKind = "video";
    videoUrl = url;
    skipMarks = skip ?? null;
    await attachVideo(url, kind === "hls", resumeSec);
  }

  function playIframe(url: string) {
    resolveGen++;
    resolving = false;
    videoEl?.pause();
    sourceKind = "iframe";
    iframeUrl = url;
    detachHls();
  }

  /* ── Kodik через наш плеер ── */
  async function playEpisodeNative() {
    const url = current?.url;
    if (!url) return;
    const request = ++resolveGen;
    const isCurrent = () => request === resolveGen && mode === "api" && current?.url === url;
    const tc = tcGet(tcKey());
    const resumeSec = resumePrompt === null && tc && tc.sec > 30 ? tc.sec : null;
    resolving = true;
    videoEl?.pause();
    error = null;
    try {
      const r = await apiKodikResolve(url);
      if (!isCurrent()) return;
      if (r.hlsUrl) {
        await playNative(r.hlsUrl, "hls", r.skip ?? null, resumeSec);
      } else if (r.mp4Url) {
        await playNative(r.mp4Url, "mp4", r.skip ?? null, resumeSec);
      } else {
        throw new Error("поток не найден");
      }
    } catch (e) {
      if (!isCurrent()) return;
      // фолбэк: их iframe — попытка повторного резолва (WAF/сеть нестабильны)
      console.warn("[watch] native resolve failed → retry once", e);
      try {
        await new Promise((r) => setTimeout(r, 1500));
        if (!isCurrent()) return;
        const r2 = await apiKodikResolve(url);
        if (!isCurrent()) return;
        if (r2.hlsUrl) {
          await playNative(r2.hlsUrl, "hls", r2.skip ?? null, resumeSec);
          resolving = false;
          return;
        }
        if (r2.mp4Url) {
          await playNative(r2.mp4Url, "mp4", r2.skip ?? null, resumeSec);
          resolving = false;
          return;
        }
      } catch { /* не спасло */ }
      if (!isCurrent()) return;
      playIframe(url);
      error = "Наш плеер не смог открыть поток — включился веб-плеер Kodik. Попробуй сменить серию/озвучку или повтори позже.";
    } finally {
      if (request === resolveGen) resolving = false;
    }
  }

  /* ── api ── */
  async function load() {
    loading = true;
    error = null;
    try {
      if (!release) release = await apiRelease(releaseId);
      players = await apiPlayerMap(releaseId);
      apiExternalPlayers()
        .then((list) => {
          extPlayers = list;
          if (!ps.externalPlayer && list[0]) setPs({ externalPlayer: list[0].id });
        })
        .catch(() => {});
      if (!players.length) throw new Error("У этого тайтла нет эпизодов");

      let idx = 0;
      if (saved && saved.mode !== "aniboom") {
        const i = players.findIndex((p) => p.typeId === saved.typeId && p.sourceId === saved.sourceId);
        if (i >= 0) idx = i;
      }
      playerIdx = idx;
      await loadApiEpisodes();
      void pollDl();
      if (release) {
        apiAniboomFind(release.title_original ?? "", release.title_ru ?? "")
          .then((f) => {
            aniboomId = f.animego_id;
            abEpisodesCount = Number(release!.episodes_total ?? 0) || 0;
          })
          .catch(async () => {
            abEpisodesCount = Number(release!.episodes_total ?? 0) || 0;
            aniboomId = await apiAniboomByRelease(releaseId).catch(() => null);
          });
      }
    } catch (e) {
      error = String(e);
    }
    loading = false;
  }

  async function loadApiEpisodes() {
    if (!entry) return;
    episodes = await apiEpisodes(releaseId, entry.typeId, entry.sourceId);
    if (!episodes.length) throw new Error("Серии не найдены");
    const pos = saved && saved.mode !== "aniboom" && saved.typeId === entry.typeId && saved.sourceId === entry.sourceId
      ? saved.position
      : null;
    const i = pos ? episodes.findIndex((e) => e.position === pos) : -1;
    epIndex = i >= 0 ? i : 0;
    // старт воспроизведения выбранной серии
    if (ps.preferNative) {
      void playEpisodeNative();
    } else if (current?.url) {
      playIframe(current.url);
    }
  }

  async function pickPlayer(i: number) {
    playerIdx = i;
    error = null;
    resolving = true;
    // сменить озвучку/источник: episodes перезагружаются под новый typeId/sourceId,
    // затем поток пересобирается в нашем плеере без полного экрана загрузки
    try {
      const curPos = current?.position;
      const e = entry;
      if (!e) throw new Error("Источник не найден");
      const fresh = await apiEpisodes(releaseId, e.typeId, e.sourceId);
      if (!fresh.length) throw new Error("Серии не найдены");
      // сохранить серию/позицию: ищем ту же позицию в новой озвучке
      episodes = fresh;
      const j = curPos ? fresh.findIndex((x) => x.position === curPos) : -1;
      epIndex = j >= 0 ? j : 0;
      if (ps.preferNative) {
        await playEpisodeNative();
      } else if (current?.url) {
        playIframe(current.url);
      }
    } catch (e) {
      error = String(e);
    } finally {
      resolving = false;
    }
  }

  function pickEpisode(i: number) {
    epIndex = i;
    writeProgress();
    tcResetPrompt();
    if (ps.preferNative) void playEpisodeNative();
    else if (current?.url) playIframe(current.url);
  }

  /* ── aniboom ── */
  async function enableAniboom() {
    if (!aniboomId) return;
    modeSwitching = true;
    try {
      mode = "aniboom";
      abVoiceIdx = 0;
      abEpisode = 1;
      abStream = null;
      await loadAniboomVoices();
    } finally {
      modeSwitching = false;
    }
  }

  async function loadAniboomVoices() {
    if (!aniboomId) return;
    error = null;
    try {
      if (!abEpisodesCount) abEpisodesCount = Number(release?.episodes_total ?? 0) || 12;
      abVoices = await apiAniboomVoices(aniboomId, abEpisode);
      if (!abVoices.length) throw new Error("У AniBoom нет озвучек для этой серии");
      abVoiceIdx = 0;
      await loadAniboomStream();
    } catch (e) {
      error = String(e);
    }
  }

  async function loadAniboomStream() {
    const v = abVoices[abVoiceIdx];
    if (!v) return;
    try {
      abStream = await apiAniboomStream(v.embed_url);
      const tc = tcGet(tcKey());
      await playNative(abStream.hls_url, "hls", null, tc && tc.sec > 30 ? tc.sec : null);
    } catch (e) {
      error = String(e);
    }
  }

  function abGo(delta: number) {
    const next = abEpisode + delta;
    if (next < 1 || next > abEpisodesCount) return;
    abEpisode = next;
    writeProgress();
    loadAniboomVoices();
  }

  /* ── загрузки ── */
  async function pollDl() {
    try {
      dlJobs = await apiDlList();
    } catch {
      /* ignore */
    }
  }

  $effect(() => {
    const active = dlJobs.some((j) => j.status.status === "running" || j.status.status === "queued");
    if (!active) return;
    const t = setInterval(pollDl, 1500);
    return () => clearInterval(t);
  });

  async function startDownload() {
    if (!release) return;
    const name = mode === "api" ? current?.name : `${abEpisode} серия`;
    const url = mode === "api" ? current?.url : abVoices[abVoiceIdx]?.embed_url;
    const iframe = mode === "api" ? !!current?.iframe : true;
    if (!url) return;
    try {
      let dlUrl = url;
      let dlIframe = iframe;
      let provider: "kodik" | "aniboom" | "direct" = iframe ? "kodik" : "direct";
      if (mode === "aniboom") {
        const stream = await apiAniboomStream(url);
        dlUrl = stream.hls_url;
        dlIframe = false;
        provider = "aniboom";
      }
      await apiDlStart({
        releaseId,
        releaseTitle: title(release),
        episodeName: name ?? "серия",
        position: mode === "api" ? (current?.position ?? 0) : abEpisode,
        url: dlUrl,
        iframe: dlIframe,
        provider,
      });
      await pollDl();
    } catch (e) {
      error = String(e);
    }
  }

  /* ── внешний плеер ── */
  async function copyStream() {
    if (!videoUrl) {
      error = "Сначала включи наш плеер для этой серии";
      return;
    }
    try {
      await navigator.clipboard.writeText(videoUrl);
    } catch (e) {
      error = String((e as Error)?.message ?? e);
    }
  }

  function grabFrame() {
    const v = videoEl;
    if (!v || !v.videoWidth) {
      error = "Кадр ещё не готов";
      return;
    }
    const c = document.createElement("canvas");
    c.width = v.videoWidth;
    c.height = v.videoHeight;
    const ctx = c.getContext("2d");
    if (!ctx) return;
    ctx.drawImage(v, 0, 0);
    const a = document.createElement("a");
    a.href = c.toDataURL("image/png");
    a.download = `anix-${releaseId}-${Date.now()}.png`;
    a.click();
  }

  async function openExternal() {
    if (sourceKind !== "video" || !videoUrl) {
      error = "Сначала включи наш плеер для этой серии";
      return;
    }
    const p = extPlayers.find((x) => x.id === ps.externalPlayer) ?? extPlayers[0];
    if (!p) {
      error = "mpv, VLC или PotPlayer не найдены";
      return;
    }
    try {
      await apiExternalOpen({
        player: p.id,
        url: videoUrl,
        start: currentTime,
        referer: mode === "api" ? (current?.url ?? undefined) : "https://animego.me/",
        userAgent: navigator.userAgent,
      });
    } catch (e) {
      error = String((e as Error)?.message ?? e);
    }
  }

  /* ── локально ── */
  async function playLocal(id: number) {
    const request = ++resolveGen;
    resolving = true;
    videoEl?.pause();
    error = null;
    try {
      const o = await apiDlOffline(id);
      if (request !== resolveGen) return;
      if (!o.url) throw new Error("Скачанный файл недоступен");
      localId = id;
      mode = "local";
      resumePrompt = null;
      const tc = tcGet(tcKey());
      await playNative(o.url, o.url.includes(".m3u8") ? "hls" : "mp4", null, tc && tc.sec > 30 ? tc.sec : null);
    } catch (e) {
      if (request === resolveGen) error = String(e);
    } finally {
      if (request === resolveGen) resolving = false;
    }
  }

  async function openDownloadedSeries(id: number) {
    mode = "local";
    try {
      dlJobs = await apiDlList();
      if (!localDone.some((job) => job.id === id)) throw new Error("Скачанная серия не найдена");
      await playLocal(id);
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  /* ── контролы ── */
  function togglePlay() {
    const el = videoEl;
    if (!el) return;
    if (el.paused) el.play().catch(() => {});
    else el.pause();
  }

  function syncPaused() {
    paused = !!videoEl?.paused;
  }

  function onSeek(t: number) {
    const el = videoEl;
    if (!el) return;
    el.currentTime = t;
  }

  function onSeekBy(d: number) {
    const el = videoEl;
    if (!el) return;
    el.currentTime = Math.max(0, Math.min(el.duration || 1e9, el.currentTime + d));
  }

  function onRate(r: number) {
    ps.rate = clampRate(r);
    savePSettings(ps);
    if (videoEl) videoEl.playbackRate = ps.rate;
  }

  function onQuality(q: string) {
    quality = q;
    const hls = hlsInstance;
    if (!hls) return;
    if (q === "auto") hls.currentLevel = -1;
    else {
      const i = qualities.indexOf(q);
      if (i >= 0) hls.currentLevel = hls.levels.map((l: any, idx: number) => ({ l, idx })).filter((x: any) => x.l.height === Number(q)).sort((a: any, b: any) => b.l.bitrate - a.l.bitrate)[0]?.idx ?? -1;
    }
  }

  function onSkip(kind: "opening" | "ending") {
    const r = kind === "opening" ? skipMarks?.opening : skipMarks?.ending;
    if (r) onSeek(r.end + 0.2);
  }

  function onNext() {
    if (mode === "api" && epIndex < episodes.length - 1) pickEpisode(epIndex + 1);
    else if (mode === "aniboom") abGo(1);
    else if (mode === "local") {
      const idx = localDone.findIndex((j) => j.id === localId);
      const next = idx >= 0 ? localDone[idx + 1] : undefined;
      if (next) void playLocal(next.id);
    }
  }

  function hasNext(): boolean {
    if (mode === "api") return epIndex < episodes.length - 1;
    if (mode === "aniboom") return abEpisode < abEpisodesCount;
    const idx = localDone.findIndex((j) => j.id === localId);
    return idx >= 0 && idx < localDone.length - 1;
  }

  async function onPip() {
    try {
      if (document.pictureInPictureElement) await document.exitPictureInPicture();
      else await videoEl?.requestPictureInPicture();
    } catch {
      /* ignore */
    }
  }

  async function onFullscreen() {
    const next = !fullscreen;
    fullscreen = next;
    try {
      if (document.fullscreenElement) {
        await document.exitFullscreen();
      } else if (next) {
        const el = document.querySelector(".watch") as HTMLElement | null;
        await el?.requestFullscreen();
      }
    } catch {
      /* CSS-фуллскрин ниже всё равно сработает */
    }
    try {
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      await getCurrentWindow().setFullscreen(next);
    } catch {
      /* окно может не поддерживать */
    }
  }

  $effect(() => {
    const onFs = () => {
      fullscreen = !!document.fullscreenElement;
    };
    document.addEventListener("fullscreenchange", onFs);
    return () => document.removeEventListener("fullscreenchange", onFs);
  });

  async function onAlwaysOnTop() {
    try {
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      const app = getCurrentWindow();
      alwaysOnTop = !alwaysOnTop;
      await app.setAlwaysOnTop(alwaysOnTop);
    } catch {
      /* ignore */
    }
  }

  function onSettingsToggle() {
    settingsOpen = !settingsOpen;
  }

  function setPs(patch: Partial<PlayerSettings>) {
    ps = { ...ps, ...patch };
    savePSettings(ps);
  }

  function tcResetPrompt() {
    resumePrompt = null;
  }

  /* таймкод: сэмплируем timeupdate */
  let lastSave = 0;
  function onTimeUpdate() {
    const el = videoEl;
    if (!el) return;
    currentTime = el.currentTime;
    duration = el.duration || 0;
    const buf: { start: number; end: number }[] = [];
    for (let i = 0; i < el.buffered.length; i++) buf.push({ start: el.buffered.start(i), end: el.buffered.end(i) });
    buffered = buf;

    if (resumePrompt && currentTime > 30) resumePrompt = null;

    if (currentTime > 3 && duration > 0 && !resolving && !modeSwitching) {
      const now = Date.now();
      if (now - lastSave > 15000) {
        lastSave = now;
        tcSave(tcKey(), currentTime, duration);
      }
    }
  }

  function onEnded() {
    paused = true;
    tcClear(tcKey());
    if (mode === "api" && entry && current) {
      void apiMarkWatched(releaseId, entry.typeId, entry.sourceId, current.position);
    }
    writeProgress();
    if (ps.autoNext && hasNext()) startNextCountdown();
  }

  function startNextCountdown() {
    nextCountdown = 5;
    const t = setInterval(() => {
      nextCountdown = (nextCountdown ?? 1) - 1;
      if (nextCountdown === 0) {
        clearInterval(t);
        nextCountdown = null;
        onNext();
      }
    }, 1000);
  }

  /* хоткеи */
  function onKeydown(e: KeyboardEvent) {
    if (capturing) {
      e.preventDefault();
      e.stopPropagation();
      if (e.code !== "Escape") {
        setPs({ keys: { ...ps.keys, [capturing]: e.code } });
      }
      capturing = null;
      return;
    }
    const tag = (e.target as HTMLElement)?.tagName;
    if (tag === "INPUT" || tag === "SELECT" || tag === "TEXTAREA") return;
    if (sourceKind !== "video") return;
    if (e.code === "Escape") {
      if (fullscreen) void onFullscreen();
      return;
    }
    const action = (Object.keys(ps.keys) as PlayerHotkey[]).find((k) => ps.keys[k] === e.code);
    if (!action) return;
    e.preventDefault();
    switch (action) {
      case "playPause":
        togglePlay();
        break;
      case "seekBack":
        onSeekBy(-ps.seekSeconds);
        break;
      case "seekForward":
        onSeekBy(ps.seekSeconds);
        break;
      case "rewind":
        onSeekBy(-ps.rewindSeconds);
        break;
      case "volumeUp":
        setPs({ volume: Math.min(100, ps.volume + 5) });
        break;
      case "volumeDown":
        setPs({ volume: Math.max(0, ps.volume - 5) });
        break;
      case "mute":
        setPs({ muted: !ps.muted });
        break;
      case "fullscreen":
        void onFullscreen();
        break;
      case "alwaysOnTop":
        void onAlwaysOnTop();
        break;
      case "next":
        if (hasNext()) onNext();
        break;
      case "stats":
        setPs({ stats: !ps.stats });
        break;
    }
  }

  function onWheelRate(e: WheelEvent) {
    if (!e.ctrlKey || !ps.wheelSpeed) return;
    e.preventDefault();
    onRate(ps.rate + (e.deltaY < 0 ? 0.05 : -0.05));
  }

  function refreshStats() {
    const v = videoEl;
    if (!v) return;
    const hls = hlsInstance;
    const lv = hls?.levels?.[hls.currentLevel >= 0 ? hls.currentLevel : hls.loadLevel];
    const q = v.getVideoPlaybackQuality?.();
    const ahead =
      v.buffered.length > 0
        ? Math.max(0, v.buffered.end(v.buffered.length - 1) - v.currentTime)
        : 0;
    stats = {
      res: a4kActive && canvasEl ? `${canvasEl.width}×${canvasEl.height}` : `${v.videoWidth}×${v.videoHeight}`,
      codec: lv?.videoCodec ?? "—",
      quality: lv?.height ? `${lv.height}p${hls?.autoLevelEnabled ? " авто" : ""}` : qualityLabel,
      bitrate: lv?.bitrate ? `${(lv.bitrate / 1_000_000).toFixed(2)} Мбит/с` : "—",
      buf: `${ahead.toFixed(1)} с`,
      dropped: q?.droppedVideoFrames ?? 0,
      frames: q?.totalVideoFrames ?? 0,
      mode: a4kActive ? `Anime4K · ${ps.a4kIntensity}` : "WebView2",
      speed: `${ps.rate.toFixed(2)}×`,
    };
  }

  $effect(() => {
    if (!ps.stats) return;
    refreshStats();
    const t = setInterval(refreshStats, 500);
    return () => clearInterval(t);
  });

  function pushDiscord() {
    if (!release || !ps.discordRpc) return;
    const v = videoEl;
    const ep = mode === "aniboom" ? `Серия ${abEpisode}` : current?.name ?? label ?? "Серия";
    void apiDiscordSet({
      title: title(release),
      episode: ep,
      position: v?.currentTime ?? 0,
      duration: Number.isFinite(v?.duration) ? v!.duration : 0,
      poster: release.image ?? null,
      paused,
      url: `https://anixart.tv/release/${releaseId}`,
    });
  }

  $effect(() => {
    void release?.id;
    void label;
    void paused;
    void mode;
    if (!ps.discordRpc) {
      void apiDiscordClear();
      return;
    }
    pushDiscord();
    const t = setInterval(pushDiscord, 20000);
    return () => {
      clearInterval(t);
      void apiDiscordClear();
    };
  });

  $effect(() => {
    if (videoEl) {
      videoEl.volume = ps.muted ? 0 : ps.volume / 100;
      videoEl.muted = ps.muted;
      videoEl.playbackRate = ps.rate;
    }
  });

  /* ── Anime4K ── */
  function toggle2160() {
    if (ps.a4k !== "off") {
      setPs({ a4k: "off" });
    } else {
      if (hlsInstance?.levels?.length) {
        hlsInstance.currentLevel = hlsInstance.levels.length - 1;
      }
      setPs({ a4k: "balance", a4kRes: "2160", a4kIntensity: "optimal" });
    }
  }

  $effect(() => {
    if (mobilePlatform) return;
    if (sourceKind !== "video") return;
    void a4kTick;
    void ps.fit;
    const el = videoEl;
    const cv = canvasEl;
    if (!el || !cv) return;
    const type = ps.a4k;
    const intensity = ps.a4kIntensity;
    const th = a4kHeight(ps.a4kRes);
    (async () => {
      a4kSession?.stop();
      a4kSession = null;
      a4kActive = false;
      if (type === "off") {
        return;
      }
      if (!(await probeWebGpuAvailable())) return;
      a4kBusy = true;
      try {
        a4kSession = await startA4k({
          video: el,
          canvas: cv,
          type,
          intensity,
          targetHeight: th,
          container: el.parentElement,
          fit: ps.fit,
        });
        a4kActive = !!a4kSession;
      } catch {
        a4kSession = null;
        a4kActive = false;
      }
      a4kBusy = false;
    })();
    return () => {
      a4kSession?.stop();
      a4kSession = null;
      a4kActive = false;
    };
  });

  // при смене размера окна/фуллскрина пересобираем апскейл под новый размер
  $effect(() => {
    const el = videoEl?.parentElement;
    if (!el) return;
    let t: ReturnType<typeof setTimeout>;
    const ro = new ResizeObserver(() => {
      clearTimeout(t);
      t = setTimeout(() => (a4kTick += 1), 180);
    });
    ro.observe(el);
    return () => {
      ro.disconnect();
      clearTimeout(t);
    };
  });

  /* ── Surround / EQ ── */  $effect(() => {
    const el = videoEl;
    if (!el || sourceKind !== "video") return;
    if (!surroundAttached) {
      surround.attach(el);
      surroundAttached = true;
    }
    surround.setVolume(ps.muted ? 0 : ps.volume / 100);
    void surround.setMode(ps.surround);
  });

  $effect(() => {
    if (ps.surround === "equalizer") void surround.setEq({ ...ps.eq });
  });

  let surroundAttached = false;

  $effect(() => {
    if (current) writeProgress();
  });
  $effect(() => {
    if (mode === "aniboom" && abStream) writeProgress();
  });

  onMount(() => {
    const download = page.url.searchParams.get("download");
    if (download === null) void load();
    else void openDownloadedSeries(Number(download));
    return () => {
      resolveGen++;
      detachHls();
    };
  });

  const hasNextDerived = $derived(hasNext());

  const label = $derived(
    mode === "local" ? localForCurrent?.episodeName : mode === "api" ? current?.name : `${abEpisode} серия`
  );
</script>

<svelte:window onkeydown={onKeydown} />

<div class="watch" class:fs={fullscreen}>
  <div class="stage" onwheel={onWheelRate}>
    <video
      bind:this={videoEl}
      ontimeupdate={onTimeUpdate}
      onplay={syncPaused}
      onpause={syncPaused}
      onended={onEnded}
      playsinline
      hidden={loading || resolving || sourceKind === "iframe" || !videoUrl}
      class:a4k-hide={a4kActive}
    ></video>
    {#if loading || resolving}
      <div class="center"><span class="spin big"></span></div>
    {:else if error && !iframeUrl && !videoUrl}
      <div class="center err glass">
        <p>Ошибка плеера</p>
        <code>{error}</code>
        <a class="pill ghost" href={mode === "local" ? "/downloads" : `/release/${releaseId}`}>← {mode === "local" ? "К загрузкам" : "К тайтлу"}</a>
      </div>
    {:else if sourceKind === "iframe"}
      <iframe
        src={iframeUrl}
        title="Плеер"
        allow="autoplay; fullscreen; encrypted-media; picture-in-picture"
        allowfullscreen
      ></iframe>
    {:else}
      <canvas bind:this={canvasEl} class="a4k-canvas" class:on={a4kActive} class:off={!a4kActive}></canvas>
      {#if ps.stats}
        <div class="stats glass">
          <button class="stats-x" onclick={() => setPs({ stats: false })} aria-label="Скрыть статистику">×</button>
          <div><b>{stats.res}</b> · {stats.quality}</div>
          <div>кодек: {stats.codec}</div>
          <div>битрейт: {stats.bitrate}</div>
          <div>буфер: {stats.buf} · {stats.speed}</div>
          <div>кадры: {stats.frames} · дропы: {stats.dropped}</div>
          <div>GPU: {stats.mode}</div>
        </div>
      {/if}
      {#if !mobilePlatform}
        <button class="q4k" class:on={ps.a4k !== "off"} onclick={toggle2160} title="Апскейл до 2160p (Anime4K)">
          2160p
        </button>
      {/if}

      {#if resumePrompt}
        <div class="prompt glass">
          <div>Продолжить с {fmtTime(resumePrompt.sec)}?</div>
          <div class="pbtns">
            <button class="pill accent small" onclick={() => { const s = resumePrompt!.sec; resumePrompt = null; onSeek(s); }}>Продолжить</button>
            <button class="pill ghost small" onclick={() => { tcClear(tcKey()); resumePrompt = null; onSeek(0); }}>Сначала</button>
          </div>
        </div>
      {/if}

      {#if nextCountdown !== null}
        <div class="prompt glass">
          <div>Следующая серия через {nextCountdown}…</div>
          <div class="pbtns">
            <button class="pill accent small" onclick={() => { nextCountdown = null; onNext(); }}>Сейчас</button>
            <button class="pill ghost small" onclick={() => { nextCountdown = null; setPs({ autoNext: false }); }}>Не надо</button>
          </div>
        </div>
      {/if}
    {/if}

    {#if !loading}
      <div class="top">
        <a class="tbtn" href={mode === "local" ? "/downloads" : `/release/${releaseId}`} title={mode === "local" ? "К загрузкам" : "К тайтлу"}>
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="m15 6-6 6 6 6" /></svg>
        </a>
        <div class="tinfo">
          <span class="tt">{release ? title(release) : localForCurrent?.releaseTitle ?? ""}</span>
          <span class="te">{label}{sourceKind === "video" ? "" : " · веб-плеер"}</span>
        </div>
        <button class="tbtn" onclick={onFullscreen} title="Полный экран (F)">
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="M8 3H5a2 2 0 0 0-2 2v3M16 3h3a2 2 0 0 1 2 2v3M8 21H5a2 2 0 0 1-2-2v-3M16 21h3a2 2 0 0 0 2-2v-3" /></svg>
        </button>
      </div>
    {/if}
  </div>

  {#if !loading && !resolving && sourceKind === "video" && videoUrl}
    <Controls
      bind:paused
      bind:muted={ps.muted}
      bind:volume={ps.volume}
      bind:rate={ps.rate}
      settings={ps}
      {currentTime}
      {duration}
      {buffered}
      {quality}
      {qualities}
      skip={skipMarks}
      hasNext={hasNextDerived}
      bind:alwaysOnTop
      onTogglePlay={togglePlay}
      onSeek={onSeek}
      onSeekBy={onSeekBy}
      onRate={onRate}
      onQuality={onQuality}
      onSkip={onSkip}
      onNext={onNext}
      onPip={onPip}
      onFullscreen={onFullscreen}
      onAlwaysOnTop={onAlwaysOnTop}
      onSettings={onSettingsToggle}
    />
  {/if}

  {#if !loading}
    {#if settingsOpen}
      <div class="setglass glass menu-panel" class:sub={menu !== "main"}>
        {#if menu !== "main"}
          <div class="subpanel">
            <div class="subhead">
              <button class="back" onclick={() => (menu = "main")} aria-label="Назад">←</button>
              <b>{menu === "quality" ? "Качество" : menu === "a4k" ? "Anime4K" : menu === "aspect" ? "Соотношение сторон" : menu === "sound" ? "Объёмный звук" : menu === "eq" ? "Эквалайзер" : menu === "speed" ? "Скорость" : "Воспроизведение"}</b>
              <button class="x" onclick={() => (settingsOpen = false)} aria-label="Закрыть">×</button>
            </div>
            {#if menu === "quality"}
              <button class="opt" class:active={quality === "auto"} onclick={() => { onQuality("auto"); menu = "main"; }}>Авто</button>
              {#each qualities as q (q)}
                <button class="opt" class:active={quality === q} onclick={() => { onQuality(q); menu = "main"; }}>{q}p</button>
              {/each}
            {:else if menu === "a4k"}
              {#each Object.entries(A4K_LABELS) as [v, l] (v)}
                <button class="opt" class:active={ps.a4k === v} onclick={() => setPs({ a4k: v as any })}>{l}</button>
              {/each}
              {#if ps.a4k !== "off"}
                <div class="sep">Интенсивность</div>
                {#each A4K_INTENSITY as it (it.id)}
                  <button class="opt" class:active={ps.a4kIntensity === it.id} onclick={() => setPs({ a4kIntensity: it.id })}>{it.label}</button>
                {/each}
                <div class="sep">Разрешение</div>
                {#each A4K_RES_OPTS as [v, l] (v)}
                  <button class="opt" class:active={ps.a4kRes === v} onclick={() => setPs({ a4kRes: v as any })}>{l}</button>
                {/each}
              {/if}
            {:else if menu === "aspect"}
              <button class="opt" class:active={ps.fit === "contain"} onclick={() => { setPs({ fit: "contain" }); menu = "main"; }}>Авто / Вписать</button>
              <button class="opt" class:active={ps.fit === "cover"} onclick={() => { setPs({ fit: "cover" }); menu = "main"; }}>Растянуть</button>
            {:else if menu === "sound"}
              <div class="gtitle">КИНО</div>
              {#each ["cinema", "cinemaPlus"] as v (v)}
                <button class="opt" class:active={ps.surround === v} onclick={() => { setPs({ surround: v as any }); menu = "main"; }}>{SURROUND_LABELS[v as keyof typeof SURROUND_LABELS]}</button>
              {/each}
              <div class="gtitle">IMAGING</div>
              {#each ["widener", "superStereo"] as v (v)}
                <button class="opt" class:active={ps.surround === v} onclick={() => { setPs({ surround: v as any }); menu = "main"; }}>{SURROUND_LABELS[v as keyof typeof SURROUND_LABELS]}</button>
              {/each}
              <div class="gtitle">БИБЛИОТЕКИ</div>
              <button class="opt" class:active={ps.surround === "off"} onclick={() => { setPs({ surround: "off" }); menu = "main"; }}>Выкл</button>
              <button class="opt" class:active={ps.surround === "equalizer"} onclick={() => { setPs({ surround: "equalizer" }); menu = "eq"; }}>Эквалайзер</button>
            {:else if menu === "eq"}
              <div class="eqhead">
                <span>Эквалайзер</span>
                <button class="reset" onclick={() => setPs({ eq: {} })}>Сброс</button>
              </div>
              <div class="eqv">
                {#each EQ_BANDS as b (b.id)}
                  <label class="eqcol">
                    <input type="range" min="-12" max="12" step="0.5" value={ps.eq[b.id] ?? 0} oninput={(e) => setPs({ eq: { ...ps.eq, [b.id]: Number((e.currentTarget as HTMLInputElement).value) } })} />
                    <span>{b.label}</span>
                  </label>
                {/each}
              </div>
            {:else if menu === "speed"}
              <div class="speedrow">
                <input type="range" min="0.5" max="4" step="0.05" value={ps.rate} oninput={(e) => setPs({ rate: Number((e.currentTarget as HTMLInputElement).value) })} />
                <b>{ps.rate.toFixed(2)}×</b>
              </div>
              <div class="sep">Сброс</div>
              <button class="opt" onclick={() => setPs({ rate: 1 })}>1×</button>
            {:else}
              <div class="setrow"><span>Kodik через наш плеер</span><input type="checkbox" checked={ps.preferNative} onchange={(e) => setPs({ preferNative: (e.currentTarget as HTMLInputElement).checked })} /></div>
              <div class="setrow"><span>Автопереход</span><input type="checkbox" checked={ps.autoNext} onchange={(e) => setPs({ autoNext: (e.currentTarget as HTMLInputElement).checked })} /></div>
              <div class="setrow"><span>Статистика плеера</span><input type="checkbox" checked={ps.stats} onchange={(e) => setPs({ stats: (e.currentTarget as HTMLInputElement).checked })} /></div>
              <div class="setrow"><span>Discord Rich Presence</span><input type="checkbox" checked={ps.discordRpc} onchange={(e) => setPs({ discordRpc: (e.currentTarget as HTMLInputElement).checked })} /></div>
              <div class="setrow"><span>Ctrl+колесо — скорость</span><input type="checkbox" checked={ps.wheelSpeed} onchange={(e) => setPs({ wheelSpeed: (e.currentTarget as HTMLInputElement).checked })} /></div>
              <div class="setrow"><span>Шаг перемотки</span>
                <select value={ps.seekSeconds} onchange={(e) => setPs({ seekSeconds: Number((e.currentTarget as HTMLSelectElement).value) })}>
                  {#each [5, 10, 15, 30, 60] as s (s)}<option value={s}>{s} с</option>{/each}
                </select>
              </div>
              <div class="setrow"><span>«Назад к опенингу»</span>
                <select value={ps.rewindSeconds} onchange={(e) => setPs({ rewindSeconds: Number((e.currentTarget as HTMLSelectElement).value) })}>
                  {#each [30, 60, 85, 120] as s (s)}<option value={s}>{fmtTime(s)}</option>{/each}
                </select>
              </div>
              <div class="sep">Внешний плеер</div>
              {#if extPlayers.length}
                {#each extPlayers as p (p.id)}
                  <button class="opt" class:active={ps.externalPlayer === p.id} onclick={() => setPs({ externalPlayer: p.id })}>{p.label}</button>
                {/each}
                <button class="opt" onclick={() => void openExternal()}>Открыть текущую серию</button>
              {:else}
                <p class="dim small">mpv, VLC или PotPlayer не найдены</p>
              {/if}
              <div class="sep">Плеер</div>
              <button class="opt" onclick={() => void copyStream()}>Копировать ссылку на поток</button>
              <button class="opt" onclick={grabFrame}>Скриншот кадра</button>
              <div class="sep">Горячие клавиши</div>
              {#each HOTKEY_ITEMS as [id, label] (id)}
                <div class="setrow">
                  <span>{label}</span>
                  <button class="keybtn" class:rec={capturing === id} onclick={() => (capturing = id)}>
                    {capturing === id ? "нажми клавишу" : keyLabel(ps.keys[id])}
                  </button>
                </div>
              {/each}
              <button class="opt" onclick={() => setPs({ keys: { ...HOTKEY_DEFAULTS } })}>Сбросить клавиши</button>
            {/if}
          </div>
        {/if}

        <div class="mainpanel">
          <button class="mrow" onclick={() => (menu = "quality")}>
            <span class="mi">◎</span><span class="mt"><b>Качество</b><small>{qualityLabel}</small></span><span class="mv">›</span>
          </button>
          {#if !mobilePlatform}
            <button class="mrow" onclick={() => (menu = "a4k")}>
              <span class="mi">✦</span><span class="mt"><b>Anime4K</b><small>{A4K_LABELS[ps.a4k] ?? "Выкл"}{ps.a4k !== "off" ? ` · ${A4K_INTENSITY.find((i) => i.id === ps.a4kIntensity)?.label ?? ""} · ${ps.a4kRes === "2160" ? "4K" : ps.a4kRes === "auto" ? "Авто" : ps.a4kRes + "p"}` : ""}</small></span><span class="mv">›</span>
            </button>
          {/if}
          <button class="mrow" onclick={() => (menu = "aspect")}>
            <span class="mi">▭</span><span class="mt"><b>Соотношение сторон</b><small>{ps.fit === "cover" ? "Растянуть" : "Авто"}</small></span><span class="mv">›</span>
          </button>
          <button class="mrow" onclick={() => (menu = "sound")}>
            <span class="mi">▮</span><span class="mt"><b>Объёмный звук + EQ</b><small>{SURROUND_LABELS[ps.surround]}</small></span><span class="mv">›</span>
          </button>
          <div class="mrow static">
            <span class="mi">↻</span><span class="mt"><b>Скорость</b></span><span class="mv">{ps.rate.toFixed(2)}×</span>
          </div>
          <input class="speedslider" type="range" min="0.5" max="4" step="0.05" value={ps.rate} oninput={(e) => setPs({ rate: Number((e.currentTarget as HTMLInputElement).value) })} />
          <button class="mrow" onclick={() => (menu = "playback")}>
            <span class="mi">⚙</span><span class="mt"><b>Воспроизведение</b></span><span class="mv">›</span>
          </button>
          <button class="done" onclick={() => (settingsOpen = false)}>Готово</button>
        </div>
      </div>
    {/if}

    <div class="bar glass epsbar">
      <div class="row">
        <div class="left">
          {#if mode === "api"}
            <button class="pill ghost small" onclick={() => { if (epIndex > 0) pickEpisode(epIndex - 1); }} disabled={epIndex === 0}>← Пред.</button>
            <span class="pos">{epIndex + 1} / {episodes.length}</span>
            <button class="pill accent small" onclick={() => { if (epIndex < episodes.length - 1) pickEpisode(epIndex + 1); }} disabled={epIndex >= episodes.length - 1}>След. →</button>
          {:else if mode === "aniboom"}
            <button class="pill ghost small" onclick={() => abGo(-1)} disabled={abEpisode <= 1}>← Пред.</button>
            <span class="pos">{abEpisode} / {abEpisodesCount || "?"}</span>
            <button class="pill accent small" onclick={() => abGo(1)} disabled={abEpisodesCount > 0 && abEpisode >= abEpisodesCount}>След. →</button>
          {:else}
            <span class="pos">Локальная серия</span>
          {/if}
        </div>
        <div class="right">
          <div class="dl">
            {#if mode === "local"}
              <span class="chip">Локальный плейлист</span>
            {:else}
              {@const job = dlJobs.find((j) => j.releaseId === releaseId && j.position === curPosition)}
              {#if job && (job.status.status === "running" || job.status.status === "queued")}
                <div class="dlrun">
                  <ProgressRing
                    value={job.status.status === "running" && job.status.total > 0 ? Math.round((job.status.done / job.status.total) * 100) : 0}
                    state={job.status.status === "running" ? "running" : "queued"}
                    size={34}
                    stroke={3}
                  />
                  <span class="chip">⬇ {job.status.status === "running" ? job.status.label : "В очереди"}</span>
                </div>
              {:else if job && job.status.status === "done"}
                <button class="pill accent small" onclick={() => job && void playLocal(job.id)}>▶ Скачано</button>
              {:else}
                <button class="pill ghost small" onclick={startDownload} title="Скачать серию на диск">⬇ Скачать</button>
              {/if}
            {/if}
          </div>

          <select
            class="player-select"
            value={mode}
            onchange={(e) => {
              const v = (e.currentTarget as HTMLSelectElement).value;
              if (v === "api") { mode = "api"; if (ps.preferNative && current?.url) void playEpisodeNative(); else if (current?.url) playIframe(current.url); }
              else if (v === "local") {
                const job = localDone[0];
                if (job) void playLocal(job.id);
              }
              else { void enableAniboom(); }
            }}
          >
            <option value="api" disabled={!players.length}>Плеер: {entry ? entry.sourceName : "API"}</option>
            <option value="aniboom" disabled={!aniboomId}>AniBoom{aniboomId ? "" : " (не найден)"}</option>
            {#if localDone.length}
              <option value="local">Локально ({localDone.length})</option>
            {/if}
          </select>

          {#if mode === "api" && players.length > 1}
            <select bind:value={playerIdx} onchange={() => pickPlayer(playerIdx)}>
              {#each players as p, i (i)}
                <option value={i}>{p.sourceName}{p.isSub ? " · субтитры" : ""}{p.typeName ? ` · ${p.typeName}` : ""}{p.workers ? ` (${p.workers})` : ""}</option>
              {/each}
            </select>
          {:else if mode === "aniboom" && abVoices.length}
            <select bind:value={abVoiceIdx} onchange={() => loadAniboomStream()}>
              {#each abVoices as v, i (v.translation)}
                <option value={i}>{v.name}</option>
              {/each}
            </select>
          {:else if mode === "local" && localDone.length > 1}
            <select value={localForCurrent?.id ?? ""} onchange={(e) => { const id = Number((e.currentTarget as HTMLSelectElement).value); const job = localDone.find((j) => j.id === id); if (job) void playLocal(id); }}>
              {#each localDone as j (j.id)}
                <option value={j.id}>{j.episodeName}</option>
              {/each}
            </select>
          {/if}
        </div>
      </div>

      <div class="eps scroll-x">
        {#if mode === "api"}
          {#each episodes as e, i (e.position)}
            <button class="ep" class:active={i === epIndex} class:watched={e.is_watched} onclick={() => pickEpisode(i)}>
              {e.position}
              {#if e.is_filler}<span class="f">ф</span>{/if}
            </button>
          {/each}
        {:else if mode === "aniboom"}
          {#each Array(abEpisodesCount || 0) as _, i (i)}
            <button class="ep" class:active={i + 1 === abEpisode} onclick={() => { abEpisode = i + 1; writeProgress(); loadAniboomVoices(); }}>
              {i + 1}
            </button>
          {/each}
        {:else}
          {#each localDone as j (j.id)}
            <button class="ep" class:active={j.id === localForCurrent?.id} onclick={() => void playLocal(j.id)}>
              {j.position}
            </button>
          {/each}
        {/if}
      </div>
    </div>
  {/if}
</div>

<style>
  .watch {
    position: fixed;
    top: var(--titlebar-h);
    left: 0;
    right: 0;
    bottom: var(--safe-bottom);
    display: flex;
    flex-direction: column;
    background: #000;
    z-index: 40;
  }
  .watch.fs {
    top: 0;
    bottom: 0;
    z-index: 1000;
  }
  .watch.fs .epsbar {
    display: none;
  }
  .stage {
    position: relative;
    flex: 1;
    min-height: 0;
    background: #000;
    overflow: hidden;
  }
  .stage iframe,
  .stage video {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    border: 0;
    background: #000;
  }
  .center {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    gap: 14px;
    align-items: center;
    justify-content: center;
    color: var(--text-2);
  }
  .err {
    padding: 24px 30px;
    border-radius: var(--radius-lg);
    max-width: 560px;
    text-align: center;
  }
  .err code {
    font-size: 0.8em;
    word-break: break-all;
    user-select: text;
  }
  .prompt {
    position: absolute;
    top: 74px;
    left: 50%;
    transform: translateX(-50%);
    padding: 14px 20px;
    border-radius: var(--radius);
    display: flex;
    flex-direction: column;
    gap: 10px;
    align-items: center;
    z-index: 6;
    font-weight: 600;
  }
  .pbtns {
    display: flex;
    gap: 10px;
  }
  .small {
    padding: 8px 16px;
    font-size: 0.88em;
  }
  .top {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 16px;
    background: linear-gradient(to bottom, rgba(0, 0, 0, 0.65), transparent);
    pointer-events: none;
    z-index: 4;
  }
  .tbtn,
  .tinfo {
    pointer-events: auto;
  }
  .tbtn {
    width: 38px;
    height: 38px;
    border-radius: 50%;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: #fff;
    background: rgba(0, 0, 0, 0.45);
  }
  .tbtn:hover {
    background: rgba(0, 0, 0, 0.7);
  }
  .tinfo {
    display: flex;
    align-items: baseline;
    gap: 10px;
    min-width: 0;
    color: #fff;
    text-shadow: 0 1px 8px rgba(0, 0, 0, 0.8);
  }
  .tt {
    font-weight: 700;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .te {
    color: rgba(255, 255, 255, 0.75);
    font-size: 0.9em;
    white-space: nowrap;
  }
  .bar {
    padding: 10px 16px calc(12px + var(--safe-bottom));
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
  }
  .left,
  .right,
  .dl {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .dlrun {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }
  .pos {
    color: var(--text-2);
    font-size: 0.9em;
    font-variant-numeric: tabular-nums;
  }
  .right select {
    background: color-mix(in srgb, var(--text) 8%, transparent);
  }
  .player-select {
    max-width: 240px;
    font-weight: 600;
  }
  .small {
    padding: 8px 16px;
    font-size: 0.88em;
  }
  .eps {
    display: flex;
    gap: 6px;
    overflow-x: auto;
    padding-bottom: 2px;
  }
  .ep {
    flex: 0 0 auto;
    min-width: 38px;
    height: 32px;
    padding: 0 10px;
    border-radius: 9px;
    font-size: 0.85em;
    font-weight: 600;
    color: var(--text-2);
    background: color-mix(in srgb, var(--text) 7%, transparent);
    border: 1px solid transparent;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 3px;
    font-variant-numeric: tabular-nums;
  }
  .ep:hover {
    color: var(--text);
    background: color-mix(in srgb, var(--text) 14%, transparent);
  }
  .ep.active {
    background: var(--accent-grad);
    color: #fff;
  }
  .ep.watched {
    color: color-mix(in srgb, var(--accent) 70%, var(--text-2));
  }
  .ep .f {
    font-size: 0.7em;
    opacity: 0.8;
  }
  .setglass {
    position: absolute;
    right: 16px;
    bottom: 132px;
    z-index: 8;
    padding: 14px 16px;
    border-radius: var(--radius);
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-width: 280px;
  }
  .setrow {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 14px;
    font-size: 0.9em;
    color: var(--text-2);
  }
  .setrow select {
    background: color-mix(in srgb, var(--text) 8%, transparent);
    border: 0;
    border-radius: 8px;
    padding: 4px 8px;
    color: var(--text);
  }
  .setrow input[type="checkbox"] {
    appearance: none;
    -webkit-appearance: none;
    width: 40px;
    height: 23px;
    flex: 0 0 auto;
    border-radius: 999px;
    border: 1px solid color-mix(in srgb, var(--text) 22%, transparent);
    background: color-mix(in srgb, var(--text) 12%, transparent);
    position: relative;
    cursor: pointer;
    transition: background 0.18s ease, border-color 0.18s ease;
  }
  .setrow input[type="checkbox"]::after {
    content: "";
    position: absolute;
    top: 3px;
    left: 3px;
    width: 15px;
    height: 15px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.35);
    transition: transform 0.18s ease;
  }
  .setrow input[type="checkbox"]:checked {
    background: var(--accent-grad);
    border-color: transparent;
  }
  .setrow input[type="checkbox"]:checked::after {
    transform: translateX(17px);
  }
  .close-set {
    align-self: flex-end;
    padding: 6px 14px;
    font-size: 0.82em;
  }
  .menu-panel {
    padding: 0;
    min-width: 330px;
    overflow: visible;
  }
  .mainpanel {
    display: flex;
    flex-direction: column;
    padding: 8px;
    gap: 2px;
  }
  .mrow {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    border-radius: 10px;
    text-align: left;
    background: none;
    color: var(--text);
  }
  .mrow:hover {
    background: color-mix(in srgb, var(--text) 7%, transparent);
  }
  .mrow.static {
    cursor: default;
  }
  .mi {
    width: 20px;
    text-align: center;
    opacity: 0.75;
    flex: none;
  }
  .mt {
    display: flex;
    flex-direction: column;
    gap: 2px;
    flex: 1;
    min-width: 0;
  }
  .mt b {
    font-size: 0.9em;
    font-weight: 600;
  }
  .mt small {
    font-size: 0.78em;
    color: var(--text-2);
  }
  .mv {
    color: var(--text-2);
    font-size: 0.85em;
    flex: none;
  }
  .speedslider {
    margin: 0 12px 8px;
    accent-color: var(--accent);
  }
  .done {
    margin: 6px 8px 10px;
    padding: 9px;
    border-radius: 9px;
    background: var(--accent-grad);
    color: #fff;
    font-weight: 700;
  }
  .subpanel {
    position: absolute;
    right: calc(100% + 12px);
    bottom: 0;
    width: 292px;
    max-height: 72vh;
    overflow-y: auto;
    padding: 10px;
    border-radius: var(--radius);
    background: color-mix(in srgb, var(--bg-2) 94%, transparent);
    border: 1px solid var(--border);
    box-shadow: var(--shadow);
    -webkit-backdrop-filter: blur(calc(var(--blur-px) * 1.5));
    backdrop-filter: blur(calc(var(--blur-px) * 1.5));
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .subhead {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 2px 4px 8px;
    border-bottom: 1px solid var(--border);
    margin-bottom: 4px;
  }
  .subhead b {
    flex: 1;
    font-size: 0.9em;
  }
  .back,
  .x {
    width: 26px;
    height: 26px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: color-mix(in srgb, var(--text) 7%, transparent);
    color: var(--text-2);
  }
  .opt {
    padding: 9px 10px;
    border-radius: 8px;
    text-align: left;
    color: var(--text-2);
    font-size: 0.88em;
  }
  .opt:hover {
    background: color-mix(in srgb, var(--text) 7%, transparent);
  }
  .opt.active {
    background: color-mix(in srgb, var(--accent) 22%, transparent);
    color: var(--text);
  }
  .gtitle {
    margin: 8px 6px 2px;
    font-size: 0.72em;
    letter-spacing: 0.08em;
    color: var(--text-2);
    font-weight: 700;
  }
  .sep {
    margin: 6px 6px;
    font-size: 0.75em;
    color: var(--text-2);
  }
  .eqhead {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 2px 6px;
    font-size: 0.85em;
  }
  .reset {
    color: var(--accent);
    font-size: 0.78em;
  }
  .eqv {
    display: flex;
    gap: 6px;
    justify-content: space-between;
    padding: 8px 4px 4px;
    height: 156px;
  }
  .eqcol {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    flex: 1;
    font-size: 0.64em;
    color: var(--text-2);
  }
  .eqcol input {
    writing-mode: vertical-lr;
    direction: rtl;
    width: 4px;
    height: 112px;
    accent-color: var(--accent);
  }
  .speedrow {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 6px;
  }
  .speedrow input {
    flex: 1;
    accent-color: var(--accent);
  }
  .speedrow b {
    font-size: 0.85em;
    font-variant-numeric: tabular-nums;
  }
  .a4k-warm {
    color: var(--text-2);
    font-size: 0.78em;
  }
  .stage :global(video.a4k-hide) {
    visibility: hidden;
  }
  .stage :global(canvas.a4k-canvas) {
    position: absolute;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    display: none;
    pointer-events: none;
  }
  .stage :global(canvas.a4k-canvas.on) {
    display: block;
  }
  .stage :global(canvas.a4k-canvas.off) {
    display: none;
  }
  .stats {
    position: absolute;
    top: 54px;
    left: 16px;
    z-index: 5;
    padding: 9px 34px 9px 12px;
    border-radius: 10px;
    font: 0.72em/1.5 ui-monospace, SFMono-Regular, Consolas, monospace;
    color: #d7d7e0;
    background: rgba(8, 8, 12, 0.72);
    pointer-events: none;
    white-space: nowrap;
  }
  .stats-x {
    position: absolute;
    top: 4px;
    right: 4px;
    width: 22px;
    height: 22px;
    border-radius: 6px;
    display: grid;
    place-items: center;
    color: #aaa;
    font-size: 1.35em;
    line-height: 1;
    pointer-events: auto;
  }
  .stats-x:hover {
    color: #fff;
    background: rgba(255, 255, 255, 0.12);
  }
  .keybtn {
    min-width: 92px;
    padding: 5px 10px;
    border-radius: 8px;
    border: 1px solid var(--border);
    background: color-mix(in srgb, var(--text) 6%, transparent);
    color: var(--text);
    font: inherit;
    font-size: 0.85em;
  }
  .keybtn:hover {
    background: color-mix(in srgb, var(--text) 12%, transparent);
  }
  .keybtn.rec {
    border-color: var(--accent);
    color: var(--accent);
  }
  .q4k {
    position: absolute;
    bottom: 22px;
    right: 20px;
    z-index: 6;
    min-width: 58px;
    padding: 6px 12px;
    border-radius: 8px;
    font-size: 0.8em;
    font-weight: 700;
    text-align: center;
    color: #fff;
    background: rgba(0, 0, 0, 0.45);
    border: 1px solid rgba(255, 255, 255, 0.25);
    -webkit-backdrop-filter: blur(8px);
    backdrop-filter: blur(8px);
  }
  .q4k:hover {
    background: rgba(0, 0, 0, 0.65);
  }
  .q4k.on {
    background: var(--accent-grad);
    border-color: transparent;
  }
  .eq {
    display: grid;
    grid-template-columns: repeat(5, 1fr);
    gap: 6px;
    padding: 4px 0 2px;
  }
  .eqband {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 0.7em;
    color: var(--text-2);
    text-align: center;
  }
  .eqband input {
    accent-color: var(--accent);
    width: 100%;
  }
  .spin {
    width: 16px;
    height: 16px;
    border-radius: 50%;
    border: 2px solid color-mix(in srgb, var(--text) 25%, transparent);
    border-top-color: var(--text);
    animation: rot 0.8s linear infinite;
  }
  .spin.big {
    width: 34px;
    height: 34px;
    border-width: 3px;
  }
  @keyframes rot {
    to {
      transform: rotate(360deg);
    }
  }
  @media (max-width: 1100px) {
    .setglass {
      bottom: 170px;
    }
  }
  @media (pointer: coarse) {
    .top {
      padding: calc(10px + var(--safe-top)) 12px 10px;
    }
    .tbtn {
      width: 40px;
      height: 40px;
    }
    .prompt {
      top: calc(54px + var(--safe-top));
      left: 12px;
      right: 12px;
      transform: none;
      padding: 14px;
    }
    .pbtns button {
      flex: 1;
    }
    .stats {
      top: calc(54px + var(--safe-top));
      left: 12px;
      right: 12px;
      white-space: normal;
    }
    .bar {
      padding: 10px 12px calc(12px + var(--safe-bottom));
    }
    .row {
      align-items: stretch;
      gap: 10px;
    }
    .left,
    .right,
    .dl {
      width: 100%;
    }
    .player-select {
      max-width: none;
      flex: 1 1 100%;
      min-height: 40px;
    }
    .pill.small,
    .small {
      padding: 12px 16px;
      font-size: 0.88em;
      flex: 1 1 auto;
      min-height: 40px;
    }
    .ep {
      height: 38px;
      min-width: 44px;
      padding: 0 12px;
      font-size: 0.88em;
    }
    .eps {
      padding-bottom: 4px;
    }
    .setglass {
      right: 10px;
      left: 10px;
      bottom: 180px;
      min-width: 0;
      max-height: calc(100% - 230px);
      overflow-y: auto;
      -webkit-overflow-scrolling: touch;
      padding: 12px;
    }
    .subpanel {
      position: fixed;
      left: 10px;
      right: 10px;
      bottom: calc(180px + var(--safe-bottom));
      width: auto;
      max-height: min(72vh, calc(100vh - 260px));
      z-index: 12;
      border-radius: 18px;
    }
    .opt {
      padding: 12px 12px;
      font-size: 0.9em;
      min-height: 40px;
    }
    .mrow {
      padding: 12px;
      min-height: 44px;
    }
    .eqv {
      height: 170px;
    }
    .eqcol input {
      height: 124px;
    }
  }
</style>
