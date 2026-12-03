export interface Settings {
  preset: string;
  adblock: boolean;
  accent: string;
  accent2: string;
  bg: string;
  bg2: string;
  bg3: string;
  text: string;
  text2: string;
  radius: number;
  blur: number;
  glass: number;
  cardWidth: number;
  heroHeight: number;
  fontScale: number;
  font: string;
  density: "compact" | "comfortable" | "spacious";
  bgImage: string;
  bgImageOpacity: number;
  showBgImage: boolean;
  showGradeBadges: boolean;
}

export const PRESETS: Record<string, Partial<Settings>> = {
  fuchsia: {
    accent: "#ff4ecd",
    accent2: "#8b5cf6",
    bg: "#08080c",
    bg2: "#111116",
    bg3: "#16161d",
    text: "#f2f2f5",
    text2: "#9a9aa6",
    radius: 14,
    blur: 18,
  },
  amoled: {
    accent: "#7c5cff",
    accent2: "#00d4ff",
    bg: "#000000",
    bg2: "#0a0a0a",
    bg3: "#121212",
    text: "#f5f5f5",
    text2: "#8a8a8a",
    radius: 12,
    blur: 24,
  },
  sakura: {
    accent: "#ff77a9",
    accent2: "#ff9ec3",
    bg: "#120b12",
    bg2: "#1a1119",
    bg3: "#241722",
    text: "#fbeef5",
    text2: "#b89aa8",
    radius: 18,
    blur: 22,
  },
  cyberpunk: {
    accent: "#00e5ff",
    accent2: "#f7df1e",
    bg: "#050510",
    bg2: "#0b0b1a",
    bg3: "#121228",
    text: "#e8f6ff",
    text2: "#7a8ba8",
    radius: 6,
    blur: 10,
  },
  mint: {
    accent: "#3ddc97",
    accent2: "#2bb5ff",
    bg: "#07100d",
    bg2: "#0d1815",
    bg3: "#132019",
    text: "#eafaf2",
    text2: "#8aa89b",
    radius: 16,
    blur: 16,
  },
  mono: {
    accent: "#ffffff",
    accent2: "#9a9aa6",
    bg: "#0a0a0a",
    bg2: "#121212",
    bg3: "#1a1a1a",
    text: "#f5f5f5",
    text2: "#8f8f8f",
    radius: 4,
    blur: 8,
  },
};

export const DEFAULTS: Settings = {
  preset: "fuchsia",
  adblock: true,
  accent: "#ff4ecd",
  accent2: "#8b5cf6",
  bg: "#08080c",
  bg2: "#111116",
  bg3: "#16161d",
  text: "#f2f2f5",
  text2: "#9a9aa6",
  radius: 14,
  blur: 18,
  glass: 0.6,
  cardWidth: 190,
  heroHeight: 520,
  fontScale: 1,
  font: 'system-ui, "Segoe UI Variable Display", "Segoe UI", Roboto, Arial, sans-serif',
  density: "comfortable",
  bgImage: "",
  bgImageOpacity: 0.2,
  showBgImage: false,
  showGradeBadges: true,
};

const KEY = "anix.settings.v1";

function load(): Settings {
  if (typeof localStorage !== "undefined") {
    try {
      const raw = localStorage.getItem(KEY);
      if (raw) {
        const parsed = JSON.parse(raw);
        if (parsed.preset === "yanima") parsed.preset = "fuchsia";
        return { ...DEFAULTS, ...parsed };
      }
    } catch {
      /* ignore */
    }
  }
  return { ...DEFAULTS };
}

function gapOf(d: Settings["density"]): string {
  return d === "compact" ? "10px" : d === "spacious" ? "20px" : "14px";
}

export function applyVars(v: Settings): void {
  const r = document.documentElement.style;
  r.setProperty("--accent", v.accent);
  r.setProperty("--accent-2", v.accent2);
  r.setProperty("--bg", v.bg);
  r.setProperty("--bg-2", v.bg2);
  r.setProperty("--bg-3", v.bg3);
  r.setProperty("--text", v.text);
  r.setProperty("--text-2", v.text2);
  r.setProperty("--radius", `${v.radius}px`);
  r.setProperty("--radius-lg", `${v.radius + 8}px`);
  r.setProperty("--blur-px", `${v.blur}px`);
  r.setProperty("--glass", String(v.glass));
  r.setProperty("--card-w", `${v.cardWidth}px`);
  r.setProperty("--hero-h", `${v.heroHeight}px`);
  r.setProperty("--font-scale", String(v.fontScale));
  r.setProperty("--font", v.font);
  r.setProperty("--gap", gapOf(v.density));
  r.setProperty("--bg-image", v.showBgImage && v.bgImage ? `url("${v.bgImage}")` : "none");
  r.setProperty("--bg-image-opacity", String(v.bgImageOpacity));
}

function persist(v: Settings): void {
  try {
    localStorage.setItem(KEY, JSON.stringify(v));
  } catch {
    /* ignore */
  }
}

export const PRESET_LABELS: Record<string, string> = {
  fuchsia: "Фуксия",
  amoled: "АМОЛЕД",
  sakura: "Сакура",
  cyberpunk: "Киберпанк",
  mint: "Мята",
  mono: "Моно",
};

class SettingsStore {
  value = $state<Settings>(load());

  patch(p: Partial<Settings>): void {
    this.value = { ...this.value, ...p };
    applyVars(this.value);
    persist(this.value);
  }

  applyPreset(name: string): void {
    const p = PRESETS[name];
    if (!p) return;
    this.patch({ ...p, preset: name });
  }

  reset(): void {
    this.patch({ ...DEFAULTS });
  }

  apply(): void {
    applyVars(this.value);
    persist(this.value);
  }

  exportJson(): string {
    return JSON.stringify(this.value, null, 2);
  }

  importJson(raw: string): boolean {
    try {
      const parsed = JSON.parse(raw);
      if (parsed && typeof parsed === "object") {
        this.patch(parsed as Partial<Settings>);
        return true;
      }
    } catch {
      /* ignore */
    }
    return false;
  }
}

export const settings = new SettingsStore();
