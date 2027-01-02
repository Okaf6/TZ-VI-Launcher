// The launcher's own state: what is installed, what is picked, what runs, and the page shown.
// Everything here comes from the Rust side and is saved there, so it is the same after a
// restart.
import { api, errorText } from "$lib/api/commands";
import { onRun } from "$lib/api/events";
import { toasts } from "./toast.svelte";
import { jobs } from "./jobs.svelte";
import { changes } from "./changes.svelte";
import type { BuildUpdate, Install, LauncherUpdate, ReleaseNote, Session, Status } from "$lib/types";
import { themeOf } from "$lib/services/themes";
import { repoName } from "$lib/services/portwatch";

export type Route = "library" | "build" | "builds" | "mods" | "servers" | "sessions" | "saves" | "awards" | "console" | "system" | "portwatch" | "settings" | "themes" | "about" | "help" | "crash" | "disk" | "experimental";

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
    // A change anywhere: the library, the choices and the sessions are read again.
    changes.listen((areas) => {
      if (areas.includes("builds") || areas.includes("mods")) void this.refreshInstalls().then(() => this.refreshStatus());
      if (areas.includes("sessions")) void this.loadSessions();
    });
    jobs.onFinish(async (e) => {
      toasts.show(e.text, e.ok ? "ok" : "bad");
      // An install, update, mod or shader job changed files on disk.
      changes.bump(e.id.startsWith("bring-") ? ["saves", "shaders"] : e.id.startsWith("shaders-") ? ["shaders"] : e.id.startsWith("mod-") ? ["mods"] : ["builds", "mods", "shaders"]);
      await this.refreshInstalls();
      if (e.ok && !e.id.startsWith("mod-") && !e.id.startsWith("shaders-") && !e.id.startsWith("bring-") && !this.status?.config.selected) await this.select(e.id);
      if (e.ok) void this.checkUpdates();
    });
    await onRun(async (id) => {
      await this.refreshStatus();
      if (id === null) await this.loadSessions();
      if (id === null) toasts.show("The game closed. The session is in Sessions.");
    });
    void this.checkUpdates();
    void this.playShortcut();
    void this.loadSessions();
    window.setTimeout(() => void this.checkLauncher(), 4000);
    window.setTimeout(() => void this.checkNotes(), 2500);
    // Measured once in the background, so the Disk usage page opens with numbers at once.
    window.setTimeout(() => {
      if (!this.running) void api.diskUsage().catch(() => null);
    }, 8000);
    // A launcher left open for days still hears of a new release.
    window.setInterval(() => void this.checkLauncher(), 6 * 60 * 60 * 1000);
  }

  apply(s: Status) {
    this.status = s;
    const theme = themeOf(s.config.theme);
    document.documentElement.dataset.theme = theme.id;
    document.documentElement.dataset.layout = theme.layout;
    document.documentElement.dataset.scheme = theme.scheme;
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

  /** The Ctrl+K quick-jump search is open. */
  searchOpen = $state(false);

  /** The tab a build's page opens on, once (the quick-jump search sets it). */
  buildTab = $state<string | null>(null);

  /** The build's own page, on a tab if one is named. */
  openBuild(id: string, tab: string | null = null) {
    if (this.status?.config.selected !== id) void this.select(id);
    this.buildTab = tab;
    this.route = "build";
  }

  /** Takes the tab set by `openBuild`, so a later visit opens on Overview again. */
  takeBuildTab(): string | null {
    const t = this.buildTab;
    this.buildTab = null;
    return t;
  }

  /**
   * Opens a page and brings the element marked `data-jump="<key>"` into view with a short
   * glow. The page may still be arriving, so this looks for it for up to a second and a half.
   */
  jump(route: Route, key: string | null = null) {
    this.route = route;
    if (!key) return;
    const until = performance.now() + 1500;
    const find = () => {
      const el = document.querySelector<HTMLElement>(`[data-jump="${CSS.escape(key)}"]`);
      if (el) {
        el.scrollIntoView({ block: "center", behavior: "smooth" });
        el.classList.remove("jump-flash");
        void el.offsetWidth;
        el.classList.add("jump-flash");
        setTimeout(() => el.classList.remove("jump-flash"), 1800);
      } else if (performance.now() < until) {
        requestAnimationFrame(find);
      }
    };
    requestAnimationFrame(find);
  }

  /** The build's sheet on the Builds page (releases, details). */
  showDetails(id: string) {
    this.detail = id;
    this.route = "builds";
  }

  /** Id of the build being started, for the button's spinner. */
  starting = $state<string | null>(null);

  /** `--play <id>` on the exe: start that build once. A normal open does nothing. */
  async playShortcut() {
    try {
      const s = await api.shortcutPlay();
      if (s) this.apply(s);
    } catch (e) {
      toasts.show(errorText(e), "bad");
    }
  }

  async play(id: string, noMods = false) {
    if (!this.status?.game_ok) {
      toasts.show("Pick the game folder first. It is the folder with the game's files.", "bad");
      this.route = "settings";
      return;
    }
    if (this.status?.config.selected !== id) await this.select(id);
    this.starting = id;
    const s = await this.run(() => api.play(id, noMods));
    if (s && noMods) toasts.show("Started without mods. They are back on when the game closes.", "ok");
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
      for (const u of list) {
        if (!u.available) continue;
        const told = `build-update-told:${u.id}:${u.latest}`;
        if (localStorage.getItem(told)) continue;
        localStorage.setItem(told, "1");
        const name = this.installs.find((i) => i.id === u.id)?.name ?? u.id;
        toasts.show(`${name} ${u.latest} is out.`);
      }
    } catch {
      // Offline: no update marks, nothing else changes.
    }
  }

  /** The install of a PortWatch build: the same key, or the same repository (an older install
   *  may have been made under another key). */
  installFor(key: string, repo: string | null | undefined): Install | null {
    const r = repoName(repo).toLowerCase();
    return this.installs.find((i) => i.id === key) ?? (r ? this.installs.find((i) => repoName(i.repo).toLowerCase() === r) : undefined) ?? null;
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

  /** Release notes not shown yet (after an update), for the What's new window. */
  notes = $state<ReleaseNote[]>([]);
  /** Notes asked for by hand (a build page), shown in the same window. */
  notesManual = $state<ReleaseNote[] | null>(null);
  /** About opens its release-notes section. */
  notesAsk = $state(false);

  /** Copies a folder the user already has. It does not have to be on PortWatch. */
  async importFolder() {
    const id = await this.run(() => api.importBuild());
    if (id) toasts.show("Copying that folder. It shows in the sidebar when the copy finishes.", "ok");
  }

  async checkNotes() {
    const n = await api.notesPending().catch(() => null);
    if (n?.length) this.notes = n;
  }

  /** Closes the window; notes shown after an update count as seen. */
  async notesDone() {
    const keys = this.notes.map((n) => n.key);
    this.notes = [];
    this.notesManual = null;
    if (keys.length) await api.notesSeen(keys).catch(() => undefined);
  }

  async showNotes(id: string | null) {
    const n = await this.run(() => api.releaseNotes(id));
    if (n?.length) this.notesManual = n;
    else if (n) toasts.show("No release notes were found.");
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
