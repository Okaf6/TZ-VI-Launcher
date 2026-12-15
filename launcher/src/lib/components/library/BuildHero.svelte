<script lang="ts">
  import { DropdownMenu } from "bits-ui";
  import { Play, Square, MoreHorizontal, FolderOpen, FileText, Gauge, Trash2, ArrowUpCircle, Info, ExternalLink, Code, Puzzle, ScrollText, LifeBuoy, Zap, Box } from "@lucide/svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { toasts } from "$lib/stores/toast.svelte";
  import { duration, nowSeconds } from "$lib/services/format";
  import { isLarp, shaderHeapMb } from "$lib/services/builds";
  import { repoPage } from "$lib/services/portwatch";
  import { system } from "$lib/stores/system.svelte";
  import { jobs } from "$lib/stores/jobs.svelte";
  import { changes } from "$lib/stores/changes.svelte";
  import type { ConsoleKind, Install, ShaderStatus } from "$lib/types";
  import Button from "$lib/components/ui/Button.svelte";
  import Badge from "$lib/components/ui/Badge.svelte";
  import Segmented from "$lib/components/ui/Segmented.svelte";
  import { installArt } from "$lib/stores/images.svelte";
  import Cover from "$lib/components/ui/Cover.svelte";
  import Confirm from "$lib/components/ui/Confirm.svelte";

  interface Props {
    inst: Install;
    /** Centered launch, sitting on the build's picture. */
    dock?: boolean;
  }
  let { inst, dock = false }: Props = $props();

  let confirmRemove = $state(false);
  let now = $state(nowSeconds());
  let shaders = $state<ShaderStatus | null>(null);
  let thenPlay = $state(false);

  $effect(() => {
    void inst.id;
    void changes.shaders;
    let on = true;
    void api.shaderStatus(inst.id).then((s) => {
      if (on) shaders = s;
    }).catch(() => undefined);
    return () => {
      on = false;
    };
  });

  $effect(() => {
    if (!thenPlay) return;
    const id = inst.id;
    return jobs.onFinish((e) => {
      if (e.id !== `shaders-${id}`) return;
      thenPlay = false;
      if (e.ok) void app.play(id);
    });
  });

  async function prepareOnly() {
    app.openBuild(inst.id, "overview");
    const id = await app.run(() => api.shaderPrepare(inst.id));
    if (id) jobs.begin(id, "Preparing shaders");
  }

  async function prepareThenPlay() {
    app.openBuild(inst.id, "overview");
    const id = await app.run(() => api.shaderPrepare(inst.id));
    if (!id) return;
    thenPlay = true;
    jobs.begin(id, "Preparing shaders, then starting");
  }

  const canPrepare = $derived(shaders?.kind === "preload" || shaders?.kind === "prepare");
  const preparing = $derived(jobs.running(`shaders-${inst.id}`));
  const running = $derived(app.running === inst.id);
  const otherRunning = $derived(!!app.running && app.running !== inst.id);
  const update = $derived(app.updates[inst.id]);
  const consoleKind = $derived<ConsoleKind>(inst.prefs.console || app.status?.config.console || "series-s");
  const larp = $derived(isLarp(inst));
  const art = $derived(installArt(inst.id, inst.repo));

  $effect(() => {
    if (!running) return;
    const t = window.setInterval(() => (now = nowSeconds()), 1000);
    return () => window.clearInterval(t);
  });

  async function setConsole(c: ConsoleKind) {
    const i = await app.run(() => api.setLaunch({ id: inst.id, launch: inst.launch, exe: inst.exe, args: inst.args, prefs: { ...inst.prefs, console: c } }));
    if (i) app.replaceInstall(i);
  }

  async function remove() {
    const ok = await app.run(() => api.uninstall(inst.id));
    if (ok === null) return;
    toasts.show(`${inst.name} was uninstalled.`, "ok");
    await app.refreshInstalls();
    await app.refreshStatus();
    app.open("library");
  }

  const item = "flex h-8 cursor-default items-center gap-2.5 rounded-md px-2.5 text-[13px] outline-none transition-colors data-highlighted:bg-accent/18 data-disabled:opacity-40";
</script>

