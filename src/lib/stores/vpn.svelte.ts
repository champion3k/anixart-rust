import {
  apiVpnApply,
  apiVpnPing,
  apiVpnStart,
  apiVpnStartJson,
  apiVpnStop,
  apiVpnSub,
  apiXrayInstall,
  apiXrayStatus,
  inTauri,
  type PingMode,
} from "$lib/api";

export type VpnServer = {
  id: string;
  name: string;
  kind: "proxy" | "vless" | "json";
  /** http(s)/socks5 URL для kind=proxy */
  url?: string;
  /** vless://... для kind=vless, JSON Xray для kind=json */
  uri?: string;
  /** откуда пришёл сервер (подписка) */
  sub?: string;
  host?: string;
  port?: number;
  insecure?: boolean;
  ms?: number | null;
  status?: number | null;
  error?: string | null;
};

const KEY = "anix.vpn";

function validProxy(u: string): boolean {
  return /^(https?|socks5h?):\/\/.+/i.test(u.trim());
}

function parseUri(u: string): { name: string; host: string; port: number } | null {
  try {
    const url = new URL(u);
    const name = decodeURIComponent(url.hash.replace(/^#/, "")) || `${url.hostname}:${url.port || 443}`;
    return { name, host: url.hostname, port: Number(url.port) || 443 };
  } catch {
    return null;
  }
}

class VpnStore {
  servers = $state<VpnServer[]>([]);
  activeId = $state<string | null>(null);
  enabled = $state(false);
  busy = $state(false);
  note = $state("");
  pingMode = $state<PingMode>("get");
  /** локальный socks URL, через который реально идёт API */
  runtimeProxy = $state<string | null>(null);
  xrayReady = $state(false);

  constructor() {
    if (typeof localStorage === "undefined") return;
    try {
      const raw = localStorage.getItem(KEY);
      if (!raw) return;
      const v = JSON.parse(raw);
      this.servers = Array.isArray(v.servers) ? v.servers : [];
      this.activeId = v.activeId ?? this.servers[0]?.id ?? null;
      this.enabled = !!v.enabled;
      if (v.pingMode) this.pingMode = v.pingMode;
    } catch {
      /* ignore */
    }
  }

  get active(): VpnServer | null {
    return this.servers.find((s) => s.id === this.activeId) ?? null;
  }

  save() {
    if (typeof localStorage === "undefined") return;
    localStorage.setItem(
      KEY,
      JSON.stringify({
        servers: this.servers,
        activeId: this.activeId,
        enabled: this.enabled,
        pingMode: this.pingMode,
      })
    );
  }

  async checkXray() {
    if (!inTauri) return;
    try {
      this.xrayReady = (await apiXrayStatus()).installed;
    } catch {
      this.xrayReady = false;
    }
  }

  /** применить сохранённый прокси при старте приложения */
  async boot() {
    if (!inTauri) return;
    await this.checkXray();
    const s = this.active;
    if (this.enabled && s) {
      try {
        await this.startServer(s);
        void this.ping(s.id);
      } catch (e) {
        this.note = String((e as Error)?.message ?? e);
        this.enabled = false;
        this.save();
      }
    }
  }

  async startServer(s: VpnServer) {
    if (s.kind === "vless") {
      if (!this.xrayReady) {
        this.note = "Скачиваю Xray (нужен для VLESS)…";
        try {
          await apiXrayInstall();
        } finally {
          await this.checkXray();
        }
        if (!this.xrayReady) throw new Error("не удалось установить Xray");
      }
      const r = await apiVpnStart(s.uri!, !!s.insecure);
      this.runtimeProxy = r.proxy;
    } else if (s.kind === "json") {
      if (!this.xrayReady) {
        this.note = "Скачиваю Xray…";
        try {
          await apiXrayInstall();
        } finally {
          await this.checkXray();
        }
        if (!this.xrayReady) throw new Error("не удалось установить Xray");
      }
      const r = await apiVpnStartJson(s.uri!);
      this.runtimeProxy = r.proxy;
    } else {
      await apiVpnApply(s.url!);
      this.runtimeProxy = s.url!;
    }
  }

  add(name: string, url: string): boolean {
    const u = url.trim();
    const n = name.trim() || u.replace(/^[a-z0-9]+:\/\//i, "").split("@").pop()!.split(":")[0];
    if (!validProxy(u)) {
      this.note = "URL прокси: socks5://host:port, http://host:port или socks5://user:pass@host:1080";
      return false;
    }
    if (this.servers.some((s) => s.url === u)) {
      this.note = "Такой сервер уже добавлен";
      return false;
    }
    const s: VpnServer = {
      id: crypto.randomUUID(),
      name: n,
      kind: "proxy",
      url: u,
      ms: null,
      status: null,
    };
    this.servers = [...this.servers, s];
    if (!this.activeId) this.activeId = s.id;
    this.note = "";
    this.save();
    void this.ping(s.id);
    return true;
  }

  addUri(uri: string, name = "", insecure = false): boolean {
    const u = uri.trim();
    const p = parseUri(u);
    if (!p) {
      this.note = "Некорректная ссылка конфигурации";
      return false;
    }
    if (this.servers.some((s) => s.uri === u)) {
      this.note = "Такой сервер уже добавлен";
      return false;
    }
    const s: VpnServer = {
      id: crypto.randomUUID(),
      name: name.trim() || p.name,
      kind: "vless",
      uri: u,
      host: p.host,
      port: p.port,
      insecure,
      ms: null,
      status: null,
    };
    this.servers = [...this.servers, s];
    if (!this.activeId) this.activeId = s.id;
    this.note = "";
    this.save();
    return true;
  }

  addJson(raw: string, name = ""): boolean {
    const text = raw.trim();
    try {
      const cfg = JSON.parse(text);
      if (!cfg.outbounds) throw new Error("нет outbounds");
    } catch (e) {
      this.note = `JSON Xray: ${(e as Error)?.message ?? e}`;
      return false;
    }
    const s: VpnServer = {
      id: crypto.randomUUID(),
      name: name.trim() || "JSON-конфиг",
      kind: "json",
      uri: text,
      ms: null,
      status: null,
    };
    this.servers = [...this.servers, s];
    if (!this.activeId) this.activeId = s.id;
    this.note = "";
    this.save();
    return true;
  }

  /** загрузить подписку и добавить все VLESS-серверы */
  async addSubscription(url: string, name = "", insecure = false): Promise<boolean> {
    const u = url.trim();
    if (!/^https?:\/\//i.test(u)) {
      this.note = "Ссылка на подписку должна начинаться с http:// или https://";
      return false;
    }
    this.busy = true;
    this.note = "Загружаю подписку…";
    try {
      const list = await apiVpnSub(u);
      const host = name.trim() || (() => {
        try {
          return new URL(u).host;
        } catch {
          return "подписка";
        }
      })();
      const existing = new Set(this.servers.map((s) => s.uri));
      const fresh = list
        .filter((x) => !existing.has(x.uri))
        .map<VpnServer>((x) => ({
          id: x.id + "-" + crypto.randomUUID().slice(0, 6),
          name: x.name || `${x.host}:${x.port}`,
          kind: "vless",
          uri: x.uri,
          host: x.host,
          port: x.port,
          sub: host,
          insecure,
          ms: null,
          status: null,
        }));
      if (!fresh.length) {
        this.note = "Новых серверов в подписке нет";
        this.busy = false;
        return false;
      }
      this.servers = [...this.servers, ...fresh];
      if (!this.activeId) this.activeId = fresh[0].id;
      this.note = `Добавлено серверов: ${fresh.length}`;
      this.save();
      this.busy = false;
      return true;
    } catch (e) {
      this.note = String((e as Error)?.message ?? e);
      this.busy = false;
      return false;
    }
  }

  remove(id: string) {
    this.servers = this.servers.filter((s) => s.id !== id);
    if (this.activeId === id) {
      this.activeId = this.servers[0]?.id ?? null;
      if (!this.activeId) {
        this.enabled = false;
        if (inTauri) void apiVpnStop();
      }
    }
    this.save();
  }

  async connect(id?: string) {
    if (id) this.activeId = id;
    const s = this.active;
    if (!s) {
      this.note = "Сначала добавь сервер";
      return;
    }
    this.busy = true;
    this.note = "";
    try {
      await this.startServer(s);
      this.enabled = true;
      this.save();
      const r = await this.doPing(s);
      s.ms = r.ms;
      s.status = r.status;
      s.error = null;
      this.note =
        r.status === 403
          ? "Сервер работает, но API всё ещё отвечает 403. Попробуй другой сервер."
          : `Подключено · ${r.ms} мс${r.mirror ? ` · ${r.mirror.replace("https://", "")}` : ""}`;
      this.save();
    } catch (e) {
      this.enabled = false;
      this.save();
      this.note = String((e as Error)?.message ?? e);
    }
    this.busy = false;
  }

  async disconnect() {
    this.busy = true;
    try {
      await apiVpnStop();
      await apiVpnApply(null);
      this.enabled = false;
      this.runtimeProxy = null;
      this.note = "Прокси отключён";
      this.save();
    } catch (e) {
      this.note = String((e as Error)?.message ?? e);
    }
    this.busy = false;
  }

  private doPing(s: VpnServer) {
    const proxy = s.kind === "proxy" ? s.url! : this.runtimeProxy;
    let host: string | undefined = s.host;
    let port = s.port;
    if (s.kind === "proxy" && s.url) {
      try {
        const u = new URL(s.url.replace(/^socks5h?:\/\//i, "http://"));
        host = u.hostname;
        port = Number(u.port) || undefined;
      } catch {
        /* ignore */
      }
    }
    const mode =
      (this.pingMode === "tcp" || this.pingMode === "icmp") && !host ? "get" : this.pingMode;
    return apiVpnPing(proxy ?? null, { mode, host, port });
  }

  async ping(id: string) {
    const s = this.servers.find((x) => x.id === id);
    if (!s) return;
    try {
      const r = await this.doPing(s);
      s.ms = r.ms;
      s.status = r.status;
      s.error = null;
    } catch (e) {
      s.ms = null;
      s.status = null;
      s.error = String((e as Error)?.message ?? e);
    }
    this.servers = [...this.servers];
  }

  async pingAll() {
    await Promise.all(this.servers.map((s) => this.ping(s.id)));
  }

  setPingMode(m: PingMode) {
    this.pingMode = m;
    this.save();
  }
}

export const vpn = new VpnStore();
