<script lang="ts">
  import { FolderOpen, FolderInput, RotateCcw, Archive, Check, Save, Users, Layers, FileArchive, FileInput, Radar, Download } from "@lucide/svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { changes } from "$lib/stores/changes.svelte";
  import { toasts } from "$lib/stores/toast.svelte";
  import { bytes, dateTimeOfEpoch } from "$lib/services/format";
  import type { SaveInfo, SaveSlot, SaveSource, SavesView } from "$lib/types";
  import { ago } from "$lib/services/format";
  import { currentStory, place } from "$lib/services/story";
  import KeptSaveCard from "$lib/components/saves/KeptSaveCard.svelte";
  import Sheet from "$lib/components/ui/Sheet.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import Badge from "$lib/components/ui/Badge.svelte";
  import Confirm from "$lib/components/ui/Confirm.svelte";
  import Cover from "$lib/components/ui/Cover.svelte";
  import Empty from "$lib/components/ui/Empty.svelte";

  const build = $derived(app.selected?.id ?? "");
  let view = $state<SavesView | null>(null);
  let busy = $state(false);
  let pending = $state<SaveInfo | null>(null);
  let mode = $state<"use" | "drop">("use");
  let confirmOpen = $state(false);
  let keepName = $state("");
  let sourcesOpen = $state(false);
  let sources = $state<SaveSource[] | null>(null);
  let importing = $state<string | null>(null);
  let rewind = $state<SaveSlot | null>(null);
  let rewindOpen = $state(false);

  async function rename(s: SaveInfo, name: string): Promise<boolean> {
    const v = await app.run(() => api.saveRename(s.id, name, build || null));
    if (!v) return false;
    view = v;
    return true;
  }

  async function exportSave(id: string) {
    const done = await app.run(() => api.saveExport(id, build || null));
    if (done) toasts.show("The save was written to the zip.", "ok");
  }

  async function picture(s: SaveInfo, clear: boolean) {
    const v = await app.run(() => api.savePicture(s.id, clear, build || null));
    if (v) view = v;
  }

  async function copyOnto(s: SaveInfo, id: string) {
    const name = app.installs.find((i) => i.id === id)?.name ?? id;
    const v = await app.run(() => api.saveApply(s.id, id));
    if (!v) return;
    view = await app.run(() => api.saves(build || null));
    if (view) toasts.show(`Copied onto ${name}. What was there is in that build's backups.`, "ok");
  }

  async function importWith(fn: () => Promise<SavesView>, what: string) {
    const before = view?.kept.length ?? 0;
    importing = what;
    const v = await app.run(fn);
    importing = null;
    if (!v) return;
    view = v;
    if (v.kept.length > before) toasts.show("Imported. It is under Your saves.", "ok");
  }

  async function scan() {
    sourcesOpen = true;
    sources = null;
    sources = (await app.run(() => api.saveSources())) ?? [];
  }

  const shared = $derived(!!view?.custom);
  const buildName = $derived(app.installs.find((i) => i.id === build)?.name ?? build);
  const where = $derived(shared ? "the shared save folder" : buildName);
  const canUse = $derived(shared || !!build);

  async function load() {
    view = await app.run(() => api.saves(build || null));
  }

  $effect(() => {
    void build;
    void changes.saves;
    void load();
  });

  /** The slots worth showing: no profile, no settings, each title once. */
  function stories(slots: SaveSlot[]): string[] {
    const seen = new Set<string>();
    const out: string[] = [];
    for (const s of slots) {
      if (s.name === "Player" || s.name === "SettingsProfileSettings") continue;
      const t = s.title.replace(/^\(Autosave\)\s*/, "") || s.name;
      if (!seen.has(t)) {
        seen.add(t);
        out.push(t);
      }
    }
    return out;
  }
  const latest = (slots: SaveSlot[]) => currentStory(slots).title || null;
  const pctLabel = (n: number) => (Number.isInteger(n) ? `${n}%` : `${n.toFixed(1)}%`);
  const points = $derived(
    (view?.current ?? [])
      .filter((s) => s.name.startsWith("SARC"))
      .sort((a, b) => b.at - a.at)
      .slice(0, 6),
  );

  async function usePoint() {
    const s = rewind;
    if (!s) return;
    busy = true;
    const v = await app.run(() => api.saveUseSlot(build || null, s.name));
    busy = false;
    if (v) {
      view = v;
      toasts.show(`${s.title.replace(/^\(Autosave\)\s*/, "")} is the autosave now. It loads the next time you play.`, "ok");
    }
  }
  const slotCount = (slots: SaveSlot[]) => slots.filter((s) => s.name.startsWith("SARC")).length;

  function ask(s: SaveInfo) {
    pending = s;
    mode = "use";
    confirmOpen = true;
  }

  function askDrop(s: SaveInfo) {
    pending = s;
    mode = "drop";
    confirmOpen = true;
  }

  async function keep() {
    const name = keepName.trim();
    if (!name) return;
    busy = true;
    const v = await app.run(() => api.saveKeep(name, build || null));
    busy = false;
    if (v) {
      view = v;
      keepName = "";
      toasts.show(`“${name}” is under Your saves. Use it any time.`, "ok");
    }
  }

  async function apply() {
    const s = pending;
    if (!s) return;
    busy = true;
    const v = await app.run(() => (mode === "drop" ? api.saveForget(s.id, build || null) : api.saveApply(s.id, build || null)));
    busy = false;
    if (v) {
      view = v;
      if (mode === "drop") toasts.show(`“${s.name}” removed from Your saves.`, "ok");
      else toasts.show(`${s.id.startsWith("backup:") ? "Backup restored" : s.name} in ${where}. It loads the next time you play.`, "ok");
    }
  }

  async function chooseFolder() {
    const v = await app.run(() => api.chooseSaveDir(build || null));
    if (v) {
      view = v;
      await app.refreshStatus();
      if (v.custom) toasts.show("Every build now uses this save folder.", "ok");
    }
  }

  async function resetFolder() {
    const v = await app.run(() => api.resetSaveDir(build || null));
    if (v) {
      view = v;
      await app.refreshStatus();
      toasts.show("Each build uses its own save folder again. The shared saves were copied into each build.", "ok");
    }
  }

  const confirmBody = $derived.by(() => {
    const s = pending;
    if (!s) return "";
    if (mode === "drop") return `“${s.name}” leaves Your saves. What is in the game now stays.`;
    const first = s.id.startsWith("backup:")
      ? `This puts the backup from ${dateTimeOfEpoch(s.at)} back in ${where}.`
      : s.kind === "full"
        ? `This replaces the saves in ${where} with “${s.name}”. Your game settings stay.`
        : `This puts “${s.name}” in ${where}, in ${slotCount(s.slots) === 1 ? "its one save slot" : "its save slots"}. Your other slots stay.`;
    return `${first} What is there now is copied to Your backups first, so you can go back.`;
  });
