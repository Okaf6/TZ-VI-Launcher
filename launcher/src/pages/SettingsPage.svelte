<script lang="ts">
  import { FolderOpen, ExternalLink, CircleCheck, TriangleAlert, Download, Upload, Settings } from "@lucide/svelte";
  import { api, type Choices } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { system } from "$lib/stores/system.svelte";
  import { toasts } from "$lib/stores/toast.svelte";
  import { dateOf, dateTimeOfEpoch } from "$lib/services/format";
  import type { Accent, ConsoleKind, Controls, SettingsPack } from "$lib/types";
  import Button from "$lib/components/ui/Button.svelte";
  import SavedCard from "$lib/components/saves/SavedCard.svelte";
  import Segmented from "$lib/components/ui/Segmented.svelte";
  import Switch from "$lib/components/ui/Switch.svelte";

  const c = $derived(app.status?.config);
  let checking = $state(false);
  let packName = $state("");
  let packs = $state<SettingsPack[]>([]);
  let packing = $state(false);

  async function refreshPacks() {
    const list = await api.settingsPacks().catch(() => null);
    if (list) packs = list;
  }

  $effect(() => {
    void refreshPacks();
  });

  async function savePack() {
    packing = true;
    const list = await app.run(() => api.saveSettingsPack(packName.trim()));
    packing = false;
    if (list) {
      packs = list;
      toasts.show(`Saved ${packName.trim()}.`, "ok");
    }
  }

  async function loadPack(name: string) {
    const applied = await app.run(() => api.loadSettingsPack(name));
    if (!applied) return;
    app.apply(applied.status);
    await app.refreshInstalls();
    toasts.show(applied.note, "ok");
  }

  async function exportPack() {
    const wrote = await app.run(() => api.exportSettingsPack(packName.trim()));
    if (wrote) toasts.show("Settings file saved. Another launcher can import it.", "ok");
  }

  async function importPack() {
    const applied = await app.run(() => api.importSettingsPack());
    if (!applied) return;
    app.apply(applied.status);
    await app.refreshInstalls();
    await refreshPacks();
    toasts.show(applied.note, "ok");
  }

  async function deletePack(name: string) {
    const list = await app.run(() => api.deleteSettingsPack(name));
    if (list) packs = list;
  }

  async function save(choices: Choices) {
    const s = await app.run(() => api.setChoices(choices));
    if (s) app.apply(s);
  }

  async function pickGame() {
    const s = await app.run(() => api.chooseGame());
    if (s) {
      app.apply(s);
      if (s.game_ok) toasts.show("Game folder saved.", "ok");
    }
  }

  async function checkLauncher() {
    checking = true;
    await app.checkLauncher();
    checking = false;
  }

  const accents: { value: Accent; color: string }[] = [
    { value: "violet", color: "#8b7cf6" },
    { value: "pink", color: "#ec5fa4" },
    { value: "cyan", color: "#22b8cf" },
    { value: "lime", color: "#7cc84a" },
    { value: "amber", color: "#e8a33d" },
  ];
  const row = "grid grid-cols-[minmax(0,1fr)_auto] items-center gap-6 px-4 py-3.5 transition-colors duration-200 hover:bg-white/[0.03]";
</script>

