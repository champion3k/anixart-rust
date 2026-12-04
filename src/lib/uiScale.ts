/** Масштаб интерфейса: Ctrl + / Ctrl − / Ctrl 0 и ползунок в настройках. */
const KEY = "anix.uiScale";
export const UI_SCALE_MIN = 0.8;
export const UI_SCALE_MAX = 1.4;
export const UI_SCALE_STEP = 0.05;

export function clampScale(v: number): number {
  const stepped = Math.round(v / UI_SCALE_STEP) * UI_SCALE_STEP;
  return Math.min(UI_SCALE_MAX, Math.max(UI_SCALE_MIN, Math.round(stepped * 100) / 100));
}

export function getUiScale(): number {
  try {
    const raw = Number(localStorage.getItem(KEY));
    return Number.isFinite(raw) && raw > 0 ? clampScale(raw) : 1;
  } catch {
    return 1;
  }
}

export function applyUiScale(scale: number): number {
  const v = clampScale(scale);
  try {
    document.documentElement.style.setProperty("zoom", String(v));
    localStorage.setItem(KEY, String(v));
  } catch {
    /* ignore */
  }
  return v;
}

export function nudgeUiScale(delta: number): number {
  return applyUiScale(getUiScale() + delta);
}

export function resetUiScale(): number {
  return applyUiScale(1);
}
