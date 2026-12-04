import { invoke } from "@tauri-apps/api/core";
import { net } from "./stores/net.svelte";
import type {
  AniboomFind,
  AniboomStream,
  AniboomVoice,
  Banner,
  DayRail,
  Episode,
  EpisodeSource,
  EpisodeType,
  Home,
  KodikResolved,
  PlayerEntry,
  Release,
} from "./types";

export const inTauri: boolean =
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/* invoke с таймаутом: потерянный ответ Rust (перезагрузка страницы) больше не вешает UI */
const TIMEOUT_MS = 25_000;

function invokeT<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  return new Promise((resolve, reject) => {
    const t = setTimeout(
      () => reject(new Error("Сервер не ответил. Открой страницу заново (Ctrl+R).")),
      TIMEOUT_MS
    );
    invoke<T>(cmd, args).then(
      (v) => {
        clearTimeout(t);
        net.noteOk(cmd);
        resolve(v);
      },
      (e) => {
        clearTimeout(t);
        net.noteError(cmd, String((e as Error)?.message ?? e));
        reject(e);
      }
    );
  });
}

/* демо-данные для превью в обычном браузере (вне Tauri) */
const P = (h: string) => `https://s.anixmirai.com/posters/${h}.jpg`;
const demo: Release[] = [
  {
    id: 1015,
    title_ru: "Семейка не от мира сего",
    title_original: "Uchouten Kazoku",
    image: P("5Ebd5wymNczwiGYFVNLcuAPGdHrWHU"),
    grade: 4.33,
    year: "2013",
    genres: "драма, сверхъестественное",
    episodes_total: 13,
    episodes_released: 13,
    description: "Киото из параллельного мира, население которого состоит из людей, енотов-оборотней и тенгу.",
    category: { id: 1, name: "Сериал" },
    status: { id: 1, name: "Вышел" },
  },
  {
    id: 1,
    title_ru: "Милый дом Чи",
    title_original: "Chi's Sweet Home",
    image: P("GnX78D9wUDNTipqV2iSRrIlkljz3kJ"),
    grade: 4.66,
    year: "2008",
    genres: "повседневность, сэйнэн",
    episodes_total: 104,
    episodes_released: 104,
    description: "Приключения потерявшегося котёнка Чи.",
    category: { id: 1, name: "Сериал" },
    status: { id: 1, name: "Вышел" },
  },
  {
    id: 6694,
    title_ru: "Милый дом Чи 2",
    image: P("xI2in2hQyP9y0KW79QxBUuLxIb0Cjw"),
    grade: 4.66,
    year: "2009",
    episodes_total: 105,
    episodes_released: 105,
  },
  {
    id: 20001,
    title_ru: "Дождь и ты",
    image: P("YhmyFcnebS1kSHsDkg7JaRSy0JJOyW"),
    grade: 4.63,
    year: "2025",
    episodes_total: 12,
    episodes_released: 12,
  },
  {
    id: 12200,
    title_ru: "Я не могу поймать кота",
    image: P("b5eed5fc-c7a8-4c7c-849a-a84860a12cf8"),
    grade: 4.07,
    year: "2015",
    episodes_total: 12,
    episodes_released: 12,
  },
  {
    id: 20061,
    title_ru: "Грибной щенок",
    image: P("bhCs61oA4XBS7G5TX2IKXjlG1RtggK"),
    grade: 4.04,
    year: "2024",
    episodes_total: 12,
    episodes_released: 12,
  },
];

function demoHome(): Home {
  return {
    hero: demo[0],
    rails: [
      { title: "Сейчас выходит", items: demo.slice(0, 6) },
      { title: "Популярное", items: [...demo].reverse() },
      { title: "С высоким рейтингом", items: demo.slice(1, 6) },
      { title: "Фильмы", items: demo.slice(2, 6) },
      { title: "OVA и спешлы", items: demo.slice(3, 6) },
      { title: "Завершённые", items: demo.slice(0, 5) },
    ],
  };
}

export async function apiHome(): Promise<Home> {
  if (!inTauri) return demoHome();
  return invokeT<Home>("api_home");
}

export async function apiRelease(id: number): Promise<Release> {
  if (!inTauri) return demo.find((r) => r.id === id) ?? demo[0];
  return invokeT<Release>("api_release", { id });
}

export async function apiRandom(): Promise<Release> {
  if (!inTauri) return demo[0];
  return invokeT<Release>("api_random");
}