</script>

<div class="page-glow h-full overflow-y-auto">
  <div class="px-8 pt-8 pb-10 2xl:px-12">
    <div class="mb-6 flex items-end gap-4">
      <div class="flex-1">
        <h1 class="page-title flex items-center gap-3"><span class="icon-well"><Save /></span>Saves</h1>
        <p class="mt-1 text-muted">Start from any point in the story. Using a save backs up what was there first.</p>
      </div>
    </div>

    <!-- Where saves go -->
    <section class="panel rise mb-8 grid grid-cols-[minmax(0,1fr)_minmax(0,1fr)] gap-6 p-5 max-lg:grid-cols-1">
      <div class="min-w-0">
        <p class="eyebrow mb-2">Where saves go</p>
        {#if shared}
          <p class="flex items-center gap-2 font-medium"><Users class="size-4 text-accent-strong" />One folder for every build</p>
          <p class="mt-1 truncate text-xs text-muted selectable" title={view?.custom}>{view?.custom}</p>
          <p class="mt-2 text-xs text-faint">Each build's save folder is linked to it when you press Play, so every build sees the same saves.</p>
          <div class="mt-4 flex flex-wrap gap-2">
            <Button size="sm" onclick={() => void app.run(() => api.openSaves(null))}><FolderOpen class="size-3.5" />Open</Button>
            <Button size="sm" variant="ghost" onclick={() => void chooseFolder()}><FolderInput class="size-3.5" />Change…</Button>
            <Button size="sm" variant="ghost" onclick={() => void resetFolder()}><RotateCcw class="size-3.5" />Use each build's own</Button>
          </div>
        {:else}
          <p class="flex items-center gap-2 font-medium"><Layers class="size-4 text-accent-strong" />{buildName ? `${buildName} keeps its own saves` : "Each build keeps its own saves"}</p>
          {#if build}
            <div class="mt-3">
              <Button size="sm" onclick={() => void app.run(() => api.openSaves(build))}><FolderOpen class="size-3.5" />Open this save folder</Button>
            </div>
            <p class="mt-2 truncate text-xs text-faint selectable" title={view?.target}>{view?.target}</p>
          {:else}
            <p class="mt-1 text-xs text-muted">Install a build first, or pick one save folder for all builds.</p>
          {/if}
          <div class="mt-4">
            <Button size="sm" variant="ghost" onclick={() => void chooseFolder()}><FolderInput class="size-3.5" />Use one folder for all builds…</Button>
          </div>
        {/if}
      </div>

      <div class="min-w-0">
        <p class="eyebrow mb-2">In it now</p>
        {#if !canUse}
          <p class="text-xs text-muted">Nothing picked yet.</p>
        {:else if view && slotCount(view.current) === 0}
          <p class="font-medium">No saves</p>
          <p class="mt-1 text-xs text-muted">The game starts a new story. Pick a save below to start further in.</p>
        {:else if view}
          {@const now = currentStory(view.current)}
          {#if now.at || now.pct != null}
            {@const shown = now.pct ?? now.at?.pct}
            <div class="chapter relative mb-3 h-28 overflow-hidden rounded-lg" style="--hue: {now.at ? (now.at.chapter * 57) % 360 : 260}">
              <span class="absolute -right-1 -bottom-6 font-display text-[96px] leading-none font-bold text-white/10 select-none">{now.at ? now.at.chapter : "?"}</span>
              <div class="absolute top-3 left-4">
                <p class="text-[10px] font-bold tracking-[0.16em] text-white/60 uppercase">{now.at ? `Chapter ${now.at.chapter}` : "Save"}</p>
                <p class="mt-1 font-display text-[20px] leading-none font-bold tracking-wide text-white uppercase">{now.title || "In the game"}</p>
              </div>
              {#if shown != null}
                <div class="absolute inset-x-4 bottom-3">
                  <div class="flex items-center justify-between text-[10px] font-bold tracking-[0.1em] text-white/60 uppercase">
                    <span>{now.at ? `Mission ${now.at.index} of ${now.at.total}` : "Story"}</span><span>{pctLabel(shown)}</span>
                  </div>
                  <div class="mt-1 h-1 overflow-hidden rounded-full bg-white/15"><div class="h-full rounded-full bg-white/80" style:width="{Math.min(100, shown)}%"></div></div>
                </div>
              {/if}
            </div>
          {:else if now.title}
            <p class="font-medium">Last autosave: {now.title}</p>
          {/if}
          <p class="mt-1 text-xs text-muted">{slotCount(view.current)} save {slotCount(view.current) === 1 ? "slot" : "slots"}</p>
          <Button class="mt-3" size="sm" variant="ghost" onclick={() => void app.run(() => api.openSaves(shared ? null : build || null))}><FolderOpen class="size-3.5" />Open the save folder</Button>
          <div class="mt-3 flex flex-wrap gap-1.5">
            {#each stories(view.current).slice(0, 10) as t (t)}<span class="rounded-md bg-surface-3 px-2 py-0.5 text-[11px] text-muted">{t}</span>{/each}
          </div>
          <form class="mt-4 flex flex-wrap items-center gap-2" onsubmit={(e) => { e.preventDefault(); void keep(); }}>
            <input
              class="h-8 w-52 rounded-md bg-surface-3 px-2.5 text-[13px] outline-none ring-1 ring-inset ring-line placeholder:text-faint focus:ring-accent"
              placeholder="Name this save"
              maxlength="40"
              bind:value={keepName}
              disabled={busy}
            />
            <Button size="sm" type="submit" disabled={busy || !keepName.trim()}><Save class="size-3.5" />Keep this save</Button>
            <Button size="sm" variant="ghost" type="button" disabled={busy} onclick={() => void exportSave("current")}><FileArchive class="size-3.5" />Export as a zip…</Button>
          </form>
        {/if}
      </div>
    </section>

    {#if points.length}
      <div class="mb-3 flex items-baseline gap-3">
        <h2 class="eyebrow flex-1">Recent saves in the game</h2>
        <span class="text-xs text-faint">Putting one back copies what is there now into Your backups first.</span>
      </div>
      <div class="mb-10 grid grid-cols-[repeat(auto-fill,minmax(220px,1fr))] gap-3">
        {#each points as s, k (s.name)}
          {@const title = s.title.replace(/^\(Autosave\)\s*/, "")}
          {@const at = place(title)}
          {@const shown = s.pct ?? at?.pct}
          {@const newest = k === 0}
          <article class="panel flex flex-col overflow-hidden p-0!" style="--hue: {at ? (at.chapter * 57) % 360 : 260}">
            <div class="chapter relative h-28">
              <span class="absolute -right-1 -bottom-6 font-display text-[96px] leading-none font-bold text-white/10 select-none">{at ? at.chapter : "?"}</span>
              <div class="absolute inset-x-3 top-3">
                <p class="text-[10px] font-bold tracking-[0.16em] text-white/60 uppercase">{at ? `Chapter ${at.chapter}` : "Save"}</p>
                <p class="mt-1 truncate font-display text-[18px] leading-tight font-bold tracking-wide text-white uppercase">{title || s.name}</p>
              </div>
              {#if shown != null}
                <div class="absolute inset-x-3 bottom-2.5">
                  <div class="mb-1 text-right text-[10px] font-bold tracking-[0.1em] text-white/60">{pctLabel(shown)}</div>
                  <div class="h-1 overflow-hidden rounded-full bg-white/15"><div class="h-full rounded-full bg-white/80" style:width="{Math.min(100, shown)}%"></div></div>
                </div>
              {/if}
            </div>
            <div class="flex flex-col gap-2 p-3">
              <p class="text-[11px] text-faint">{s.at ? dateTimeOfEpoch(s.at) : ""}{s.title.startsWith("(Autosave)") ? " · autosave" : ""}</p>
              <Button size="sm" variant={newest ? "ghost" : "primary"} disabled={busy || newest && s.title.startsWith("(Autosave)")} onclick={() => { rewind = s; rewindOpen = true; }}>
                {newest && s.title.startsWith("(Autosave)") ? "In the game now" : "Put this back"}
              </Button>
            </div>
          </article>
        {/each}
      </div>
    {/if}

    <!-- Saves the player kept -->
    <div class="mb-3 flex flex-wrap items-center gap-2">
      <h2 class="eyebrow flex-1">Your saves {#if view?.kept.length}<span class="ml-1 text-faint">{view.kept.length}</span>{/if}</h2>
      <Button size="sm" variant="ghost" busy={importing === "zip"} disabled={!!importing} onclick={() => void importWith(() => api.saveImportZip(build || null), "zip")}><FileInput class="size-3.5" />Import a zip…</Button>
      <Button size="sm" variant="ghost" busy={importing === "dir"} disabled={!!importing} onclick={() => void importWith(() => api.saveImportDir(build || null), "dir")}><FolderInput class="size-3.5" />Import a folder…</Button>
      <Button size="sm" disabled={!!importing} onclick={() => void scan()}><Radar class="size-3.5" />From other launchers</Button>
    </div>
    {#if !view?.kept.length}
      <p class="mb-10 text-sm text-muted">Nothing kept yet. Name the save that is in the game now, above, and it stays here.</p>
    {:else}
      <div class="mb-10 grid grid-cols-[repeat(auto-fill,minmax(300px,1fr))] gap-4">
        {#each view.kept as s, k (s.id)}
          {@const list = stories(s.slots)}
          {@const l = latest(s.slots)}
          <KeptSaveCard
            save={s}
            index={k}
            latest={l}
            meta="{dateTimeOfEpoch(s.at)} · {slotCount(s.slots)} {slotCount(s.slots) === 1 ? 'slot' : 'slots'} · {bytes(s.size)}"
            tags={list}
            disabled={!canUse || busy}
            onUse={() => ask(s)}
            onOpen={() => void app.run(() => api.openSaves(null, s.id))}
            onRemove={() => askDrop(s)}
            onRename={(n) => rename(s, n)}
            onExport={() => void exportSave(s.id)}
            onPicture={(clear) => void picture(s, clear)}
            copyTo={shared ? [] : app.installs.filter((i) => i.id !== build).map((i) => ({ id: i.id, name: i.name }))}
            onCopy={(id) => void copyOnto(s, id)}
          />
        {/each}
      </div>
    {/if}

    <!-- Built-in saves -->
    <div class="mb-3 flex items-baseline gap-3">
      <h2 class="eyebrow flex-1">Saves that come with the launcher</h2>
      {#if view}<span class="text-xs text-faint">{view.builtin.length} saves</span>{/if}
    </div>
    {#if view && view.builtin.length === 0}
      <Empty title="No saves in this launcher" body="This copy of the launcher was built without its saves." />
    {:else}
      <div class="mb-10 grid grid-cols-[repeat(auto-fill,minmax(300px,1fr))] gap-4">
        {#each view?.builtin ?? [] as s, k (s.id)}
          {@const list = stories(s.slots)}
          {@const l = latest(s.slots)}
          <article class="group panel lift rise flex flex-col overflow-hidden p-0! hover:border-line-strong" style="--i: {k + 1}" data-jump="save-{s.id}">
            <div class="relative h-20 overflow-hidden">
              <Cover name={s.name} title class="absolute inset-0 transition-transform duration-700 ease-[var(--ease-out)] group-hover:scale-110" />
              <div class="absolute inset-0 bg-linear-to-t from-card via-card/80 to-black/45"></div>
              <span class="absolute top-3 left-3">
                {#if s.kind === "full"}<Badge>Whole save</Badge>{:else}<Badge tone="accent">Adds {slotCount(s.slots)} {slotCount(s.slots) === 1 ? "slot" : "slots"}</Badge>{/if}
              </span>
            </div>
            <div class="flex flex-1 flex-col gap-3 px-4 pt-1 pb-4">
              <div>
                <h3 class="font-display text-[18px] leading-tight font-bold tracking-wide uppercase">{s.name}</h3>
                <p class="mt-0.5 text-xs text-muted">{s.about}</p>
              </div>
              {#if l}<p class="text-xs"><span class="text-faint">Continues from</span> <span class="font-medium">{l}</span></p>{/if}
              <div class="flex flex-wrap gap-1.5">
                {#each list.slice(0, 5) as t (t)}<span class="rounded-md bg-surface-3 px-2 py-0.5 text-[11px] text-muted">{t}</span>{/each}
                {#if list.length > 5}<span class="rounded-md px-1 py-0.5 text-[11px] text-faint" title={list.slice(5).join(", ")}>+{list.length - 5} more</span>{/if}
              </div>
              <div class="mt-auto flex items-center gap-2 pt-1">
                <span class="flex-1 text-[11px] text-faint">{slotCount(s.slots)} {slotCount(s.slots) === 1 ? "slot" : "slots"} · {bytes(s.size)}</span>
                <Button size="sm" variant="primary" disabled={!canUse || busy} title={canUse ? undefined : "Install a build or pick a save folder first"} onclick={() => ask(s)}>
                  <Save class="size-3.5" />Use this save
                </Button>
              </div>
            </div>
          </article>
        {/each}
      </div>
    {/if}

    <!-- Backups -->
    <div class="mb-3 flex items-center gap-3">
      <h2 class="eyebrow flex-1">Your backups</h2>
      <Button size="sm" variant="ghost" onclick={() => void app.run(() => api.openSaves(null, "backups"))}><Archive class="size-3.5" />Open the backups folder</Button>
    </div>
    {#if !view?.backups.length}
      <Empty title="No backups yet" body="Each time you use a save, the saves that were there are kept here first." />
    {:else}
      <div class="panel flex flex-col p-0!">
        {#each view.backups as b (b.id)}
          {@const l = latest(b.slots)}
          <div class="flex items-center gap-4 px-4 py-3">
            <Check class="size-4 shrink-0 text-faint" />
            <div class="min-w-0 flex-1">
              <p class="truncate text-[13px] font-medium">{l ? `At ${l}` : `${slotCount(b.slots)} save slots`}</p>
              <p class="truncate text-xs text-faint">{dateTimeOfEpoch(b.at)} · from {b.name} · {slotCount(b.slots)} {slotCount(b.slots) === 1 ? "slot" : "slots"} · {bytes(b.size)}</p>
            </div>
            <Button size="sm" variant="ghost" onclick={() => void exportSave(b.id)} aria-label="Export as a zip"><FileArchive class="size-3.5" /></Button>
            <Button size="sm" variant="ghost" onclick={() => void app.run(() => api.openSaves(null, b.id))}><FolderOpen class="size-3.5" />Open</Button>
            <Button size="sm" disabled={!canUse || busy} onclick={() => ask(b)}><RotateCcw class="size-3.5" />Restore</Button>
          </div>
        {/each}
      </div>
    {/if}
  </div>
</div>

<Confirm
  bind:open={confirmOpen}
  title={mode === "drop" ? `Remove “${pending?.name ?? ""}”?` : pending?.id.startsWith("backup:") ? "Restore this backup?" : `Use “${pending?.name ?? ""}”?`}
  body={confirmBody}
  danger={mode === "drop"}
  action={mode === "drop" ? "Remove" : pending?.id.startsWith("backup:") ? "Restore" : "Use this save"}
  onConfirm={() => void apply()}
/>

<Confirm
  bind:open={rewindOpen}
  title="Put this save back?"
  body="{rewind ? rewind.title.replace(/^\(Autosave\)\s*/, '') : 'This save'} becomes the autosave, so the game loads it next. What is in the game now is copied to Your backups first. The other slots stay."
  action="Put it back"
  onConfirm={() => void usePoint()}
/>

<Sheet bind:open={sourcesOpen} title="Saves from other launchers" description="Game saves other launchers and builds keep on this PC. Importing copies one into Your saves; the original stays." width="w-[620px]">
  {#if sources === null}
    <div class="flex flex-col gap-2">{#each [0, 1, 2] as n (n)}<div class="h-16 skeleton rounded-lg"></div>{/each}</div>
    <p class="mt-3 text-xs text-faint">Looking under %LOCALAPPDATA% and %APPDATA%…</p>
  {:else if !sources.length}
    <Empty title="None found" body="No other launcher on this PC keeps game saves where the launcher looks. Use Import a folder… to pick one yourself." />
  {:else}
    <div class="flex flex-col gap-2">
      {#each sources as s (s.path)}
        {@const l = latest(s.slots)}
        <div class="panel flex items-center gap-3 p-3.5">
          <span class="icon-well"><Download /></span>
          <div class="min-w-0 flex-1">
            <p class="truncate text-[13px] font-semibold">{s.label}{#if l}<span class="font-normal text-muted"> · {l}</span>{/if}</p>
            <p class="truncate text-[11px] text-faint selectable" title={s.path}>{s.path}</p>
            <p class="text-[11px] text-faint">{slotCount(s.slots)} {slotCount(s.slots) === 1 ? "slot" : "slots"}{s.at ? ` · changed ${ago(s.at)}` : ""}</p>
          </div>
          <Button size="sm" variant="primary" busy={importing === s.path} disabled={!!importing} onclick={() => void importWith(() => api.saveImportSource(s.path, build || null), s.path)}>Import</Button>
        </div>
      {/each}
    </div>
  {/if}
</Sheet>

<style>
  .chapter {
    background:
      radial-gradient(120% 90% at 0% 0%, hsl(var(--hue) 70% 42% / 0.85), transparent 60%),
      radial-gradient(100% 120% at 100% 100%, hsl(calc(var(--hue) + 40) 75% 30% / 0.9), transparent 55%),
      linear-gradient(135deg, hsl(var(--hue) 40% 14%), hsl(calc(var(--hue) + 30) 45% 9%));
  }
</style>
