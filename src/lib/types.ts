import { img } from "./images";

export interface Named {
  id: number;
  name?: string | null;
}

export interface Release {
  id: number;
  title_ru?: string | null;
  title_original?: string | null;
  title_alt?: string | null;
  image?: string | null;
  poster?: string | null;
  poster_animation?: string | null;
  grade?: number;
  year?: string | null;
  genres?: string | null;
  description?: string | null;
  episodes_total?: number;
  episodes_released?: number;
  is_adult?: boolean;
  age_rating?: number;
  rating?: number;
  favorites_count?: number;
  vote_count?: number;
  comments_count?: number;
  duration?: number;
  release_date?: string | null;
  category?: Named | null;
  status?: Named | null;
  screenshots?: string[];
  screenshot_images?: string[];
  screenshot_animations?: (string | null)[];
  is_play_disabled?: boolean;
  last_view_timestamp?: number;
  your_vote?: number;
}

export interface Rail {
  title: string;
  items: Release[];
}

export interface Home {
  hero: Release | null;
  rails: Rail[];
}

export interface DayRail {
  day: string;
  items: Release[];
}

export function posterUrl(r: Release): string {
  const raw = r.image
    ? r.image
    : r.poster && r.poster.startsWith("http")
      ? r.poster
      : r.poster
        ? `https://s.anixmirai.com/posters/${r.poster}.jpg`
        : "";
  return img(raw);
}

export function screenshotUrls(r: Release): string[] {
  if (r.screenshot_images && r.screenshot_images.length) return r.screenshot_images;
  return (r.screenshots ?? []).map(
    (c) => `https://s.anixmirai.com/screenshots/${c}.jpg`
  );
}

/** gif/анимированные кадры, когда сервис их отдаёт (сейчас редко; fallback — статичные кадры) */
export function animationUrls(r: Release): (string | null)[] {
  return (r.screenshot_animations ?? []).map((a) =>
    a ? (a.startsWith("http") ? a : `https://s.anixmirai.com/screenshots/${a}`) : null
  );
}

export interface EpisodeType {
  id: number;
  name?: string | null;
  is_sub?: boolean;
  workers?: string | null;
  episodes_count?: number;
  icon?: string | null;
  pinned?: boolean;
  quality?: number;
}

export interface EpisodeSource {
  id: number;
  name?: string | null;
  episodes_count?: number;
  type?: Named | null;
}

export interface Episode {
  releaseId: number;
  sourceId: number;
  position: number;
  name?: string | null;
  url?: string | null;
  iframe?: boolean;
  quality?: number;
  is_filler?: boolean;
  is_watched?: boolean;
}

export interface PlayerEntry {
  typeId: number;
  typeName?: string | null;
  isSub?: boolean;
  workers?: string | null;
  sourceId: number;
  sourceName?: string | null;
  episodesCount?: number;
}

export interface AniboomFind {
  animego_id: string;
  slug: string;
  title: string;
}

export interface AniboomVoice {
  translation: string;
  name: string;
  embed_url: string;
}

export interface AniboomStream {
  hls_url: string;
  dash_url?: string | null;
  poster?: string | null;
  quality?: number | null;
  duration?: number | null;
}

export interface SkipRange {
  start: number;
  end: number;
}

export interface SkipMarks {
  opening: SkipRange | null;
  ending: SkipRange | null;
}

export interface KodikResolved {
  hlsUrl?: string | null;
  mp4Url?: string | null;
  quality?: number;
  skip?: SkipMarks | null;
}

export interface Banner {
  genre: string;
  release: Release;
}

export function title(r: Release): string {
  return r.title_ru || r.title_original || r.title_alt || "Без названия";
}