export interface FilterOpts {
  statusId?: number | null;
  categoryId?: number | null;
  sort?: number | null;
  genres?: string[];
  startYear?: number | null;
  endYear?: number | null;
}

export async function apiFilter(page: number, o: FilterOpts = {}): Promise<Release[]> {
  if (!inTauri) return demo.concat(demo.slice(0, 3));
  return invokeT<Release[]>("api_filter", {
    page,
    statusId: o.statusId ?? null,
    categoryId: o.categoryId ?? null,
    sort: o.sort ?? null,
    genres: o.genres ?? null,
    startYear: o.startYear ?? null,
    endYear: o.endYear ?? null,
  });
}

export async function apiSchedule(): Promise<DayRail[]> {
  if (!inTauri) {
    const days = ["Понедельник", "Вторник", "Среда", "Четверг", "Пятница", "Суббота", "Воскресенье"];
    return days.map((day) => ({ day, items: demo.slice(0, 4) }));
  }
  return invokeT<DayRail[]>("api_schedule");
}

export async function apiBanner(genre: string): Promise<Banner> {
  if (!inTauri) return { genre, release: demo[0] };
  return invokeT<Banner>("api_banner", { genre });
}

export async function apiEpisodeTypes(releaseId: number): Promise<EpisodeType[]> {
  if (!inTauri)
    return [
      { id: 1, name: "AniDUB", workers: "Ancord", episodes_count: 104 },
      { id: 24, name: "Субтитры", is_sub: true, episodes_count: 104 },
    ];
  return invokeT<EpisodeType[]>("api_episode_types", { releaseId });
}

export async function apiEpisodeSources(releaseId: number, typeId: number): Promise<EpisodeSource[]> {
  if (!inTauri) return [{ id: 8, name: "Kodik", episodes_count: 104, type: { id: typeId, name: "AniDUB" } }];
  return invokeT<EpisodeSource[]>("api_episode_sources", { releaseId, typeId });
}

export async function apiEpisodes(releaseId: number, typeId: number, sourceId: number): Promise<Episode[]> {
  if (!inTauri)
    return Array.from({ length: 12 }, (_, i) => ({
      releaseId,
      sourceId,
      position: i + 1,
      name: `${i + 1} серия`,
      url: "",
      iframe: true,
    }));
  return invokeT<Episode[]>("api_episodes", { releaseId, typeId, sourceId });
}

export async function apiPlayerMap(releaseId: number): Promise<PlayerEntry[]> {
  if (!inTauri)
    return [
      { typeId: 1, typeName: "AniDUB", workers: "Ancord", sourceId: 8, sourceName: "Kodik", episodesCount: 12 },
      { typeId: 24, typeName: "Субтитры", isSub: true, sourceId: 8, sourceName: "Kodik", episodesCount: 12 },
    ];
  return invokeT<PlayerEntry[]>("api_player_map", { releaseId });
}

export async function apiHdShots(original: string, ru: string): Promise<string[]> {
  if (!inTauri) return [];
  return invokeT<string[]>("api_hd_shots", { original, ru });
}

/** Резолв Kodik → прямой HLS/MP4 (через наш прокси) + скип-марки */
export async function apiKodikResolve(url: string): Promise<KodikResolved> {
  return invokeT<KodikResolved>("api_kodik_resolve", { url });
}

/** Отметить серию просмотренной (нужен токен) */
export async function apiMarkWatched(releaseId: number, typeId: number, sourceId: number, position: number): Promise<boolean> {
  try {
    const res = await apiRawGet(`episode/watch/${releaseId}/${typeId}/${sourceId}/${position}`);
    return res?.code === 0;
  } catch {
    return false;
  }
}

export async function apiAniboomFind(original: string, ru: string): Promise<AniboomFind> {
  if (!inTauri) return { animego_id: "0", slug: "demo", title: original };
  return invokeT<AniboomFind>("api_aniboom_find", { original, ru });
}

export async function apiAniboomVoices(animegoId: string, episode: number): Promise<AniboomVoice[]> {
  if (!inTauri) return [{ translation: "16", name: "AniLibria.TV", embed_url: "" }];
  return invokeT<AniboomVoice[]>("api_aniboom_voices", { animegoId, episode });
}

/** animego id, уже проверенный для этого релиза (из 4K-кэша) */
export async function apiAniboomByRelease(releaseId: number): Promise<string | null> {
  if (!inTauri) return null;
  return invokeT<string | null>("api_aniboom_by_release", { releaseId });
}

