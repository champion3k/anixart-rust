/**
 * Anime4K WebGPU апскейл — контроллер и пайплайны из AnixApp.
 * Пресеты + интенсивность (M/VL/UL), ресайз буфера под DPR и целевое разрешение.
 */
import {
  ClampHighlights,
  Downscale,
  DoG,
  BilateralMean,
  CNNM,
  CNNSoftM,
  CNNSoftVL,
  CNNVL,
  CNNUL,
  CNNx2M,
  CNNx2VL,
  CNNx2UL,
  DenoiseCNNx2VL,
  render as anime4kRender,
} from "anime4k-webgpu";

export type A4kType = "off" | "sharp" | "balance" | "clean" | "sharpPlus" | "balancePlus" | "cleanPlus";
export type A4kIntensity = "easy" | "optimal" | "max";
export type A4kTarget = "auto" | "1080" | "1440" | "2160";

export const A4K_TYPES: { id: Exclude<A4kType, "off">; label: string; hint: string }[] = [
  { id: "sharp", label: "Чёткость", hint: "Restore" },
  { id: "balance", label: "Баланс", hint: "Restore Soft" },
  { id: "clean", label: "Очистка", hint: "Denoise" },
  { id: "sharpPlus", label: "Чёткость+", hint: "Двойной Restore" },
  { id: "balancePlus", label: "Баланс+", hint: "Двойной Soft" },
  { id: "cleanPlus", label: "Очистка+", hint: "Denoise + Restore" },
];

export const A4K_INTENSITY: { id: A4kIntensity; label: string }[] = [
  { id: "easy", label: "Легко" },
  { id: "optimal", label: "Оптимально" },
  { id: "max", label: "Максимум" },
];

const GPU_MAX_SIDE = 3840;

type Pipeline = {
  pass: (encoder: GPUCommandEncoder) => void;
  getOutputTexture: () => GPUTexture;
};

type PresetDescriptor = {
  device: GPUDevice;
  inputTexture: GPUTexture;
  nativeDimensions: { width: number; height: number };
  targetDimensions: { width: number; height: number };
  type: Exclude<A4kType, "off">;
  intensity: A4kIntensity;
};

function variant(i: A4kIntensity): "M" | "VL" | "UL" {
  return i === "easy" ? "M" : i === "max" ? "UL" : "VL";
}

function needsUpscale(target: { width: number; height: number }, w: number, h: number): boolean {
  return target.width > 1.2 * w && target.height > 1.2 * h;
}

/** Пайплайн пресета: как в AnixApp (ClampHighlights + адаптивный x2 + restore/downscale). */
class PresetPipeline implements Pipeline {
  private pipelines: Pipeline[] = [];
  private out: GPUTexture;

  constructor({ device, inputTexture, nativeDimensions: native, targetDimensions: target, type, intensity }: PresetDescriptor) {
    const v = variant(intensity);
    const upCtor = v === "M" ? CNNx2M : v === "UL" ? CNNx2UL : CNNx2VL;
    const softCtor = v === "M" ? CNNSoftM : CNNSoftVL;
    const restoreCtor = v === "M" ? CNNM : v === "UL" ? CNNUL : CNNVL;

    let cur = inputTexture;
    let w = native.width;
    let h = native.height;

    const push = (p: Pipeline) => {
      this.pipelines.push(p);
      cur = p.getOutputTexture();
    };

    push(new ClampHighlights({ device, inputTexture: cur }));

    const upscale = () => {
      if (!needsUpscale(target, w, h)) return;
      push(new upCtor({ device, inputTexture: cur }));
      w *= 2;
      h *= 2;
    };

    const downscale = () => {
      if (needsUpscale(target, native.width, native.height) && target.width < 2 * native.width && target.height < 2 * native.height) {
        push(new Downscale({ device, inputTexture: cur, targetDimensions: target }));
        w = target.width;
        h = target.height;
      } else if (
        target.width > 2.4 * native.width &&
        target.height > 2.4 * native.height &&
        target.width < 4 * native.width &&
        target.height < 4 * native.height
      ) {
        const mid = { width: Math.ceil(target.width / 2), height: Math.ceil(target.height / 2) };
        push(new Downscale({ device, inputTexture: cur, targetDimensions: mid }));
        w = mid.width;
        h = mid.height;
      }
    };

    switch (type) {
      case "sharp":
        push(new restoreCtor({ device, inputTexture: cur }));
        upscale();
        downscale();
        upscale();
        break;
      case "balance":
        push(new softCtor({ device, inputTexture: cur }));
        upscale();
        downscale();
        upscale();
        break;
      case "clean":
        if (needsUpscale(target, w, h)) {
          push(new DenoiseCNNx2VL({ device, inputTexture: cur }));
          w *= 2;
          h *= 2;
        }
        downscale();
        upscale();
        break;
      case "sharpPlus":
        push(new restoreCtor({ device, inputTexture: cur }));
        upscale();
        downscale();
        push(new restoreCtor({ device, inputTexture: cur }));
        upscale();
        break;
      case "balancePlus":
        push(new softCtor({ device, inputTexture: cur }));
        upscale();
        downscale();
        push(new softCtor({ device, inputTexture: cur }));
        upscale();
        break;
      case "cleanPlus":
        if (needsUpscale(target, w, h)) {
          push(new DenoiseCNNx2VL({ device, inputTexture: cur }));
          w *= 2;
          h *= 2;
        }
        downscale();
        push(new restoreCtor({ device, inputTexture: cur }));
        upscale();
        break;
    }

    this.out = cur;
  }

