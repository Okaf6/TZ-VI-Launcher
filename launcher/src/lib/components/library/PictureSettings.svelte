<script lang="ts">
  import { RotateCcw, Clock, Lock, FlaskConical, Check } from "@lucide/svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { system } from "$lib/stores/system.svelte";
  import { toasts } from "$lib/stores/toast.svelte";
  import { settingLabel as label } from "$lib/services/settingNames";
  import type { Install, TitlePreset, TitleSetting, TitleView } from "$lib/types";
  import Select from "$lib/components/ui/Select.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import Confirm from "$lib/components/ui/Confirm.svelte";

  interface Props {
    inst: Install;
    /** Which chip is open: display, hud, upscaling, frames, quality, shadows, textures, water. */
    group?: string;
    query?: string;
    changedOnly?: boolean;
  }
  let { inst, group = "display", query = "", changedOnly = false }: Props = $props();

  let view = $state<TitleView | null>(null);
  let loading = $state(true);
  let missing = $state(false);
  let open = $state<Record<string, boolean>>({});
  let askPreset = $state<TitlePreset | null>(null);
  let presetOpen = $state(false);
  let resetOpen = $state(false);

  const running = $derived(app.running === inst.id);
  const consoleKind = $derived(inst.prefs.console || app.status?.config.console || "series-s");
  const fallback = $derived(consoleKind === "series-x" ? "3840×2160 · Series X" : "1920×1080 · Series S");
  const resolutions = ["3840x2400", "3840x2160", "3440x1440", "2560x1600", "2560x1440", "1920x1200", "1920x1080", "1680x1050", "1664x936", "1280x800", "1280x720"];

  async function setResolution(value: string) {
    const next = await app.run(() =>
      api.setLaunch({
        id: inst.id,
        launch: inst.launch,
        exe: inst.exe,
        args: inst.args,
        prefs: { ...inst.prefs, resolution: value },
      }),
    );
    if (next) app.replaceInstall(next);
  }

  async function load() {
    try {
      view = await api.titleSettings(inst.id);
      missing = false;
    } catch {
      missing = true;
    } finally {
      loading = false;
    }
  }

  // The game writes this file from its F10 menu while it runs: read it again every few seconds
  // then, once more when it has closed (the waiting changes go in at that moment), and whenever
  // the window comes back into focus.
  $effect(() => {
    void inst.id;
    loading = true;
    void load();
    const onFocus = () => void load();
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  });
  let wasRunning = false;
  $effect(() => {
    const r = running;
    if (r) {
      wasRunning = true;
      const t = window.setInterval(() => void load(), 2500);
      return () => window.clearInterval(t);
    }
    if (wasRunning) {
      wasRunning = false;
      const t = window.setTimeout(() => void load(), 1200);
      return () => window.clearTimeout(t);
    }
  });

  const settings = $derived(view?.settings ?? []);
  const pending = $derived(view?.pending ?? {});
  const pendingCount = $derived(Object.keys(pending).length);
  const changedCount = $derived(settings.filter((s) => effective(s) !== "default" && !["language", "resolution"].includes(s.key)).length);

  /** The F10 list, split the way the chips are named. */
  function bucket(key: string): string {
    if (key.includes("shadow")) return "shadows";
    if (key.startsWith("water_") || key.startsWith("volumetrics")) return "water";
    if (
      key.includes("texture") ||
      key.startsWith("tex_lod") ||
      key.includes("decoration") ||
      key.startsWith("ped_") ||
      key.startsWith("weapon_") ||
      key === "vehicle_max_texture_quality" ||
      key === "hair_gpu_memory_budget" ||
      key === "manual_mip_bias" ||
      key === "grass_lod" ||
      key === "lod_scale"
    ) {
      return "textures";
    }
    if (key.startsWith("upscaler") || key === "ray_reconstruction" || key.includes("sharpen")) return "upscaling";
    if (key.startsWith("frame_") || key.startsWith("motion_blur") || key === "reflex" || key === "desired_fps" || key === "sync_interval") return "frames";
    if (key === "panel_scale" || key === "first_person") return "hud";
    if (["display_mode", "hdr", "gamma", "scaling_mode", "vignette", "aim_vignette", "dark_edges", "depth_of_field", "heat_haze"].includes(key)) return "display";
    return "quality";
  }

  const shown = $derived.by(() => {
    const q = query.trim().toLowerCase();
    return settings.filter((s) => {
      if (bucket(s.key) !== group) return false;
      if (changedOnly && effective(s) === "default") return false;
      if (!q) return true;
      return `${label(s.key)} ${s.about} ${s.key}`.toLowerCase().includes(q);
    });
  });
  const untested = $derived(shown.some((s) => s.section !== "picture"));

  function effective(s: TitleSetting): string {
    return pending[s.key] ?? s.value;
  }

  function fixedNote(s: TitleSetting): string | null {
    const by = view?.fixed[s.key];
    if (!by) return null;
    if (by.startsWith("option:")) return `Set by “${label(by.slice(7))}” in Game options above, which wins over this.`;
    if (by === "launcher") return "The launcher sets this at start (its Settings page), so this value is not used.";
    return "The build's starter sets this at start, so this value is not used.";
  }

  function choiceLabel(s: TitleSetting, c: string): string {
    if (c !== "default") return c;
    const own = view?.defaults[s.key];
    return own ? `Default (${own})` : "Default";
  }

  async function set(key: string, value: string) {
    const v = await app.run(() => api.setTitleSetting(inst.id, key, value));
    if (!v) return;
    view = v;
    if (running) toasts.show("Kept for later: it goes in when you close the game, and it is used at the next start.", "ok");
  }

  const PRESETS: { id: TitlePreset; name: string; about: string }[] = [
    { id: "ultra-low", name: "Ultra low", about: "Lowest everything, short distances, ultra performance upscaling" },
    { id: "low", name: "Low", about: "Low quality, lower textures, performance upscaling" },
    { id: "medium", name: "Medium", about: "Medium quality, one texture level down, balanced" },
    { id: "high", name: "High", about: "High quality, full textures, quality upscaling" },
    { id: "very-high", name: "Very high", about: "High, longer distances, ray-traced extras on" },
    { id: "ultra-high", name: "Ultra high", about: "Ultra quality, twice the distances, ultra quality upscaling" },
    { id: "max", name: "Max", about: "Everything at its highest, native render. Needs a big card" },
    { id: "lab", name: "PortWatch Lab", about: "The Lab's test rule: 4K output from 1440p, DLSS or FSR on Quality, no frame generation" },
  ];
  const presetName = (id: TitlePreset | null) => PRESETS.find((p) => p.id === id)?.name ?? "";
  /** Las Vegas picks a preset from the card. Under 8 GB is Low, under 12 Medium, under 16 High, and the rest Very high. */
  const forCard = $derived.by((): TitlePreset | null => {
    const gb = system.info?.vram_gb ?? 0;
    if (gb <= 0) return null;
    if (gb < 8) return "low";
    if (gb < 12) return "medium";
    if (gb < 16) return "high";
    return "very-high";
  });

  async function applyPreset() {
    const p = askPreset;
    if (!p) return;
    const v = await app.run(() => api.setTitlePreset(inst.id, p));
    if (!v) return;
    view = v;
    toasts.show(running ? `${presetName(p)} is kept for later: it goes in when you close the game.` : `${presetName(p)} is set. It is used the next time you press Play.`, "ok");
  }

  async function resetAll() {
    const v = await app.run(() => api.resetTitleSettings(inst.id, null));
    if (!v) return;
    view = v;
    toasts.show(running ? "Kept for later: everything goes back to the build's own values when you close the game." : "Every setting is back to the build's own value.", "ok");
  }

  async function discard() {
    const v = await app.run(() => api.discardPendingSettings(inst.id));
    if (v) view = v;
  }