export async function apiAniboomStream(embedUrl: string): Promise<AniboomStream> {
  if (!inTauri) return { hls_url: "", dash_url: null, poster: null, quality: null, duration: null };
  return invokeT<AniboomStream>("api_aniboom_stream", { embedUrl });
}

export interface SignInResult {
  code: number;
  profile?: { login?: string; id?: number; avatar?: string | null } | null;
  profileToken?: { token?: string } | null;
}

export async function apiSignIn(login: string, password: string): Promise<SignInResult> {
  if (!inTauri) return { code: 0, profile: { login: "demo", id: 1 } };
  return invokeT<SignInResult>("api_sign_in", { login, password });
}

/** вход по токену соцсети: vk | google | telegram | yandex */
export async function apiOauthSignIn(provider: string, token: string): Promise<SignInResult> {
  if (!inTauri) throw new Error("только в приложении");
  return invokeT<SignInResult>("api_oauth_sign_in", { provider, token });
}

/** открыть окно входа VK (токен придёт событием oauth-vk) */
export async function apiOauthVk(): Promise<void> {
  if (!inTauri) throw new Error("только в приложении");
  return invokeT<void>("api_oauth_vk");
}

/** открыть Google OAuth (id_token придёт событием oauth-google) */
export async function apiOauthGoogle(): Promise<void> {
  if (!inTauri) throw new Error("только в приложении");
  return invokeT<void>("api_oauth_google");
}

export async function apiSignOut(): Promise<void> {
  if (!inTauri) return;
  return invokeT<void>("api_sign_out");
}

export async function apiAuthStatus(): Promise<boolean> {
  if (!inTauri) return false;
  return invokeT<boolean>("api_auth_status");
}

export type HappStatus = {
  installed: boolean;
  path?: string | null;
  protocol?: boolean;
  downloadUrl?: string;
};

/** установлен ли Happ и открыт ли happ:// */
export async function apiHappStatus(): Promise<HappStatus> {
  if (!inTauri) return { installed: false };
  return invokeT<HappStatus>("api_happ_status");
}

/** открыть Happ (или сайт загрузки, если не установлен) */
export async function apiOpenHapp(): Promise<"app" | "protocol" | "web"> {
  if (!inTauri) return "web";
  return invokeT<"app" | "protocol" | "web">("api_open_happ");
}

/** скачать установщик Happ и запустить его */
export async function apiHappInstall(): Promise<string> {
  if (!inTauri) throw new Error("только в приложении");
  return invokeT<string>("api_happ_install");
}

/** применить прокси только к запросам API Anixart (null — напрямую) */
export async function apiVpnApply(url: string | null): Promise<void> {
  if (!inTauri) return;
  return invokeT<void>("api_vpn_apply", { url });
}

export type VpnPing = { ms: number; status: number; mirror?: string };
export type PingMode = "get" | "head" | "tcp" | "icmp";

/** пинг через прокси (или напрямую) до зеркала API */
export async function apiVpnPing(
  url: string | null,
  opts: { target?: string; mode?: PingMode; host?: string; port?: number } = {}
): Promise<VpnPing> {
  if (!inTauri) return { ms: 0, status: 0 };
  return invokeT<VpnPing>("api_vpn_ping", {
    url,
    target: opts.target ?? null,
    mode: opts.mode ?? null,
    host: opts.host ?? null,
    port: opts.port ?? null,
  });
}

export async function apiVpnMirrors(): Promise<string[]> {
  if (!inTauri) return [];
  return invokeT<string[]>("api_vpn_mirrors");
}

/** база локального прокси картинок */
export async function apiImageBase(): Promise<string> {
  if (!inTauri) return "";
  return invokeT<string>("api_image_base");
}

export type SubServer = {
  id: string;
  name: string;
  uri: string;
  host: string;
  port: number;
  protocol: string;
};

/** загрузить подписку и распарсить VLESS-серверы */
export async function apiVpnSub(url: string): Promise<SubServer[]> {
  if (!inTauri) return [];
  return invokeT<SubServer[]>("api_vpn_sub", { url });
}

export async function apiXrayStatus(): Promise<{ installed: boolean; path?: string }> {
  if (!inTauri) return { installed: false };
  return invokeT<{ installed: boolean; path?: string }>("api_xray_status");
}

export async function apiXrayInstall(): Promise<string> {
  if (!inTauri) throw new Error("только в приложении");
  return invokeT<string>("api_xray_install");
}

