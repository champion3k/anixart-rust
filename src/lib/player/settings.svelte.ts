/** Плеер: хоткеи и настройки (localStorage). Референс AnixApp player-hotkeys. */

export type PlayerHotkey =
  | "playPause"
  | "seekBack"
  | "seekForward"
  | "rewind"
  | "volumeUp"
  | "volumeDown"
  | "mute"
  | "fullscreen"
  | "alwaysOnTop"
  | "next"
  | "stats";

export const HOTKEY_DEFAULTS: Record<PlayerHotkey, string> = {
  playPause: "Space",
  seekBack: "ArrowLeft",
  seekForward: "ArrowRight",
  rewind: "KeyX",
  volumeUp: "ArrowUp",
  volumeDown: "ArrowDown",
  mute: "KeyM",
  fullscreen: "KeyF",
  alwaysOnTop: "KeyP",
  next: "KeyN",
  stats: "F3",
};

export const HOTKEY_ITEMS: [PlayerHotkey, string][] = [
  ["playPause", "Пауза / воспроизведение"],
  ["seekBack", "Перемотка назад"],
  ["seekForward", "Перемотка вперёд"],
  ["rewind", "Пропуск на заданное время"],
  ["volumeUp", "Громче"],
  ["volumeDown", "Тише"],
  ["mute", "Без звука"],
  ["fullscreen", "Полный экран"],
  ["alwaysOnTop", "Поверх всех окон"],
  ["next", "Следующая серия"],
  ["stats", "Статистика плеера"],
];

const KEY_NAMES: Record<string, string> = {
  Space: "Пробел",
  ArrowLeft: "←",
  ArrowRight: "→",
  ArrowUp: "↑",
  ArrowDown: "↓",
  Escape: "Esc",
  Enter: "Enter",
  Backspace: "Backspace",
  Tab: "Tab",
  ShiftLeft: "Shift",
  ControlLeft: "Ctrl",
  AltLeft: "Alt",
};

export function keyLabel(code: string): string {
  if (!code) return "—";
  if (KEY_NAMES[code]) return KEY_NAMES[code];
  if (code.startsWith("Key")) return code.slice(3);
  if (code.startsWith("Digit")) return code.slice(5);
  if (code.startsWith("Numpad")) return `Num ${code.slice(6)}`;
  return code;
}

export interface PlayerSettings {
  volume: number;
  muted: boolean;
  rate: number;
  seekSeconds: number;
  rewindSeconds: number;
  autoNext: boolean;
  preferNative: boolean; // Kodik через наш плеер, а не их iframe
  a4k: A4kType;
  a4kRes: A4kTarget;
  a4kIntensity: A4kIntensity;
  externalPlayer: string;
  fit: "contain" | "cover";
  surround: SurroundMode;
  eq: Record<string, number>;
  stats: boolean;
  wheelSpeed: boolean;
  discordRpc: boolean;
  keys: Record<PlayerHotkey, string>;
}

import type { A4kIntensity, A4kTarget, A4kType } from "./anime4k";
import type { SurroundMode } from "./surround";

export const DEFAULTS: PlayerSettings = {
  volume: 100,
  muted: false,
  rate: 1,
  seekSeconds: 10,
  rewindSeconds: 85,
  autoNext: true,
  preferNative: true,
  a4k: "off",
  a4kRes: "1080",
  a4kIntensity: "optimal",
  externalPlayer: "",
  fit: "contain",
  surround: "off",
  eq: {},
  stats: false,
  wheelSpeed: true,
  discordRpc: true,
  keys: { ...HOTKEY_DEFAULTS },
};

const KEY = "anix.player.v1";

export function load(): PlayerSettings {
  try {
    const raw = localStorage.getItem(KEY);
    if (raw) {
      const saved = JSON.parse(raw) as Partial<PlayerSettings>;
      return {
        ...DEFAULTS,
        ...saved,
        rate: 1,
        keys: { ...HOTKEY_DEFAULTS, ...(saved.keys ?? {}) },
      };
    }
  } catch {
    /* ignore */
  }
  return { ...DEFAULTS };
}

export function save(s: PlayerSettings): void {
  try {
    localStorage.setItem(KEY, JSON.stringify(s));
  } catch {
    /* ignore */
  }
}

export function clampRate(r: number): number {
  const stepped = Math.round(r / 0.05) * 0.05;
  return Math.min(4, Math.max(0.25, Math.round(stepped * 100) / 100));
}

export function fmtRate(r: number): string {
  const n = clampRate(r);
  return Number.isInteger(n) ? `${n}×` : `${n.toFixed(2).replace(/(\.\d)0$/, "$1")}×`;
}

export function fmtTime(t: number): string {
  if (!Number.isFinite(t) || t < 0) t = 0;
  const h = Math.floor(t / 3600);
  const m = Math.floor((t % 3600) / 60);
  const s = Math.floor(t % 60);
  const mm = h > 0 ? String(m).padStart(2, "0") : String(m);
  return `${h > 0 ? `${h}:` : ""}${mm}:${String(s).padStart(2, "0")}`;
}

/** Таймкод продолжения: ключ → секунды */
export interface TcEntry {
  sec: number;
  dur: number;
  updatedAt: number;
}

const TC_KEY = "anix.tc.v1";

export function tcLoad(): Record<string, TcEntry> {
  try {
    return JSON.parse(localStorage.getItem(TC_KEY) ?? "{}") ?? {};
  } catch {
    return {};
  }
}

export function tcGet(key: string): TcEntry | null {
  return tcLoad()[key] ?? null;
}

export function tcSave(key: string, sec: number, dur: number): void {
  if (!Number.isFinite(sec) || sec < 3) return;
  const all = tcLoad();
  all[key] = { sec, dur, updatedAt: Date.now() };
  try {
    localStorage.setItem(TC_KEY, JSON.stringify(all));
  } catch {
    /* ignore */
  }
}

export function tcClear(key: string): void {
  const all = tcLoad();
  delete all[key];
  try {
    localStorage.setItem(TC_KEY, JSON.stringify(all));
  } catch {
    /* ignore */
  }
}
