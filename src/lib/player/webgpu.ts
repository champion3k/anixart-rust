/** WebGPU availability probe. */
export function hasWebGpuApi(): boolean {
  return typeof navigator !== "undefined" && "gpu" in navigator;
}

let cached: boolean | null = null;

export async function probeWebGpuAvailable(): Promise<boolean> {
  if (cached !== null) return cached;
  if (!hasWebGpuApi()) {
    cached = false;
    return false;
  }
  try {
    const gpu = (navigator as any).gpu as GPU;
    const adapter = await gpu.requestAdapter();
    if (!adapter) {
      cached = false;
      return false;
    }
    const device = await adapter.requestDevice();
    cached = !!device;
    try { device.destroy?.(); } catch { /* ignore */ }
  } catch {
    cached = false;
  }
  return cached;
}