/** запустить Xray с VLESS-профилем и направить в него только API */
export async function apiVpnStart(
  uri: string,
  insecure = false
): Promise<{ port: number; proxy: string }> {
  if (!inTauri) throw new Error("только в приложении");
  return invokeT<{ port: number; proxy: string }>("api_vpn_start", { uri, insecure });
}

/** запустить готовый JSON-конфиг Xray (inbound SOCKS подставляется сам) */
export async function apiVpnStartJson(
  config: string
): Promise<{ port: number; proxy: string }> {
  if (!inTauri) throw new Error("только в приложении");
  return invokeT<{ port: number; proxy: string }>("api_vpn_start_json", { config });
}

export async function apiVpnStop(): Promise<void> {
  if (!inTauri) return;
  return invokeT<void>("api_vpn_stop");
}

export async function apiSetAdblock(on: boolean): Promise<void> {
  if (!inTauri) return;
  return invokeT<void>("api_set_adblock", { enabled: on });
}

/* ── система ── */

export async function apiAutostartGet(): Promise<boolean> {
  if (!inTauri) return false;
  return invokeT<boolean>("api_autostart_get");
}

export async function apiAutostartSet(enabled: boolean): Promise<void> {
  if (!inTauri) return;
  return invokeT<void>("api_autostart_set", { enabled });
}

export async function apiCloseToTray(): Promise<boolean> {
  if (!inTauri) return false;
  return invokeT<boolean>("api_close_to_tray");
}

export async function apiSetCloseToTray(enabled: boolean): Promise<void> {
  if (!inTauri) return;
  return invokeT<void>("api_set_close_to_tray", { enabled });
}

/* ── внешний плеер ── */

export interface ExternalPlayer {
  id: string;
  label: string;
  path: string;
}

export async function apiExternalPlayers(): Promise<ExternalPlayer[]> {
  if (!inTauri) return [];
  return invokeT<ExternalPlayer[]>("api_external_players");
}

export async function apiExternalOpen(o: {
  player: string;
  url: string;
  start?: number;
  referer?: string;
  userAgent?: string;
}): Promise<void> {
  if (!inTauri) throw new Error("только в приложении");
  return invokeT<void>("api_external_open", {
    player: o.player,
    url: o.url,
    start: o.start ?? null,
    referer: o.referer ?? null,
    userAgent: o.userAgent ?? null,
  });
}

/* ── Discord Rich Presence ── */

export interface DiscordPresence {
  title: string;
  episode: string;
  position: number;
  duration: number;
  poster?: string | null;
  paused: boolean;
  url?: string | null;
}

export async function apiDiscordSet(payload: DiscordPresence): Promise<void> {
  if (!inTauri) return;
  return invokeT<void>("api_discord_set", { payload });
}

export async function apiDiscordClear(): Promise<void> {
  if (!inTauri) return;
  return invokeT<void>("api_discord_clear");
}

export async function apiDiscordBrowsing(page: string): Promise<void> {
  if (!inTauri) return;
  return invokeT<void>("api_discord_browsing", { page });
}

export async function apiDiscordStatus(): Promise<boolean> {
  if (!inTauri) return false;
  return invokeT<boolean>("api_discord_status");
}

export async function apiDiscordEnabled(enabled: boolean): Promise<void> {
  if (!inTauri) return;
  return invokeT<void>("api_discord_enabled", { enabled });
}

/* ── обновления ── */

export async function apiUpdateCheck(): Promise<string | null> {
  if (!inTauri) return null;
  return invokeT<string | null>("api_update_check");
}

export async function apiUpdateInstall(): Promise<void> {
  if (!inTauri) return;
  return invokeT<void>("api_update_install");
}

export async function apiTakeDeeplink(): Promise<string | null> {
  if (!inTauri) return null;
  return invokeT<string | null>("api_take_deeplink");
}

/** Безопасный GET-прокси к API (allowlist в Rust) */
export async function apiRawGet(path: string): Promise<any> {
  if (!inTauri) return { code: 0, content: [] };
  return invokeT<any>("api_raw_get", { path });
}

/** POST профиля (JSON) — статус, приватность, соцсети */
export async function apiProfilePost(path: string, body?: unknown): Promise<any> {
  if (!inTauri) return { code: 0 };
  return invokeT<any>("api_profile_post", { path, body: body ?? null });
}

/** POST профиля (form-urlencoded) — email, пароль, удаление */
export async function apiProfileForm(path: string, form: Record<string, string>): Promise<any> {
  if (!inTauri) return { code: 0 };
  return invokeT<any>("api_profile_form", { path, form });
}

