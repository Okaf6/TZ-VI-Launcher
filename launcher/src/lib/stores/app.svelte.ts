// The launcher's own state: what is installed, what is picked, what runs, and the page shown.
// Everything here comes from the Rust side and is saved there, so it is the same after a
// restart.
import { api, errorText } from "$lib/api/commands";
import { onRun } from "$lib/api/events";
import { toasts } from "./toast.svelte";
import { jobs } from "./jobs.svelte";
import type { BuildUpdate, Install, LauncherUpdate, Session, Status } from "$lib/types";

export type Route = "library" | "build" | "builds" | "mods" | "sessions" | "saves" | "console" | "system" | "portwatch" | "settings";

class AppStore {
  ready = $state(false);
  failed = $state<string | null>(null);
  status = $state<Status | null>(null);
  installs = $state<Install[]>([]);
  updates = $state<Record<string, BuildUpdate>>({});
  launcherUpdate = $state<LauncherUpdate | null>(null);
  /** Every recorded session, newest first. */
  sessions = $state<Session[]>([]);
  route = $state<Route>("library");
  /** The build open on the Builds page (its sheet), by key. */
  detail = $state<string | null>(null);

  selected = $derived<Install | null>(this.installs.find((i) => i.id === this.status?.config.selected) ?? this.installs[0] ?? null);
  running = $derived<string | null>(this.status?.running ?? null);

  async init() {
    try {
      // Both before anything is drawn: the library and the saved choices.
      const [status, installs] = await Promise.all([api.status(), api.installed()]);
      this.installs = installs;
      this.apply(status);
      this.ready = true;
    } catch (e) {
      this.failed = errorText(e);
      return;
    }
    await jobs.start();
    jobs.onFinish(async (e) => {
      toasts.show(e.text, e.ok ? "ok" : "bad");
      await this.refreshInstalls();
      if (e.ok && !e.id.startsWith("mod-") && !this.status?.config.selected) await this.select(e.id);
      if (e.ok) void this.checkUpdates();
    });
    await onRun(async (id) => {
      await this.refreshStatus();
      if (id === null) await this.loadSessions();
      if (id === null) toasts.show("The game closed. The session is in Sessions.");
    });
    void this.checkUpdates();
    void this.loadSessions();
    window.setTimeout(() => void this.checkLauncher(), 4000);
    // A launcher left open for days still hears of a new release.
    window.setInterval(() => void this.checkLauncher(), 6 * 60 * 60 * 1000);
  }

  apply(s: Status) {
    this.status = s;
    document.documentElement.dataset.accent = s.config.accent;
    document.documentElement.classList.toggle("playing", !!s.running);
    document.documentElement.classList.toggle("mica", s.mica);
  }

  async refreshStatus() {
    try {
      this.apply(await api.status());
    } catch (e) {
      toasts.show(errorText(e), "bad");
    }
  }

  async refreshInstalls() {
    try {
      this.installs = await api.installed();
    } catch (e) {
      toasts.show(errorText(e), "bad");
    }
  }

  replaceInstall(i: Install) {
    this.installs = this.installs.map((x) => (x.id === i.id ? i : x));
  }

  async select(id: string) {
    await this.run(async () => this.apply(await api.setChoices({ selected: id })));
  }

  open(route: Route) {
    this.route = route;
  }

  /** The build's own page. */
  openBuild(id: string) {
    if (this.status?.config.selected !== id) void this.select(id);
    this.route = "build";
  }

  /** The build's sheet on the Builds page (releases, details). */
  showDetails(id: string) {
    this.detail = id;
    this.route = "builds";
  }

  /** Id of the build being started, for the button's spinner. */
  starting = $state<string | null>(null);

  async play(id: string) {
    if (!this.status?.game_ok) {
      toasts.show("Pick the game folder first. It is the folder with the game's files.", "bad");
      this.route = "settings";
      return;
    }
    this.starting = id;
    const s = await this.run(() => api.play(id));
    if (s) this.apply(s);
    this.starting = null;
  }

  async stop() {
    const s = await this.run(() => api.stop());
    if (s) this.apply(s);
  }

  async loadSessions() {
    this.sessions = (await api.sessions().catch(() => null)) ?? this.sessions;
  }

  /** A build's sessions, newest first. */
  sessionsOf(id: string): Session[] {
    return this.sessions.filter((s) => s.build === id);
  }

  async checkUpdates(force = false) {
    try {
      const list = await api.buildUpdates(force);
      this.updates = Object.fromEntries(list.map((u) => [u.id, u]));
    } catch {
      // Offline: no update marks, nothing else changes.
    }
  }

  /** The install of a PortWatch build: the same key, or the same repository (an older install
   *  may have been made under another key). */
  installFor(key: string, repo: string | null | undefined): Install | null {
    const r = (repo ?? "").toLowerCase();
    return this.installs.find((i) => i.id === key) ?? (r ? this.installs.find((i) => i.repo.toLowerCase() === r) : undefined) ?? null;
  }

  hasUpdate(id: string): boolean {
    const u = this.updates[id];
    return !!u && (u.available || u.mods.length > 0);
  }

  async checkLauncher() {
    const up = await api.checkUpdate().catch(() => null);
    if (up) this.launcherUpdate = up;
    // Told once per new version, not at every check.
    if (up?.available && localStorage.getItem("launcher-update-told") !== up.tag) {
      localStorage.setItem("launcher-update-told", up.tag);
      toasts.show(`TZ-VI Launcher ${up.tag} is out. Update from the sidebar or Settings.`);
    }
  }

  updatingLauncher = $state(false);

  /** Downloads and starts the newer launcher's installer; the launcher closes for it. */
  async updateLauncher() {
    if (this.running) {
      toasts.show("Close the game first: the launcher closes to update.", "bad");
      return;
    }
    this.updatingLauncher = true;
    await this.run(() => api.installUpdate());
    this.updatingLauncher = false;
  }

  /** Runs a command and shows its error, if any, as a toast. */
  async run<T>(fn: () => Promise<T>): Promise<T | null> {
    try {
      return await fn();
    } catch (e) {
      toasts.show(errorText(e), "bad");
      return null;
    }
  }
}

export const app = new AppStore();
