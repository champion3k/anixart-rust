/** Прокси картинок через локальный сервер (постеры/аватары идут через VPN, если он включён). */
let base = "http://127.0.0.1:38471/img?p=";

export function setImageProxyBase(b: string) {
  base = b || "";
}

export function img(u?: string | null): string {
  if (!u) return "";
  if (!base || !/^https?:\/\//i.test(u)) return u;
  return base + encodeURIComponent(u);
}