/** загрузка аватара (multipart, поле image) */
export async function apiProfileAvatar(data: string, filename: string): Promise<any> {
  if (!inTauri) return { code: 0 };
  return invokeT<any>("api_profile_avatar", { data, filename });
}

/** Страница списка пользователя: status 1=смотрю 2=в планах 3=просмотрено 4=отложено 5=брошено */
export async function apiListPage(profileId: number, status: number, page: number): Promise<Release[]> {
  const res = await apiRawGet(`profile/list/all/${profileId}/${status}/${page}`);
  if (res?.code !== 0) return [];
  return (res.content ?? []) as Release[];
}

/** История просмотров (нужен токен) */
export async function apiHistory(page: number): Promise<Release[]> {
  const res = await apiRawGet(`history/${page}`);
  if (res?.code !== 0) return [];
  return (res.content ?? []) as Release[];
}

/** Избранное (нужен токен) */
export async function apiFavorites(page: number): Promise<Release[]> {
  const res = await apiRawGet(`favorite/all/${page}`);
  if (res?.code !== 0) return [];
  return (res.content ?? []) as Release[];
}

/** Счётчик уведомлений (нужен токен) */
export async function apiNotificationCount(): Promise<number> {
  try {
    const res = await apiRawGet("notification/count");
    const n = res?.count ?? res?.total ?? 0;
    return Number(n) || 0;
  } catch {
    return 0;
  }
}

/** Хаб «Обзор» Anixart 11 — все блоки одним запросом */
export async function apiDiscoverHub(): Promise<any> {
  return apiRawGet("discover/hub");
}

/** Категория 4K: тайтлы, у которых резолв серии отдаёт ≥1080p */
export async function apiUhdList(): Promise<Release[]> {
  if (!inTauri) return demo.slice(0, 6);
  const raw = await invokeT<any[]>("api_uhd_list");
  return raw
    .filter((x) => x && x.id)
    .map((x) => ({
      id: x.id,
      title_ru: x.title || null,
      image: x.image || null,
      poster: null,
      grade: x.grade ?? null,
      year: x.year || null,
      genres: x.qualities || null,
      episodes_total: null,
      episodes_released: null,
      is_adult: false,
    })) as unknown as Release[];
}

/** Страница каталога Anixart: только тайтлы, найденные в индексе AniBoom. */
export async function apiUhdMore(page: number): Promise<Release[]> {
  if (!inTauri) return [];
  const raw = await invokeT<any[]>("api_uhd_more", { page });
  return raw
    .filter((x) => x && x.id)
    .map((x) => ({
      id: x.id,
      title_ru: x.title || null,
      image: x.image || null,
      poster: null,
      grade: x.grade ?? null,
      year: x.year || null,
      genres: x.qualities || null,
      episodes_total: null,
      episodes_released: null,
      is_adult: false,
    })) as unknown as Release[];
}

export interface DownloadJob {
  id: number;
  releaseId: number;
  releaseTitle: string;
  episodeName: string;
  position: number;
  quality: number;
  status:
    | { status: "queued" }
    | { status: "running"; done: number; total: number; label: string }
    | { status: "done"; path: string; size: number }
    | { status: "failed"; message: string }
    | { status: "canceled" };
}

export async function apiDlStart(o: {
  releaseId: number;
  releaseTitle: string;
  episodeName: string;
  position: number;
  url: string;
  iframe: boolean;
  provider?: "kodik" | "aniboom" | "direct";
}): Promise<number> {
  if (!inTauri) return 0;
  return invokeT<number>("api_dl_start", o);
}

export async function apiDlList(): Promise<DownloadJob[]> {
  if (!inTauri) return [];
  return invokeT<DownloadJob[]>("api_dl_list");
}

export async function apiDlCancel(id: number): Promise<void> {
  if (!inTauri) return;
  return invokeT<void>("api_dl_cancel", { id });
}

export async function apiDlRemove(id: number, deleteFiles: boolean): Promise<void> {
  if (!inTauri) return;
  return invokeT<void>("api_dl_remove", { id, deleteFiles });
}

export async function apiDlOffline(id: number): Promise<{ url: string; path: string }> {
  if (!inTauri) return { url: "", path: "" };
  return invokeT<{ url: string; path: string }>("api_dl_offline", { id });
}

export async function apiDlDir(): Promise<string> {
  if (!inTauri) return "";
  return invokeT<string>("api_dl_dir");
}

export async function apiDlOpen(id: number): Promise<void> {
  if (!inTauri) return;
  return invokeT<void>("api_dl_open", { id });
}
