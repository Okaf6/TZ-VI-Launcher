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
  import { installArt, images } from "$lib/stores/images.svelte";
  import Cover from "$lib/components/ui/Cover.svelte";
  import Confirm from "$lib/components/ui/Confirm.svelte";

  interface Props {
    inst: Install;
  }
  let { inst }: Props = $props();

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
  const artSrc = $derived(images.get(art));
  /** A square picture (an avatar or logo) sits beside the name, not floating on the art. */
  let square = $state(false);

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

<section class="@container relative min-h-44 shrink-0 overflow-hidden">
  <!-- The art fades out at the bottom into the stage, so the page runs on under it. -->
  <div class="absolute inset-0 [mask-image:linear-gradient(to_bottom,black_55%,transparent)]">
    <Cover name={inst.name} {art} title tile={false} onShape={(w) => (square = !w)} class="ken-burns absolute inset-0" />
  </div>
  <div class="hero-veil absolute inset-0 bg-linear-to-r from-black/75 via-black/45 to-black/25"></div>
  <div class="absolute inset-x-0 bottom-0 h-28 bg-linear-to-t from-[var(--stage)] to-transparent"></div>
  <span class="shine-once"></span>

  <div class="relative flex flex-col gap-4 px-6 py-5 @[720px]:flex-row @[720px]:items-end @[720px]:px-8">
    {#if square && artSrc}
      <div class="relative size-16 shrink-0 animate-[rise_600ms_var(--ease-out)_both] overflow-hidden rounded-xl shadow-[0_18px_40px_-14px_rgb(0_0_0/0.9)] ring-1 ring-white/20">
        <img src={artSrc} alt="" class="size-full object-cover" />
        <div class="absolute inset-0 bg-linear-to-tr from-black/20 via-transparent to-white/12"></div>
      </div>
    {/if}
    <div class="min-w-0 w-full flex-1 animate-[rise_600ms_var(--ease-out)_both]">
      <div class="flex flex-wrap items-center gap-2">
        {#if running}<Badge tone="ok"><span class="live-dot size-1.5 rounded-full bg-ok"></span>Running {duration(now - (app.status?.started ?? now))}</Badge>{/if}
        {#if update?.available}
          <button type="button" onclick={() => app.showDetails(inst.id)} title="Open its releases to update">
            <Badge tone="accent"><ArrowUpCircle class="size-3" />{update.latest} is out</Badge>
          </button>
        {/if}
        {#if inst.kind === "source"}<Badge><Code class="size-3" />Built from source</Badge>{/if}
        {#if inst.kind === "import"}<Badge>Imported</Badge>{/if}
      </div>
      <h1 class="mt-1 font-display text-[32px] leading-[0.95] font-bold tracking-wide text-white uppercase drop-shadow-[0_4px_24px_rgb(0_0_0/0.6)] @[720px]:text-[40px]">{inst.name}</h1>
      <p class="mt-2 text-sm text-white/85">{running ? "Playing now" : "Ready to play"} · {inst.version}</p>
      <p class="mt-0.5 flex min-w-0 items-center gap-2 text-[12px] text-white/55">
        {#if inst.repo}
          <button type="button" class="flex min-w-0 items-center gap-1 truncate hover:text-white" onclick={() => void app.run(() => api.openUrl(repoPage(inst.repo)))}>
            {inst.repo}<ExternalLink class="size-3" />
          </button>
        {:else}
          <span>Imported folder</span>
        {/if}
      </p>
    </div>

    <div class="flex w-full flex-wrap items-center gap-2 animate-[rise_600ms_var(--ease-out)_160ms_both] @[720px]:w-auto @[720px]:justify-end">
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
        <Button variant="danger" size="lg" class="min-w-36 backdrop-blur-md" onclick={() => void app.stop()}><Square class="size-4" />Stop</Button>
      {:else}
        <Button
          variant="primary"
          size="lg"
          class="min-w-52 !h-12 px-8 text-[15px]"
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
            size="lg"
            class="border-white/12 bg-black/50 text-white backdrop-blur-md hover:bg-black/40"
            busy={preparing}
            disabled={otherRunning || running}
            onclick={() => void prepareOnly()}
          >
            {#if !preparing}<Box class="size-4" />{/if}Prepare shaders
          </Button>
        {/if}
      {/if}

      <DropdownMenu.Root>
        <DropdownMenu.Trigger class="press grid size-12 place-items-center rounded-full border border-white/12 bg-black/50 text-white/80 backdrop-blur-md transition-colors hover:bg-black/45 hover:text-white" aria-label="More">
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