  pass(encoder: GPUCommandEncoder): void {
    for (const p of this.pipelines) p.pass(encoder);
  }

  getOutputTexture(): GPUTexture {
    return this.out;
  }
}

/** Индивидуальные фильтры (для будущего ручного выбора, как в AnixApp). */
export const A4K_FILTERS = { DoG, BilateralMean, CNNM, CNNSoftM, CNNSoftVL, CNNVL, CNNUL, CNNx2M, CNNx2VL, CNNx2UL, DenoiseCNNx2VL };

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
  targetH: number | null,
  fit: "contain" | "cover" = "contain",
): { cssW: number; cssH: number; bufferW: number; bufferH: number } {
  const aspect = srcW / srcH;
  const rect = container?.getBoundingClientRect();
  const cw = rect ? Math.round(rect.width) : 1280;
  const ch = rect ? Math.round(rect.height) : 720;
  const dpr = Math.min(typeof window !== "undefined" ? window.devicePixelRatio || 1 : 1, 2);

  let cssW: number;
  let cssH: number;
  if (fit === "cover") {
    if (cw / ch > aspect) {
      cssW = cw;
      cssH = Math.round(cssW / aspect);
    } else {
      cssH = ch;
      cssW = Math.round(cssH * aspect);
    }
  } else if (cw / ch > aspect) {
    cssH = ch;
    cssW = Math.round(cssH * aspect);
  } else {
    cssW = cw;
    cssH = Math.round(cssW / aspect);
  }

  if (targetH != null && targetH > 0) {
    let bh = Math.max(srcH, targetH);
    let bw = Math.round(bh * aspect);
    const cl = clampBuffer(bw, bh, aspect);
    bw = Math.max(srcW, cl.bufferW);
    bh = Math.max(srcH, cl.bufferH);
    return { cssW, cssH, bufferW: bw, bufferH: bh };
  }

  let bw = Math.max(1, Math.round(cssW * dpr));
  let bh = Math.max(1, Math.round(cssH * dpr));
  if (bw / bh > aspect) bh = Math.max(1, Math.round(bw / aspect));
  else bw = Math.max(1, Math.round(bh * aspect));
  const cl = clampBuffer(bw, bh, aspect);
  bw = Math.max(srcW, cl.bufferW);
  bh = Math.max(srcH, cl.bufferH);
  return { cssW, cssH, bufferW: bw, bufferH: bh };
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
  intensity?: A4kIntensity;
  targetHeight: number | null;
  container?: HTMLElement | null;
  fit?: "contain" | "cover";
}): Promise<A4kSession | null> {
  const { video, canvas, type, intensity = "optimal", targetHeight: th, container = canvas.parentElement, fit = "contain" } = opts;

  if (video.readyState < 2) {
    await new Promise<void>((resolve) => {
      const done = () => resolve();
      video.addEventListener("loadeddata", done, { once: true });
      video.addEventListener("canplay", done, { once: true });
      video.addEventListener("playing", done, { once: true });
      setTimeout(done, 1200);
    });
  }
  const w = video.videoWidth;
  const h = video.videoHeight;
  if (w < 2 || h < 2) return null;

  let stopped = false;
  let device: GPUDevice | null = null;
  let ctx: GPUCanvasContext | null = null;
  let rvfcId: number | null = null;

  const origRvfc = HTMLVideoElement.prototype.requestVideoFrameCallback.bind(video);
  const origCancel = HTMLVideoElement.prototype.cancelVideoFrameCallback?.bind(video);

  const restoreVideo = () => {
    if (typeof origRvfc === "function") video.requestVideoFrameCallback = origRvfc;
    if (origCancel) video.cancelVideoFrameCallback = origCancel;
  };

  const stop = () => {
    stopped = true;
    restoreVideo();
    if (rvfcId !== null) {
      try { video.cancelVideoFrameCallback(rvfcId); } catch { /* ignore */ }
      rvfcId = null;
    }
    if (ctx) {
      try { ctx.unconfigure(); } catch { /* ignore */ }
      ctx = null;
    }
    if (device) {
      try { device.destroy(); } catch { /* ignore */ }
      device = null;
    }
    canvas.width = 1;
    canvas.height = 1;
    canvas.style.width = "";
    canvas.style.height = "";
    canvas.style.maxWidth = "";
    canvas.style.maxHeight = "";
    canvas.style.aspectRatio = "";
    canvas.classList.remove("a4k-on");
    video.classList.remove(HIDDEN);
  };

  const layout = computeLayout(w, h, container, th, fit);
  canvas.width = layout.bufferW;
  canvas.height = layout.bufferH;
  canvas.style.width = `${layout.cssW}px`;
  canvas.style.height = `${layout.cssH}px`;
  canvas.style.maxWidth = "none";
  canvas.style.maxHeight = "none";
  canvas.style.aspectRatio = "auto";

  // защита от copyExternalImageToTexture на несовпадающих кадрах/размерах
  const installCopyGuard = (dev: GPUDevice) => {
    const queue = dev.queue;
    const origCopy = queue.copyExternalImageToTexture.bind(queue);
    let failures = 0;
    queue.copyExternalImageToTexture = ((src: GPUCopyExternalImageSourceInfo, dst: GPUCopyExternalImageDestInfo, size: GPUExtent3DStrict) => {
      const s = (src as { source?: unknown })?.source;
      if (s instanceof HTMLVideoElement) {
        const extObj = size as { width?: number; height?: number };
        const ext = Array.isArray(size)
          ? { w: Number(size[0]) || 0, h: Number(size[1]) || 0 }
          : { w: Number(extObj.width) || 0, h: Number(extObj.height) || 0 };
        if (s.videoWidth < ext.w || s.videoHeight < ext.h || ext.w < 2 || ext.h < 2) {
          failures += 1;
          if (failures >= 6) stop();
          return;
        }
      }
      try {
        origCopy(src, dst, size);
        failures = 0;
      } catch {
        failures += 1;
        if (failures >= 6) stop();
      }
    }) as typeof queue.copyExternalImageToTexture;
  };

  // перехват requestVideoFrameCallback: кадр ушёл/размер сменился → стоп
  video.requestVideoFrameCallback = (cb: VideoFrameRequestCallback): number => {
    const wrapped: VideoFrameRequestCallback = (now, meta) => {
      if (stopped) return;
      if (video.videoWidth !== w || video.videoHeight !== h) {
        stop();
        return;
      }
      try {
        cb(now, meta);
      } catch {
        stop();
      }
    };
    rvfcId = origRvfc(wrapped);
    return rvfcId ?? 0;
  };

  const gpu = (navigator as Navigator & { gpu?: GPU }).gpu;
  if (!gpu?.requestAdapter) {
    stop();
    return null;
  }
  const origRA = gpu.requestAdapter.bind(gpu);
  try {
    gpu.requestAdapter = async (...args: Parameters<GPU["requestAdapter"]>) => {
      const adapter = await origRA(...args);
      if (!adapter) return adapter;
      const origRD = adapter.requestDevice.bind(adapter);
      adapter.requestDevice = async (...dArgs: Parameters<GPUAdapter["requestDevice"]>) => {
        const dev = await origRD(...dArgs);
        device = dev;
        ctx = canvas.getContext("webgpu") as GPUCanvasContext | null;
        installCopyGuard(dev);
        return dev;
      };
      return adapter;
    };

    await anime4kRender({
      video,
      canvas,
      pipelineBuilder: (dev, inputTexture) => {
        const native = { width: w, height: h };
        const target = { width: canvas.width, height: canvas.height };
        const pipeline = new PresetPipeline({ device: dev, inputTexture, nativeDimensions: native, targetDimensions: target, type, intensity });
        return [pipeline as never];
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

  canvas.classList.add("a4k-on");
  video.classList.add(HIDDEN);

  return { stop };
}
