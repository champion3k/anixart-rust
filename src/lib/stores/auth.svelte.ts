class AuthStore {
  logged = $state(false);
  login = $state<string | null>(null);
  profileId = $state<number | null>(null);
  avatar = $state<string | null>(null);

  constructor() {
    if (typeof localStorage !== "undefined") {
      const raw = localStorage.getItem("anix.me");
      if (raw) {
        try {
          const me = JSON.parse(raw);
          this.login = me.login ?? null;
          this.profileId = me.id ?? null;
          this.avatar = me.avatar ?? null;
          this.logged = !!me.id;
        } catch {
          /* ignore */
        }
      }
    }
  }

  async refresh(): Promise<void> {
    try {
      const { apiAuthStatus } = await import("$lib/api");
      this.logged = await apiAuthStatus();
      if (!this.logged) {
        this.clear();
      }
    } catch {
      this.logged = false;
    }
  }

  clear(): void {
    this.login = null;
    this.profileId = null;
    this.avatar = null;
    this.logged = false;
    localStorage.removeItem("anix.me");
  }

  setProfile(login: string | null, id: number | null, avatar?: string | null): void {
    this.login = login;
    this.profileId = id;
    this.avatar = avatar ?? null;
    this.logged = !!id;
    if (id) {
      localStorage.setItem(
        "anix.me",
        JSON.stringify({ login, id, avatar: avatar ?? null })
      );
    } else {
      this.clear();
    }
  }
}

export const auth = new AuthStore();
