/** Виртуальный surround + EQ (порт контроллера AnixApp, компакт). */

export type SurroundMode =
  | "off"
  | "cinema"
  | "cinemaPlus"
  | "widener"
  | "superStereo"
  | "equalizer";

export const SURROUND_LABELS: Record<SurroundMode, string> = {
  off: "Выкл",
  cinema: "Кино (HRTF 5.1)",
  cinemaPlus: "Кино+ (HRTF 7.1)",
  widener: "Widener",
  superStereo: "SuperStereo",
  equalizer: "Эквалайзер",
};

export const EQ_BANDS: { id: string; hz: number; label: string }[] = [
  { id: "eq60", hz: 60, label: "60" },
  { id: "eq170", hz: 170, label: "170" },
  { id: "eq310", hz: 310, label: "310" },
  { id: "eq600", hz: 600, label: "600" },
  { id: "eq1k", hz: 1000, label: "1k" },
  { id: "eq3k", hz: 3000, label: "3k" },
  { id: "eq6k", hz: 6000, label: "6k" },
  { id: "eq12k", hz: 12000, label: "12k" },
  { id: "eq14k", hz: 14000, label: "14k" },
  { id: "eq16k", hz: 16000, label: "16k" },
];

export type EqGains = Record<string, number>;

export function defaultEq(): EqGains {
  const g: EqGains = {};
  for (const b of EQ_BANDS) g[b.id] = 0;
  return g;
}

/** Компактный HRIR-датасет (ITD/ILD Woodworth-ish) для binauralFIR. */
function makeStereoHrir(ctx: AudioContext, azDeg: number, elevDeg: number): AudioBuffer {
  const sr = ctx.sampleRate;
  const len = Math.ceil(sr * 0.008);
  const buf = ctx.createBuffer(2, len, sr);
  const L = buf.getChannelData(0);
  const R = buf.getChannelData(1);
  const itd = 0.00065 * Math.sin((Math.max(-90, Math.min(90, azDeg)) * Math.PI) / 180);
  const delayL = Math.max(0, Math.round(-itd * 0.5 * sr));
  const delayR = Math.max(0, Math.round(itd * 0.5 * sr));
  const ild = Math.min(0.85, Math.abs(azDeg) / 120);
  const lg = azDeg > 0 ? 1 - ild * 0.55 : 1;
  const rg = azDeg < 0 ? 1 - ild * 0.55 : 1;
  const elev = 1 - Math.min(0.35, Math.abs(elevDeg) / 180);
  for (let i = 0; i < 48; i++) {
    const env = Math.exp(-i / 10) * elev;
    const s = (Math.random() * 2 - 1) * 0.15 * env + (i === 0 ? 0.85 * elev : 0);
    const li = i + delayL;
    const ri = i + delayR;
    if (li < len) L[li] += s * lg;
    if (ri < len) R[ri] += s * rg;
  }
  return buf;
}

function hrirDataset(ctx: AudioContext) {
  const pts: { azimuth: number; elevation: number; distance: number; buffer: AudioBuffer }[] = [];
  for (const e of [-40, -20, 0, 20, 40]) {
    for (let a = -180; a <= 180; a += 15) {
      pts.push({ azimuth: a, elevation: e, distance: 1, buffer: makeStereoHrir(ctx, a, e) });
    }
  }
  return pts;
}

type Binaural = {
  input: AudioNode;
  connect: (n: AudioNode) => unknown;
  HRTFDataset: unknown;
  setPosition: (az: number, el: number, dist: number) => void;
};

