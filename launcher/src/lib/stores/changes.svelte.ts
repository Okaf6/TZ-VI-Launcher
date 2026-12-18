// What changed on disk, by area. Every command that changes data bumps the areas it touches
// (see `commands.ts`), and so does a finished job. Pages that load their own data read the
// counter of their area in the effect that loads it, so they load again by themselves: a
// delete on one page shows on every other page without a reload of the window.

export type Area = "builds" | "saves" | "mods" | "sessions" | "shaders" | "controls" | "packs";

/** The areas each changing command touches. Commands not listed only read. */
const AREAS: Record<string, Area[]> = {
  choose_game: ["builds"],
  set_choices: ["builds"],
  experimental_set: ["mods"],
  set_launch: ["builds"],
  set_kelvaroq_graphics: ["builds"],
  reorder_installs: ["builds"],
  set_cli_option: ["builds"],
  rescan: ["builds", "mods"],
  uninstall: ["builds", "saves", "mods", "sessions", "shaders"],
  load_settings_pack: ["builds"],
  save_settings_pack: ["packs"],
  delete_settings_pack: ["packs"],
  import_settings_pack: ["packs"],
  save_apply: ["saves"],
  save_use_slot: ["saves"],
  save_keep: ["saves"],
  save_forget: ["saves"],
  choose_save_dir: ["saves"],
  reset_save_dir: ["saves"],
  save_rename: ["saves"],
  save_import_zip: ["saves"],
  save_import_dir: ["saves"],
  save_import_source: ["saves"],
  save_picture: ["saves"],
  mod_install: ["mods", "builds"],
  mod_uninstall: ["mods", "builds"],
  set_mod_file: ["mods"],
  save_mod_profile: ["mods"],
  apply_mod_profile: ["mods"],
  delete_mod_profile: ["mods"],
  set_all_mods: ["mods"],
  controls_save: ["controls"],
  controls_preset: ["controls"],
  shader_clear: ["shaders"],
  setup_apply: ["builds"],
  runtime_import: ["builds"],
  clear_sessions: ["sessions"],
  delete_session: ["sessions"],
  set_session_note: ["sessions"],
  disk_clean: ["shaders", "saves", "builds"],
};

class Changes {
  builds = $state(0);
  saves = $state(0);
  mods = $state(0);
  sessions = $state(0);
  shaders = $state(0);
  controls = $state(0);
  packs = $state(0);
  /** Any area: for pages that show a bit of everything (disk usage). */
  any = $state(0);

  #listeners: ((areas: Area[]) => void)[] = [];

  bump(areas: Area[]) {
    if (!areas.length) return;
    for (const a of areas) this[a]++;
    this.any++;
    for (const fn of this.#listeners) fn(areas);
  }

  /** Called with the areas after each change; returns the unsubscribe. */
  listen(fn: (areas: Area[]) => void): () => void {
    this.#listeners.push(fn);
    return () => {
      this.#listeners = this.#listeners.filter((f) => f !== fn);
    };
  }
}

export const changes = new Changes();

/** After a command succeeded: bump what it changed. */
export function commandDone(cmd: string) {
  const areas = AREAS[cmd];
  if (areas) changes.bump(areas);
}
