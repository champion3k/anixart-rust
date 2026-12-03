/* Состояние сети API: ловим 403 (WAF/гео-бан) и предлагаем включить VPN. */

/* команды, которые не ходят в сеть Anixart — не сбрасывают баннер */
const LOCAL = new Set([
  "api_auth_status",
  "api_sign_out",
  "api_set_adblock",
  "api_dl_list",
  "api_dl_cancel",
  "api_dl_remove",
  "api_dl_dir",
  "api_dl_open",
  "api_dl_offline",
  "api_happ_status",
  "api_open_happ",
  "api_happ_install",
]);

class NetStore {
  blocked = $state(false);
  dismissed = $state(false);

  noteError(cmd: string, message: string) {
    if (LOCAL.has(cmd)) return;
    if (/403|blocked|заблокирован|network:|error sending request/i.test(message)) {
      this.blocked = true;
      this.dismissed = false;
    }
  }

  noteOk(cmd: string) {
    if (LOCAL.has(cmd)) return;
    if (this.blocked) {
      this.blocked = false;
      this.dismissed = false;
    }
  }

  dismiss() {
    this.dismissed = true;
  }
}

export const net = new NetStore();