async function ircamMatrix(
  ctx: AudioContext,
  source: AudioNode,
  layout: "5.1" | "7.1",
  out: AudioNode,
): Promise<{ nodes: AudioNode[]; dispose: () => void }> {
  const BinauralFIR = (await import("binauralfir")).default as any;
  const dataset = hrirDataset(ctx);
  const split = ctx.createChannelSplitter(2);
  source.connect(split);
  const L = ctx.createGain();
  const R = ctx.createGain();
  split.connect(L, 0);
  split.connect(R, 1);

  const c = ctx.createGain();
  c.gain.value = 0.707;
  L.connect(c);
  R.connect(c);

  const sl = ctx.createGain();
  const sr = ctx.createGain();
  sl.gain.value = 0.7;
  sr.gain.value = 0.7;
  const lToSl = ctx.createGain();
  const rToSl = ctx.createGain();
  const rToSr = ctx.createGain();
  const lToSr = ctx.createGain();
  lToSl.gain.value = 1;
  rToSl.gain.value = -0.5;
  rToSr.gain.value = 1;
  lToSr.gain.value = -0.5;
  L.connect(lToSl);
  R.connect(rToSl);
  lToSl.connect(sl);
  rToSl.connect(sl);
  R.connect(rToSr);
  L.connect(lToSr);
  rToSr.connect(sr);
  lToSr.connect(sr);

  const lfeLp = ctx.createBiquadFilter();
  lfeLp.type = "lowpass";
  lfeLp.frequency.value = 120;
  const lfe = ctx.createGain();
  lfe.gain.value = 0.5;
  c.connect(lfeLp);
  lfeLp.connect(lfe);

  type Sp = { node: AudioNode; az: number; el: number; g: number };
  const speakers: Sp[] = [
    { node: L, az: -30, el: 0, g: 1 },
    { node: R, az: 30, el: 0, g: 1 },
    { node: c, az: 0, el: 0, g: 0.85 },
    { node: lfe, az: 0, el: -35, g: 0.65 },
    { node: sl, az: -110, el: 0, g: 0.75 },
    { node: sr, az: 110, el: 0, g: 0.75 },
  ];

  if (layout === "7.1") {
    const bl = ctx.createGain();
    const br = ctx.createGain();
    bl.gain.value = 0.55;
    br.gain.value = 0.55;
    const lToBl = ctx.createGain();
    const rToBl = ctx.createGain();
    const rToBr = ctx.createGain();
    const lToBr = ctx.createGain();
    lToBl.gain.value = 0.9;
    rToBl.gain.value = -0.35;
    rToBr.gain.value = 0.9;
    lToBr.gain.value = -0.35;
    L.connect(lToBl);
    R.connect(rToBl);
    lToBl.connect(bl);
    rToBl.connect(bl);
    R.connect(rToBr);
    L.connect(lToBr);
    rToBr.connect(br);
    lToBr.connect(br);
    speakers.push({ node: bl, az: -150, el: 0, g: 0.7 }, { node: br, az: 150, el: 0, g: 0.7 });
  }

  const master = ctx.createGain();
  master.gain.value = 0.55;
  master.connect(out);

  const nodes: AudioNode[] = [split, L, R, c, sl, sr, lfeLp, lfe, master];
  for (const sp of speakers) {
    const fir = new BinauralFIR({ audioContext: ctx });
    fir.HRTFDataset = dataset;
    fir.setPosition(sp.az, sp.el, 1);
    const g = ctx.createGain();
    g.gain.value = sp.g;
    sp.node.connect(g);
    g.connect(fir.input);
    fir.connect(master);
    nodes.push(g, fir as unknown as AudioNode);
  }
  return {
    nodes,
    dispose: () => {
      for (const n of nodes) {
        try { n.disconnect(); } catch { /* ignore */ }
      }
    },
  };
}

export class Surround {
  private ctx: AudioContext | null = null;
  private source: MediaElementAudioSourceNode | null = null;
  private outGain: GainNode | null = null;
  private video: HTMLVideoElement | null = null;
  private mode: SurroundMode = "off";
  private eqGains: EqGains = defaultEq();
  private eqFilters: BiquadFilterNode[] = [];
  private gen = 0;
  private nodes: AudioNode[] = [];
  private libDispose: (() => void) | null = null;

  get activeMode(): SurroundMode {
    return this.mode;
  }

  /** MediaElementSource перехватывает громкость элемента — громкость теперь тут. */
  setVolume(v01: number): void {
    if (this.outGain) this.outGain.gain.value = v01;
  }

  attach(video: HTMLVideoElement): void {
    if (this.video === video && this.source) return;
    this.dispose();
    this.video = video;
    try {
      this.ctx = new AudioContext();
      this.outGain = this.ctx.createGain();
      this.outGain.connect(this.ctx.destination);
      this.source = this.ctx.createMediaElementSource(video);
    } catch (e) {
      console.warn("[surround] init failed", e);
      this.ctx = null;
      this.source = null;
      return;
    }
    this.source.connect(this.outGain);
    void this.rebuild();
  }