<section class={dock ? "flex flex-col items-center px-6 pb-10 text-center" : "flex flex-wrap items-center gap-4 border-b border-line px-6 py-4"}>
  {#if !dock}<Cover name={inst.name} {art} class="size-14 shrink-0 rounded-xl" />{/if}
  <div class={dock ? "flex flex-col items-center" : "min-w-0 flex-1"}>
    <div class="flex flex-wrap items-center gap-2 {dock ? 'justify-center' : ''}">
      <h1 class="{dock ? 'text-[32px]' : 'truncate text-[18px]'} leading-none font-semibold tracking-tight">{inst.name}</h1>
      {#if running}<Badge tone="ok"><span class="live-dot size-1.5 rounded-full bg-ok"></span>{duration(now - (app.status?.started ?? now))}</Badge>{/if}
      {#if update?.available}
        <button type="button" onclick={() => app.showDetails(inst.id)} title="Open its releases to update">
          <Badge tone="accent"><ArrowUpCircle class="size-3" />{update.latest}</Badge>
        </button>
      {/if}
      {#if inst.kind === "source"}<Badge><Code class="size-3" />Source</Badge>{/if}
      {#if inst.kind === "import"}<Badge>Imported</Badge>{/if}
    </div>
    <p class="{dock ? 'mt-2 justify-center text-[13px] text-white/75' : 'mt-1.5 text-[12px] text-muted'} flex min-w-0 items-center gap-2">
      <span>{running ? "Playing" : "Ready"} · {inst.version}</span>
      {#if inst.repo}
        <button type="button" class="flex min-w-0 items-center gap-1 truncate hover:text-fg" onclick={() => void app.run(() => api.openUrl(repoPage(inst.repo)))}>
          {inst.repo}<ExternalLink class="size-3" />
        </button>
      {/if}
    </p>
  </div>

  <div class="flex flex-wrap items-center gap-2 {dock ? 'mt-5 flex-col justify-center' : ''}">
      <div title="Which console the game thinks it runs on. Series S is lighter on the card.">
        <Segmented
          label="Console"
          value={consoleKind}
          disabled={running}
          options={[
            { value: "series-s" as ConsoleKind, label: "Series S" },
            { value: "series-x" as ConsoleKind, label: "Series X" },
          ]}
          onChange={(v) => void setConsole(v)}
        />
      </div>

      {#if running}
        <Button variant="danger" onclick={() => void app.stop()}><Square class="size-4" />Stop</Button>
      {:else}
        <Button
          variant="primary"
          class={dock ? "order-first h-12 w-72 rounded-xl text-[15px]" : "min-w-24"}
          busy={app.starting === inst.id}
          disabled={otherRunning}
          title={otherRunning ? "Another build is running" : undefined}
          onclick={() => void app.play(inst.id)}
        >
          {#if app.starting !== inst.id}<Play class="size-4 fill-current" />{/if}Play
        </Button>
        {#if canPrepare}
          <Button
            variant="secondary"
            busy={preparing}
            disabled={otherRunning || running}
            onclick={() => void prepareOnly()}
          >
            {#if !preparing}<Box class="size-4" />{/if}Prepare shaders
          </Button>
        {/if}
      {/if}

      <DropdownMenu.Root>
        <DropdownMenu.Trigger class="press grid size-9 place-items-center rounded-lg border border-line text-muted transition-colors hover:bg-white/5 hover:text-fg" aria-label="More">
          <MoreHorizontal class="size-4" />
        </DropdownMenu.Trigger>
        <DropdownMenu.Portal>
          <DropdownMenu.Content align="end" sideOffset={6} class="z-50 w-64 rounded-lg glass-pop p-1 animate-pop-in">
            {#if larp || inst.mods.length}
              <DropdownMenu.Item class={item} disabled={running || otherRunning} onSelect={() => void app.play(inst.id, true)}><Puzzle class="size-4 text-muted" />Play without mods</DropdownMenu.Item>
              <DropdownMenu.Separator class="my-1 h-px bg-line" />
            {/if}
            {#if canPrepare && !shaders?.prepared}
              <DropdownMenu.Item class={item} disabled={running || otherRunning || thenPlay} onSelect={() => void prepareThenPlay()}><Zap class="size-4 text-muted" />Prepare shaders, then start</DropdownMenu.Item>
            {/if}
            <DropdownMenu.Item class={item} onSelect={() => void app.run(() => api.openBuild(inst.id, "app"))}><FolderOpen class="size-4 text-muted" />Open the build's folder</DropdownMenu.Item>
            <DropdownMenu.Item class={item} onSelect={() => void app.run(() => api.openBuild(inst.id, "logs"))}><FileText class="size-4 text-muted" />Open its logs</DropdownMenu.Item>
            {#if inst.kind === "source"}
              <DropdownMenu.Item class={item} onSelect={() => void app.run(() => api.openBuild(inst.id, "src"))}><Code class="size-4 text-muted" />Open its source</DropdownMenu.Item>
            {/if}
            <DropdownMenu.Item class={item} onSelect={() => app.showDetails(inst.id)}><Info class="size-4 text-muted" />Releases and updates</DropdownMenu.Item>
            {#if inst.kind === "release"}
              <DropdownMenu.Item class={item} onSelect={() => void app.showNotes(inst.id)}><ScrollText class="size-4 text-muted" />Release notes</DropdownMenu.Item>
            {/if}
            <DropdownMenu.Item class={item} onSelect={() => app.open("crash")}><LifeBuoy class="size-4 text-muted" />Crash helper</DropdownMenu.Item>
            {#if larp}
              <DropdownMenu.Separator class="my-1 h-px bg-line" />
              <DropdownMenu.Item
                class={item}
                onSelect={async () => {
                  const mb = shaderHeapMb(system.info?.vram_gb);
                  const ok = await app.run(() => api.nvProfile(inst.id, mb));
                  if (ok !== null) toasts.show(`Windows asks for Administrator, then sets the shader heap to ${mb === 2048 ? "2 GB" : "1 GB"} for this card.`, "ok");
                }}><Gauge class="size-4 text-muted" />NVIDIA fix: bigger shader cache</DropdownMenu.Item
              >
            {/if}
            <DropdownMenu.Separator class="my-1 h-px bg-line" />
            <DropdownMenu.Item class="{item} text-bad" disabled={running} onSelect={() => (confirmRemove = true)}><Trash2 class="size-4" />Uninstall…</DropdownMenu.Item>
          </DropdownMenu.Content>
        </DropdownMenu.Portal>
      </DropdownMenu.Root>
  </div>
</section>

<Confirm
  bind:open={confirmRemove}
  title="Uninstall {inst.name}?"
  body="This deletes the build's files, mods, logs and options. Your saves are kept in the launcher's saves folder and come back if you install it again. Your game folder is not touched."
  action="Uninstall"
  danger
  onConfirm={() => void remove()}
/>
