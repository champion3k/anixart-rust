/** Anime4K WebGPU апскейл (порт контроллера AnixApp, упрощён). */
import {
  ModeA, ModeB, ModeC, ModeAA, ModeBB, ModeCA,
  render as anime4kRender,
} from "anime4k-webgpu";

export type A4kType = "off" | "sharp" | "balance" | "clean" | "sharpPlus" | "balancePlus" | "cleanPlus";
export type A4kTarget = "auto" | "1080" | "1440" | "2160";

const GPU_MAX_SIDE = 3840;

type Ctor = new (o: {
  device: GPUDevice;
  inputTexture: GPUTexture;
  nativeDimensions: { width: number; height: number };
  targetDimensions: { width: number; height: number };
}) => any;

const MODE_MAP: Record<string, Ctor> = {
  sharp: ModeA as never,
  balance: ModeB as never,
  clean: ModeC as never,
  sharpPlus: ModeAA as never,
  balancePlus: ModeBB as never,
  cleanPlus: ModeCA as never,
};

export function targetHeight(t: A4kTarget): number | null {
  if (t === "1080") return 1080;
  if (t === "1440") return 1440;
  if (t === "2160") return 2160;
  return null;
}

function clampBuffer(w: number, h: number, aspect: number): { bufferW: number; bufferH: number } {
  if (w <= GPU_MAX_SIDE && h <= GPU_MAX_SIDE) return { bufferW: w, bufferH: h };
  if (w >= h) {
    const nw = GPU_MAX_SIDE;
    return { bufferW: nw, bufferH: Math.max(1, Math.round(nw / aspect)) };
  }
  const nh = GPU_MAX_SIDE;
  return { bufferW: Math.max(1, Math.round(nh * aspect)), bufferH: nh };
}

export function computeLayout(
  srcW: number,
  srcH: number,
  container: HTMLElement | null,
  targetHeight: number | null,
): { cssW: number; cssH: number; bufferW: number; bufferH: number } {
  const aspect = srcW / srcH;
  const rect = container?.getBoundingClientRect();
  const cw = rect ? Math.round(rect.width) : 1280;
  const ch = rect ? Math.round(rect.height) : 720;
  let cssW: number;
  let cssH: number;
  if (cw / ch > aspect) {
    cssH = ch;
    cssW = Math.round(ch * aspect);
  } else {
    cssW = cw;
    cssH = Math.round(cw / aspect);
  }
  let bufferW = targetHeight ? Math.round(targetHeight * aspect) : cssW * 2;
  let bufferH = targetHeight ?? cssH * 2;
  const cl = clampBuffer(bufferW, bufferH, aspect);
  return { cssW, cssH, bufferW: cl.bufferW, bufferH: cl.bufferH };
}

const HIDDEN = "a4k-hidden-src";

export interface A4kSession {
  stop: () => void;
}

/** Запуск апскейла: video → GPU pipeline → canvas. */
export async function startA4k(opts: {
  video: HTMLVideoElement;
  canvas: HTMLCanvasElement;
  type: Exclude<A4kType, "off">;
  targetHeight: number | null;
  container?: HTMLElement | null;
  fit?: "contain" | "cover";
}): Promise<A4kSession | null> {
  const { video, canvas, type, targetHeight, container = canvas.parentElement, fit = "contain" } = opts;
  const Ctor = MODE_MAP[type];
  if (!Ctor) return null;

  if (video.readyState < 2) {
    await new Promise<void>((resolve) => {
      const done = () => resolve();
      video.addEventListener("loadeddata", done, { once: true });
      video.addEventListener("canplay", done, { once: true });
      setTimeout(done, 1500);
    });
  }
  const w = video.videoWidth;
  const h = video.videoHeight;
  if (w < 2 || h < 2) return null;

  let stopped = false;
  let upscaleStop: (() => void) | null = null;
  let device: GPUDevice | null = null;
  let ctx2d: GPUCanvasContext | null = null;
  let rvfcId: number | null = null;

  const origRvfc = HTMLVideoElement.prototype.requestVideoFrameCallback.bind(video);

  const stop = () => {
    stopped = true;
    HTMLVideoElement.prototype.requestVideoFrameCallback = origRvfc;
    if (rvfcId !== null) {
      try { video.cancelVideoFrameCallback(rvfcId); } catch { /* ignore */ }
      rvfcId = null;
    }
    if (ctx2d) {
      try { ctx2d.unconfigure(); } catch { /* ignore */ }
      ctx2d = null;
    }
    if (device) {
      try { device.destroy(); } catch { /* ignore */ }
      device = null;
    }
    canvas.width = 1;
    canvas.height = 1;
    canvas.style.width = "";
    canvas.style.height = "";
    canvas.classList.remove("a4k-on");
    video.classList.remove(HIDDEN);
  };

  // размер канваса = целевой буфер
  const layout = computeLayout(w, h, container, targetHeight);
  canvas.width = layout.bufferW;
  canvas.height = layout.bufferH;
  canvas.style.width = `${layout.cssW}px`;
  canvas.style.height = `${layout.cssH}px`;
  if (fit === "cover" && container) {
    const cw = container.clientWidth;
    const ch = container.clientHeight;
    if (cw > 0 && ch > 0) {
      const scale = Math.max(cw / w, ch / h);
      canvas.style.width = `${Math.round(w * scale)}px`;
      canvas.style.height = `${Math.round(h * scale)}px`;
    }
  }

  // перехват requestVideoFrameCallback: кадр ушёл/размер сменился → стоп
  video.requestVideoFrameCallback = (cb: VideoFrameRequestCallback): number => {
    const wrapped: VideoFrameRequestCallback = (now, meta) => {
      if (stopped) return 0;
      if (video.videoWidth !== w || video.videoHeight !== h) {
        stop();
        return 0;
      }
      try { cb(now, meta); } catch { stop(); }
      return 0;
    };
    rvfcId = origRvfc(wrapped);
    return rvfcId ?? 0;
  };

  // перехват requestDevice — ловим устройство/контекст для чистки
  const nav = navigator as any;
  const gpu = nav.gpu;
  if (!gpu?.requestAdapter) {
    HTMLVideoElement.prototype.requestVideoFrameCallback = origRvfc;
    return null;
  }
  const origRA = gpu.requestAdapter.bind(gpu);
  try {
    gpu.requestAdapter = async (...args: any[]) => {
      const adapter = await origRA(...args);
      if (!adapter) return adapter;
      const origRD = adapter.requestDevice.bind(adapter);
      adapter.requestDevice = async (...dArgs: any[]) => {
        const dev = await origRD(...dArgs);
        device = dev;
        ctx2d = canvas.getContext("webgpu") as GPUCanvasContext | null;
        return dev;
      };
      return adapter;
    };

    await anime4kRender({
      video,
      canvas,
      pipelineBuilder: (dev: GPUDevice, inputTexture: GPUTexture) => {
        const native = { width: w, height: h };
        const target = { width: canvas.width, height: canvas.height };
        return [new Ctor({ device: dev, inputTexture, nativeDimensions: native, targetDimensions: target })];
      },
    });
  } catch {
    stop();
    return null;
  } finally {
    gpu.requestAdapter = origRA;
  }

  if (stopped) {
    stop();
    return null;
  }

  upscaleStop = () => {
    stopped = true;
    HTMLVideoElement.prototype.requestVideoFrameCallback = origRvfc;
    if (rvfcId !== null) {
      try { video.cancelVideoFrameCallback(rvfcId); } catch { /* ignore */ }
    }
  };

  canvas.classList.add("a4k-on");
  video.classList.add(HIDDEN);

  return { stop };
}