  async setMode(mode: SurroundMode): Promise<void> {
    this.mode = mode;
    await this.rebuild();
  }

  async setEq(gains: EqGains): Promise<void> {
    this.eqGains = { ...this.eqGains, ...gains };
    if (this.mode !== "equalizer") return;
    for (let i = 0; i < EQ_BANDS.length; i++) {
      const f = this.eqFilters[i];
      if (f) f.gain.value = this.eqGains[EQ_BANDS[i].id] ?? 0;
    }
  }

  dispose(): void {
    this.gen++;
    this.libDispose?.();
    this.libDispose = null;
    for (const n of this.nodes) {
      try { n.disconnect(); } catch { /* ignore */ }
    }
    this.nodes = [];
    this.eqFilters = [];
    if (this.source) {
      try { this.source.disconnect(); } catch { /* ignore */ }
      this.source = null;
    }
    if (this.ctx) {
      try { this.ctx.close(); } catch { /* ignore */ }
      this.ctx = null;
    }
    this.video = null;
    this.outGain = null;
  }

  private async rebuild(): Promise<void> {
    if (!this.ctx || !this.source) return;
    const myGen = ++this.gen;
    this.libDispose?.();
    this.libDispose = null;
    for (const n of this.nodes) {
      try { n.disconnect(); } catch { /* ignore */ }
    }
    this.nodes = [];
    this.eqFilters = [];
    try { this.source.disconnect(); } catch { /* ignore */ }

    const out = this.outGain!;
    const ctx = this.ctx;
    const src = this.source;

    if (this.mode === "off") {
      src.connect(out);
      return;
    }

    if (this.mode === "cinema" || this.mode === "cinemaPlus") {
      try {
        const { nodes, dispose } = await ircamMatrix(ctx, src, this.mode === "cinemaPlus" ? "7.1" : "5.1", out);
        if (myGen !== this.gen) {
          dispose();
          return;
        }
        this.nodes = nodes;
        this.libDispose = dispose;
        return;
      } catch (e) {
        console.warn("[surround] ircam failed → widener", e);
        this.mode = "widener";
      }
    }

    if (this.mode === "widener" || this.mode === "superStereo") {
      // mid/side widening (+ небольшой Haas для глубины)
      const split = ctx.createChannelSplitter(2);
      src.connect(split);
      const mid = ctx.createGain();
      const side = ctx.createGain();
      mid.gain.value = this.mode === "superStereo" ? 0.85 : 1;
      side.gain.value = this.mode === "superStereo" ? 1.85 : 1.6;
      const lToM = ctx.createGain(); const rToM = ctx.createGain();
      const lToS = ctx.createGain(); const rToS = ctx.createGain();
      lToM.gain.value = 0.5; rToM.gain.value = 0.5;
      lToS.gain.value = 0.5; rToS.gain.value = -0.5;
      split.connect(lToM, 0);
      split.connect(rToM, 1);
      split.connect(lToS, 0);
      split.connect(rToS, 1);
      lToM.connect(mid); rToM.connect(mid);
      lToS.connect(side); rToS.connect(side);
      const merge = ctx.createChannelMerger(2);
      const sL = ctx.createGain(); const sR = ctx.createGain();
      sL.gain.value = 1; sR.gain.value = -1;
      mid.connect(merge, 0, 0); side.connect(sL, 0, 0);
      mid.connect(merge, 0, 1); side.connect(sR, 0, 1);
      const master = ctx.createGain();
      master.gain.value = 0.9;
      merge.connect(master);
      master.connect(out);
      this.nodes = [split, mid, side, lToM, rToM, lToS, rToS, merge, sL, sR, master];
      return;
    }

    if (this.mode === "equalizer") {
      let prev: AudioNode = src;
      for (const band of EQ_BANDS) {
        const f = ctx.createBiquadFilter();
        f.type = "peaking";
        f.frequency.value = band.hz;
        f.Q.value = 1.1;
        f.gain.value = this.eqGains[band.id] ?? 0;
        prev.connect(f);
        prev = f;
        this.eqFilters.push(f);
      }
      prev.connect(out);
      this.nodes = [...this.eqFilters];
    }
  }
}