<div class="page-glow h-full overflow-y-auto px-8 pt-8 pb-10">
  <h1 class="page-title flex items-center gap-3"><span class="icon-well"><Settings /></span>Settings</h1>
  <p class="mt-1 mb-6 text-muted">Saved here and kept after a restart. A build still starts the way its own script says. You can change that on the build's Settings tab.</p>

  {#if c}
    <h3 class="mb-3 eyebrow" data-jump="settings-game">Game</h3>
    <div class="mb-8 panel flex flex-col divide-y divide-line p-0!">
      <div class={row}>
        <div class="min-w-0">
          <p class="flex items-center gap-2 font-medium">
            Game folder
            {#if app.status?.game_ok}<CircleCheck class="size-4 text-ok" />{:else}<TriangleAlert class="size-4 text-warn" />{/if}
          </p>
          <p class="truncate text-xs text-muted selectable">{c.game_dir || "Not picked. The folder with the Xbox Series game files."}</p>
        </div>
        <div class="flex gap-2">
          {#if c.game_dir}<Button variant="ghost" onclick={() => void app.run(() => api.openGameDir())}><FolderOpen class="size-3.5" /></Button>{/if}
          <Button variant={app.status?.game_ok ? "secondary" : "primary"} onclick={() => void pickGame()}>{c.game_dir ? "Change…" : "Pick…"}</Button>
        </div>
      </div>
      <div class={row}>
        <div>
          <p class="font-medium">Console picture</p>
          <p class="text-xs text-muted">The default. A build can pick its own on its page.</p>
        </div>
        <Segmented
          label="Console picture"
          value={c.console}
          options={[
            { value: "series-s" as ConsoleKind, label: "Series S" },
            { value: "series-x" as ConsoleKind, label: "Series X" },
          ]}
          onChange={(v) => void save({ console: v })}
        />
      </div>
      <div class={row}>
        <div>
          <p class="font-medium">Controls</p>
          <p class="text-xs text-muted">The button prompts the game shows, for builds that read it.</p>
        </div>
        <Segmented
          label="Controls"
          value={c.controls}
          options={[
            { value: "mnk" as Controls, label: "Keyboard" },
            { value: "xbox" as Controls, label: "Xbox" },
            { value: "ps" as Controls, label: "PlayStation" },
          ]}
          onChange={(v) => void save({ controls: v })}
        />
      </div>
    </div>

    <h3 class="mb-3 eyebrow" data-jump="settings-setups">Setups</h3>
    <div class="mb-8 panel flex flex-col divide-y divide-line p-0!">
      <div class="px-4 py-3.5">
        <p class="font-medium">Save, load, or share</p>
        <p class="mt-1 max-w-2xl text-xs text-muted">
          A setup keeps the accent, the console picture, the controls, and every installed build's start, options and picture settings. The game folder stays on this PC. Export a file for someone else: their launcher applies it to the builds they have.
        </p>
        <div class="mt-3 flex flex-wrap items-center gap-2">
          <label class="field w-56">
            <input bind:value={packName} placeholder="Setup name" maxlength="48" class="min-w-0 flex-1 bg-transparent text-[13px] outline-none placeholder:text-faint" />
          </label>
          <Button variant="primary" busy={packing} disabled={!packName.trim()} onclick={() => void savePack()}>Save</Button>
          <Button variant="secondary" onclick={() => void exportPack()}><Download class="size-3.5" />Export</Button>
          <Button variant="secondary" onclick={() => void importPack()}><Upload class="size-3.5" />Import</Button>
        </div>
      </div>
    </div>
    {#if packs.length}
      <div class="mb-8 grid grid-cols-[repeat(auto-fill,minmax(300px,1fr))] gap-4">
        {#each packs as pack (pack.name)}
          <SavedCard
            title={pack.name}
            meta="{dateTimeOfEpoch(pack.saved)} · {pack.builds} {pack.builds === 1 ? 'build' : 'builds'}"
            primary="Load"
            onPrimary={() => void loadPack(pack.name)}
            onOpen={() => void app.run(() => api.openSaves(null, `setup:${pack.name}`))}
            onRemove={() => void deletePack(pack.name)}
          />
        {/each}
      </div>
    {:else}
      <p class="mb-8 text-sm text-muted">No saved setups yet.</p>
    {/if}

    <h3 class="mb-3 eyebrow" data-jump="settings-source">Building from source</h3>
    <div class="mb-8 panel flex flex-col divide-y divide-line p-0!">
      <div class={row}>
        <div>
          <p class="font-medium">Rust and Cargo</p>
          <p class="text-xs text-muted">{system.tools?.cargo ? system.tools.version || "Found" : "Needed only when a build has no Windows release."}</p>
        </div>
        {#if !system.tools}
          <span class="text-xs text-faint">Checking…</span>
        {:else if system.tools.cargo}
          <span class="text-xs text-ok">Ready</span>
        {:else}
          <Button variant="primary" onclick={() => void app.run(() => api.openUrl("https://rustup.rs/"))}>Download from rustup.rs<ExternalLink class="size-3.5" /></Button>
        {/if}
      </div>
      <div class={row}>
        <div>
          <p class="font-medium">C++ build tools</p>
          <p class="text-xs text-muted">The linker Rust uses. Install "Desktop development with C++".</p>
        </div>
        {#if !system.tools}
          <span class="text-xs text-faint">Checking…</span>
        {:else if system.tools.msvc}
          <span class="text-xs text-ok">Ready</span>
        {:else}
          <Button variant="primary" onclick={() => void app.run(() => api.openUrl("https://visualstudio.microsoft.com/visual-cpp-build-tools/"))}>Download from Microsoft<ExternalLink class="size-3.5" /></Button>
        {/if}
      </div>
    </div>

    <h3 class="mb-3 eyebrow" data-jump="settings-launcher">Launcher</h3>
    <div class="mb-8 panel flex flex-col divide-y divide-line p-0!">
      <div class={row}>
        <div>
          <p class="font-medium">Minimize while playing</p>
          <p class="text-xs text-muted">Off by default: the launcher stays open while the game runs. Turn this on to tuck the window away until the game closes.</p>
        </div>
        <Switch label="Minimize while playing" checked={c.minimize} onChange={(v) => void save({ minimize: v })} />
      </div>
      <div class={row}>
        <p class="font-medium">Accent</p>
        <div class="flex gap-2" role="radiogroup" aria-label="Accent">
          {#each accents as a (a.value)}
            <button
              type="button"
              role="radio"
              aria-checked={c.accent === a.value}
              aria-label={a.value}
              onclick={() => void save({ accent: a.value })}
              class="size-6 rounded-full border-2 transition-transform hover:scale-110 {c.accent === a.value ? 'border-fg' : 'border-transparent'}"
              style:background={a.color}
            ></button>
          {/each}
        </div>
      </div>
      <div class={row}>
        <div class="min-w-0">
          <p class="font-medium">Data folder</p>
          <p class="truncate text-xs text-muted selectable">{app.status?.root}</p>
        </div>
        <Button variant="ghost" onclick={() => void app.run(() => api.openRoot())}><FolderOpen class="size-3.5" />Open</Button>
      </div>
      <div class={row}>
        <div class="min-w-0">
          <p class="font-medium">Version {app.status?.version}</p>
          <p class="text-xs text-muted">
            {#if app.launcherUpdate?.available}
              <span class="text-accent-strong">{app.launcherUpdate.tag} is out</span> ({dateOf(app.launcherUpdate.published)}). {app.launcherUpdate.setup_url ? "Update now downloads its installer, checks it against GitHub's sha256, starts it and closes the launcher." : ""}
            {:else if app.launcherUpdate?.checked}
              Up to date.
            {:else if app.launcherUpdate?.error}
              Could not check: {app.launcherUpdate.error}
            {:else}
              Checks GitHub for a newer release.
            {/if}
          </p>
        </div>
        <div class="flex gap-2">
          {#if app.launcherUpdate?.available}
            {#if app.launcherUpdate.setup_url}
              <Button variant="primary" busy={app.updatingLauncher} onclick={() => void app.updateLauncher()}>Update now</Button>
            {/if}
            <Button variant={app.launcherUpdate.setup_url ? "ghost" : "primary"} onclick={() => void app.run(() => api.openUrl(app.launcherUpdate?.url ?? ""))}>Release page<ExternalLink class="size-3" /></Button>
          {/if}
          <Button busy={checking} onclick={() => void checkLauncher()}>Check now</Button>
        </div>
      </div>
    </div>
  {/if}
</div>