</script>

{#snippet row(s: TitleSetting, clamp: boolean)}
  {@const value = effective(s)}
  {@const waiting = s.key in pending}
  {@const fixed = fixedNote(s)}
  <div class="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-6 px-5 py-4 {fixed ? 'opacity-70' : ''}">
    <div class="min-w-0">
      <p class="flex flex-wrap items-center gap-2 font-medium">
        {label(s.key)}
        {#if waiting}
          <span class="inline-flex items-center gap-1 rounded bg-warn/15 px-1.5 text-[10px] font-semibold text-warn uppercase" title="The game is running: this goes in when you close it"><Clock class="size-2.5" />after the game closes</span>
        {:else if value !== "default"}
          <span class="rounded bg-accent-soft px-1.5 text-[10px] font-semibold text-accent-strong uppercase">changed</span>
        {/if}
      </p>
      {#if fixed}
        <p class="mt-0.5 flex items-center gap-1.5 text-xs text-warn"><Lock class="size-3" />{fixed}</p>
      {/if}
      {#if s.about}
        <p class="mt-0.5 text-xs text-muted {(clamp || s.about.length > 160) && !open[s.key] ? 'line-clamp-2' : ''}">{s.about}</p>
        {#if s.about.length > 160}
          <button type="button" class="mt-0.5 text-[11px] text-accent-strong hover:underline" onclick={() => (open[s.key] = !open[s.key])}>{open[s.key] ? "Less" : "More"}</button>
        {/if}
      {/if}
    </div>
    <div class="flex items-center gap-1.5">
      {#if value !== "default" && !fixed}
        <button
          type="button"
          class="grid size-8 place-items-center rounded-md text-faint hover:bg-surface-3 hover:text-fg"
          title="Back to the build's own value{view?.defaults[s.key] ? ` (${view.defaults[s.key]})` : ''}"
          aria-label="Reset {label(s.key)}"
          onclick={() => void set(s.key, "default")}
        >
          <RotateCcw class="size-3.5" />
        </button>
      {/if}
      <Select class="w-56" label={label(s.key)} {value} disabled={!!fixed} options={s.choices.map((c) => ({ value: c, label: choiceLabel(s, c) }))} onChange={(v) => void set(s.key, v)} />
    </div>
  </div>
{/snippet}

<section>
  {#if group === "display" && !view?.settings.some((s) => s.key === "resolution")}
    <div class="panel mb-3 flex flex-wrap items-center gap-4 px-4 py-3">
      <div class="min-w-0 flex-1">
        <p class="font-medium">Output resolution</p>
        <p class="text-xs text-muted">1080p, 1440p, 4K and the other output sizes. Set when this build starts. Default is {fallback}.</p>
      </div>
      <Select
        class="w-64"
        label="Output resolution"
        value={inst.prefs.resolution ?? ""}
        options={[{ value: "", label: `Default (${fallback})` }, ...resolutions.map((r) => ({ value: r, label: r.replace("x", "×") }))]}
        onChange={(v) => void setResolution(v)}
      />
    </div>
  {/if}
  <div class="flex items-end gap-3">
    <div class="flex-1">
      <p class="mt-1 mb-3 text-xs text-muted">
        The game's own settings, the same list as its F10 menu. <span class="text-fg">Default</span> is the build's own value. A value the game already wrote is left as it is until you change it.
      </p>
    </div>
    {#if view && changedCount}
      <Button size="sm" variant="ghost" class="mb-3" onclick={() => (resetOpen = true)}><RotateCcw class="size-3.5" />Reset all to the build's defaults</Button>
    {/if}
  </div>

  {#if loading && !view}
    <div class="skeleton h-32 rounded-2xl"></div>
  {:else if missing || !view}
    <div class="panel px-5 py-4 text-muted">Play this build once. It writes these settings, and they show here after that.</div>
  {:else}
    {#if running}
      <div class="mb-3 flex items-center gap-3 rounded-lg border border-warn/30 bg-warn/8 px-4 py-3 text-[13px]">
        <Clock class="size-4 shrink-0 text-warn" />
        <p class="flex-1">
          The game is running. It reads these at start, and its F10 menu rewrites them while it runs, so a change here is kept and goes in when you close the game.
          {#if pendingCount}<span class="font-medium">{pendingCount} waiting.</span>{/if}
        </p>
        {#if pendingCount}<Button size="sm" variant="ghost" onclick={() => void discard()}>Discard</Button>{/if}
      </div>
    {:else if pendingCount}
      <div class="mb-3 flex items-center gap-3 rounded-lg border border-line px-4 py-3 text-[13px]">
        <Clock class="size-4 shrink-0 text-muted" />
        <p class="flex-1">{pendingCount} changes go in before the next start.</p>
        <Button size="sm" variant="ghost" onclick={() => void discard()}>Discard</Button>
      </div>
    {/if}

    {#if group === "display" && forCard}
      <p class="mb-2 text-[12.5px] text-muted">For this {system.info?.vram_gb} GB card, <span class="font-semibold text-fg">{presetName(forCard)}</span> is the one that fits. It is marked on the list. Yours stays until you pick one.</p>
    {/if}
    {#if group === "display" && !query.trim()}
    <div class="mb-4 grid grid-cols-4 gap-2 max-xl:grid-cols-2">
      {#each PRESETS as p (p.id)}
        {@const active = view.preset === p.id}
        <button
          type="button"
          onclick={() => {
            askPreset = p.id;
            presetOpen = true;
          }}
          class="group relative rounded-lg border px-3 py-2.5 text-left transition-colors {active
            ? 'border-accent bg-accent-soft'
            : 'border-line bg-surface hover:border-line-strong hover:bg-surface-2'} {p.id === 'lab' ? 'col-span-1' : ''}"
        >
          <span class="flex items-center gap-1.5 text-[13px] font-semibold">
            {#if p.id === "lab"}<FlaskConical class="size-3.5 text-accent-strong" />{/if}
            {p.name}
            {#if p.id === forCard && !active}<span class="ml-auto text-[10px] font-bold tracking-[0.08em] text-accent-strong uppercase">This card</span>{/if}
            {#if active}<Check class="ml-auto size-3.5 text-accent-strong" />{/if}
          </span>
          <span class="mt-0.5 block text-[11px] leading-snug text-muted">{p.about}</span>
        </button>
      {/each}
    </div>
    <p class="mb-4 text-[11px] text-faint">
      {view.preset ? `Now: ${presetName(view.preset)}.` : "Now: your own mix."} A preset sets the quality keys only; language, resolution, frame rate, upscaler, HUD, brightness and motion blur stay yours (the Lab preset also sets the resolution and upscaler, as its rule asks).
    </p>
    {/if}

    <div class="panel flex flex-col divide-y divide-line p-0!">
      {#if untested}
        <p class="px-5 py-2 text-[11px] text-faint">The build marks these as untested. The presets set them; otherwise leave them on default.</p>
      {/if}
      {#each shown as s (s.key)}{@render row(s, s.section !== "picture")}{/each}
      {#if !shown.length}
        <p class="px-5 py-4 text-[13px] text-muted">{changedOnly ? "Nothing changed in this group." : "Nothing in this group."}</p>
      {/if}
    </div>
  {/if}
</section>

<Confirm
  bind:open={presetOpen}
  title="Use the {presetName(askPreset)} preset?"
  body={askPreset === "lab"
    ? "PortWatch's Lab rule: a 4K output (3840×2160) rendered at 1440p, DLSS (NVIDIA) or FSR on Quality, no frame generation, everything else on the game's own values. On a smaller screen, turn on DSR (NVIDIA) or VSR (AMD) and set Windows to 3840×2160 first. Reset all brings back the build's defaults."
    : `This sets about 50 quality settings at once. Your language, resolution, frame rate, upscaler and HUD stay. Reset all brings back the build's defaults.${running ? " The game is running, so it goes in when you close it." : ""}`}
  action="Use it"
  onConfirm={() => void applyPreset()}
/>
<Confirm
  bind:open={resetOpen}
  title="Reset every setting to the build's defaults?"
  body="Every picture setting goes back to default: the build's own value. Your language and resolution stay. {running ? 'The game is running, so this goes in when you close it.' : ''}"
  action="Reset all"
  onConfirm={() => void resetAll()}
/>
