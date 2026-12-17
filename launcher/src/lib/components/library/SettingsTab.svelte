<script lang="ts">
  import { RotateCcw, Play, ChevronDown, Download, Upload } from "@lucide/svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { toasts } from "$lib/stores/toast.svelte";
  import { dateTimeOfEpoch } from "$lib/services/format";
  import type { BuildOption, BuildPrefs, CliView, Install, LaunchMode, SettingsPack } from "$lib/types";
  import { settingLabel as label } from "$lib/services/settingNames";
  import PictureSettings from "$lib/components/library/PictureSettings.svelte";
  import KelvaroqSettings from "$lib/components/library/KelvaroqSettings.svelte";
  import { isKelvaroq } from "$lib/services/builds";
  import Select from "$lib/components/ui/Select.svelte";
  import Switch from "$lib/components/ui/Switch.svelte";
  import Segmented from "$lib/components/ui/Segmented.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import SavedCard from "$lib/components/saves/SavedCard.svelte";

  interface Props {
    inst: Install;
  }
  let { inst }: Props = $props();

  let options = $state<BuildOption[]>([]);
  let cli = $state<CliView | null>(null);
  let loading = $state(true);
  let args = $state("");
  let showAdvanced = $state(false);
  let open = $state<Record<string, boolean>>({});
  let packName = $state("");
  let packs = $state<SettingsPack[]>([]);
  let packing = $state(false);
  const running = $derived(app.running === inst.id);
  let chip = $state("display");
  let find = $state("");
  let changedOnly = $state(false);
  const chips = [
    ["display", "Display"],
    ["hud", "HUD and stats"],
    ["memory", "Memory"],
    ["upscaling", "Upscaling"],
    ["frames", "Frames"],
    ["quality", "Quality"],
    ["shadows", "Shadows"],
    ["textures", "Textures"],
    ["water", "Water and volumetrics"],
    ["variables", "Variables"],
    ["setup", "Setup"],
  ] as const;
  const pictureChip = $derived(["display", "hud", "upscaling", "frames", "quality", "shadows", "textures", "water"].includes(chip));
  /** Prefs with Vodka-launcher defaults when an older install.json omits a field. */
  const p = $derived({
    ...inst.prefs,
    ultimate_edition: !!inst.prefs.ultimate_edition,
    vice_city_pack: !!inst.prefs.vice_city_pack,
    async_compute: inst.prefs.async_compute !== false,
    lazy_pipelines: !!inst.prefs.lazy_pipelines,
    subrender_workers: inst.prefs.subrender_workers ?? 8,
    mip_bias: inst.prefs.mip_bias ?? null,
    stream_budget: inst.prefs.stream_budget ?? null,
    card_budget: inst.prefs.card_budget ?? null,
    kept_mips_mb: inst.prefs.kept_mips_mb ?? null,
    dstorage_cache_gb: inst.prefs.dstorage_cache_gb ?? null,
    ultrawide: !!inst.prefs.ultrawide,
    allow_tearing: inst.prefs.allow_tearing !== false,
    vsync: !!inst.prefs.vsync,
    weather_fix: !!inst.prefs.weather_fix,
    ds_triggers: inst.prefs.ds_triggers !== false,
    ds_haptics: inst.prefs.ds_haptics !== false,
    ds_trigger_strength: inst.prefs.ds_trigger_strength || "strong",
    ds_lightbar: inst.prefs.ds_lightbar || "dynamic",
    mfg_unlocker: inst.prefs.mfg_unlocker ?? "",
    shader_replace: inst.prefs.shader_replace ?? "",
    resolution: inst.prefs.resolution ?? "",
  });

  async function refreshPacks() {
    const list = await api.settingsPacks().catch(() => null);
    if (list) packs = list;
  }

  $effect(() => {
    void inst.id;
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
    const wrote = await app.run(() => api.exportSettingsPack(packName.trim() || packs[0]?.name || ""));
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

  $effect(() => {
    const id = inst.id;
    args = inst.args;
    loading = true;
    void api
      .buildOptions(id)
      .catch(() => [] as BuildOption[])
      .then((o) => (options = o))
      .finally(() => (loading = false));
    if (inst.launch !== "script") {
      void api.cliOptions(id).then((v) => (cli = v)).catch(() => (cli = null));
    } else {
      cli = null;
    }
  });

  // The build's authors put the options most people want first; the rest are fixes for one card
  // or one problem. Anything changed from its default is always shown.
  const MAIN = 2;
  const main = $derived(options.filter((o, i) => i < MAIN || o.value !== o.default));
  const advanced = $derived(options.filter((o, i) => i >= MAIN && o.value === o.default));

  // Scripts that do what Play already does: hidden, so it is clear which button to press.
  const SAME_AS_PLAY = /^(series-[sx]|configure|launcher|start|run|play)\.(cmd|bat)$/i;
  const tools = $derived(inst.scripts.filter((s) => !SAME_AS_PLAY.test(s.split("\\").pop() ?? s)));

  async function setOption(key: string, value: string) {
    const o = await app.run(() => api.setBuildOption(inst.id, key, value));
    if (o) {
      options = o;
      toasts.show("Saved. It applies the next time you press Play.", "ok");
    }
  }

  /** Every starter option back to the value the build's starter uses by default. */
  async function resetOptions() {
    let last: BuildOption[] | null = null;
    for (const o of options.filter((o) => o.value !== o.default && o.default)) {
      last = await app.run(() => api.setBuildOption(inst.id, o.key, o.default));
      if (!last) return;
    }
    if (last) {
      options = last;
      toasts.show("The starter's options are back to the build's defaults.", "ok");
    }
  }
  const optionsChanged = $derived(options.some((o) => o.value !== o.default && o.default));

  async function setCli(flag: string, value: string) {
    const i = await app.run(() => api.setCliOption(inst.id, flag, value));
    if (!i) return;
    app.replaceInstall(i);
    cli = await api.cliOptions(inst.id).catch(() => cli);
    args = i.args;
  }

  async function saveLaunch(change: { launch?: LaunchMode; exe?: string; args?: string; prefs?: Partial<BuildPrefs> }) {
    const i = await app.run(() =>
      api.setLaunch({
        id: inst.id,
        launch: change.launch ?? inst.launch,
        exe: change.exe ?? inst.exe,
        args: change.args ?? inst.args,
        prefs: { ...p, ...change.prefs },
      }),
    );
    if (i) app.replaceInstall(i);
  }

  function choice(c: string, o: BuildOption): string {
    const name = c === "default" ? "Default" : c === "on" ? "On" : c === "off" ? "Off" : c;
    return c === o.default && c !== "default" ? `${name} (default)` : name;
  }

  const row = "grid grid-cols-[minmax(0,1fr)_auto] items-center gap-6 px-5 py-4";
</script>

{#snippet option(o: BuildOption)}
  {@const long = o.about.length > 160}
  <div class={row}>
    <div class="min-w-0">
      <p class="flex items-center gap-2 font-medium">
        {label(o.key)}
        {#if o.value !== o.default}<span class="rounded bg-accent-soft px-1.5 text-[10px] font-semibold text-accent-strong uppercase">changed</span>{/if}
      </p>
      {#if o.about}
        <p class="mt-0.5 text-xs text-muted {long && !open[o.key] ? 'line-clamp-2' : ''}">{o.about}</p>
        {#if long}
          <button type="button" class="mt-0.5 text-[11px] text-accent-strong hover:underline" onclick={() => (open[o.key] = !open[o.key])}>{open[o.key] ? "Less" : "More"}</button>
        {/if}
      {/if}
    </div>
    <div class="flex items-center gap-1.5">
      {#if o.value !== o.default}
        <button type="button" class="grid size-8 place-items-center rounded-md text-faint hover:bg-surface-3 hover:text-fg" title="Back to the default ({o.default})" aria-label="Reset {label(o.key)}" onclick={() => void setOption(o.key, o.default)}>
          <RotateCcw class="size-3.5" />
        </button>
      {/if}
      {#if o.choices.length}
        <Select class="w-48" label={label(o.key)} value={o.value} options={o.choices.map((c) => ({ value: c, label: choice(c, o) }))} onChange={(v) => void setOption(o.key, v)} />
      {:else}
        <input
          value={o.value}
          aria-label={label(o.key)}
          placeholder={o.hint || o.default}
          onchange={(e) => void setOption(o.key, e.currentTarget.value.trim() || o.default)}
          class="h-8 w-48 rounded-md border border-line bg-surface-2 px-2.5 text-[13px] outline-none focus:border-accent"
        />
      {/if}
    </div>
  </div>
{/snippet}

<div class="flex flex-col gap-6">
  <div class="flex flex-wrap items-center gap-2">
    <label class="field min-w-56 flex-1">
      <input bind:value={find} placeholder="Search settings" class="min-w-0 flex-1 bg-transparent text-[13px] outline-none placeholder:text-faint" />
    </label>
    <span class="text-[12px] text-muted">Changed only</span>
    <Switch label="Changed only" bind:checked={changedOnly} />
  </div>
  <div class="flex flex-wrap gap-1.5">
    {#each chips as [id, name] (id)}
      <button type="button" class="chip press" aria-pressed={chip === id} onclick={() => (chip = id)}>{name}</button>
    {/each}
  </div>

  {#if chip === "display"}
  <section>
    <h3 class="eyebrow">Starting</h3>
    <p class="mt-1 mb-3 text-xs text-muted">Only for this build. Saved right away and kept after a restart.</p>
    <div class="panel flex flex-col divide-y divide-line p-0!">
      {#if inst.has_script}
        <div class={row}>
          <div>
            <p class="font-medium">How Play starts it</p>
            <p class="mt-0.5 text-xs text-muted">
              {inst.launch === "script"
                ? "Through the build's own starter, which uses the options below. Recommended."
                : "The program alone, with the arguments below. The options below are not used."}
            </p>
          </div>
          <Segmented
            label="How Play starts it"
            value={inst.launch}
            disabled={running}
            options={[
              { value: "script" as LaunchMode, label: "Build's starter" },
              { value: "exe" as LaunchMode, label: "Program only" },
            ]}
            onChange={(v) => void saveLaunch({ launch: v })}
          />
        </div>
      {/if}
      {#if inst.launch === "exe" || !inst.has_script}
        {#if inst.exes.length > 1}
          <div class={row}>
            <div>
              <p class="font-medium">Program</p>
              <p class="mt-0.5 text-xs text-muted">The build has several. This is the one that runs the game.</p>
            </div>
            <Select class="w-56" label="Program" value={inst.exe} options={inst.exes.map((e) => ({ value: e, label: e }))} onChange={(v) => void saveLaunch({ exe: v })} disabled={running} />
          </div>
        {/if}
        <div class="flex flex-col gap-2 px-5 py-4">
          <div>
            <p class="font-medium">Command line</p>
            <p class="mt-0.5 text-xs text-muted">
              What comes after <code class="font-mono">{inst.exe}</code>. <code class="font-mono">{"{game_exe}"}</code> becomes the game's program,
              <code class="font-mono">{"{game_dir}"}</code> its folder, <code class="font-mono">{"{console}"}</code> series-s or series-x.
            </p>
          </div>
          <input
            bind:value={args}
            maxlength={2000}
            disabled={running}
            onchange={() => void saveLaunch({ args })}
            class="h-9 w-full rounded-md border border-line bg-surface-2 px-3 font-mono text-xs outline-none focus:border-accent disabled:opacity-50"
          />
        </div>
      {/if}
      {#if inst.has_intro}
        <div class={row}>
          <div>
            <p class="font-medium">Play the intro movie</p>
            <p class="mt-0.5 text-xs text-muted">This build's starter can skip it. Off gets you in faster.</p>
          </div>
          <Switch label="Play the intro movie" checked={inst.prefs.intro} onChange={(v) => void saveLaunch({ prefs: { intro: v } })} />
        </div>
      {/if}
      <div class={row}>
        <div>
          <p class="font-medium">Start ViceX with the game</p>
          <p class="mt-0.5 text-xs text-muted">
            A trainer that attaches to the game once it runs. Download it first on the <button type="button" class="text-accent-strong hover:underline" onclick={() => app.open("mods")}>Mods page</button>.
          </p>
        </div>
        <Switch label="Start ViceX with the game" checked={inst.prefs.vicex} onChange={(v) => void saveLaunch({ prefs: { vicex: v } })} />
      </div>
    </div>
  </section>
  {/if}

  {#if chip === "variables"}
  <section>
    <h3 class="eyebrow">Variables</h3>
    <p class="mt-1 mb-3 text-xs text-muted">A variable wins over the game's own menu, so leave one unset unless you need it.</p>
    <p class="mt-1 mb-3 text-xs text-muted">Same flags Vodka's launcher sets. Every PortWatch build that reads them uses them; the rest ignore them.</p>
    <div class="panel flex flex-col divide-y divide-line p-0!">
      <div class={row}>
        <div>
          <p class="font-medium">Ultimate Edition</p>
          <p class="mt-0.5 text-xs text-muted">Owned add-on entitlement · 9PN4LLBR8RCH → <code class="font-mono">LARP_OWNED</code></p>
        </div>
        <Switch label="Ultimate Edition" checked={!!p.ultimate_edition} onChange={(v) => void saveLaunch({ prefs: { ultimate_edition: v } })} />
      </div>
      <div class={row}>
        <div>
          <p class="font-medium">Vice City Pack</p>
          <p class="mt-0.5 text-xs text-muted">Owned add-on entitlement · 9PLVSSH8849X → <code class="font-mono">LARP_OWNED</code></p>
        </div>
        <Switch label="Vice City Pack" checked={!!p.vice_city_pack} onChange={(v) => void saveLaunch({ prefs: { vice_city_pack: v } })} />
      </div>
      <div class={row}>
        <div class="min-w-0">
          <p class="font-medium">Custom MFG-Unlocker DLL</p>
          <p class="mt-0.5 text-xs text-muted">Optional override. Leave blank for built-in <code class="font-mono">mfg/MFGUnlocker.dll</code>.</p>
        </div>
        <input
          value={p.mfg_unlocker ?? ""}
          placeholder="Auto · uses built-in mfg/MFGUnlocker.dll"
          disabled={running}
          onchange={(e) => void saveLaunch({ prefs: { mfg_unlocker: e.currentTarget.value.trim() } })}
          class="h-8 w-72 max-w-full rounded-md border border-line bg-surface-2 px-2.5 text-[13px] outline-none focus:border-accent disabled:opacity-50"
        />
      </div>
      <div class={row}>
        <div class="min-w-0">
          <p class="font-medium">Shader replacements folder</p>
          <p class="mt-0.5 text-xs text-muted">Leave blank to use the build's own <code class="font-mono">shader-replace/</code>.</p>
        </div>
        <input
          value={p.shader_replace ?? ""}
          placeholder="Leave blank to use bundled shader-replace/"
          disabled={running}
          onchange={(e) => void saveLaunch({ prefs: { shader_replace: e.currentTarget.value.trim() } })}
          class="h-8 w-72 max-w-full rounded-md border border-line bg-surface-2 px-2.5 text-[13px] outline-none focus:border-accent disabled:opacity-50"
        />
      </div>
    </div>
  </section>
  {/if}

  {#if chip === "memory"}
  <section>
    <h3 class="eyebrow">Memory</h3>
    <p class="mt-1 mb-3 text-xs text-muted">Launch-time <code class="font-mono">LARP_*</code> switches (Vodka Advanced). Safe defaults match Vodka's launcher.</p>
    <div class="panel flex flex-col divide-y divide-line p-0!">
      <div class={row}>
        <div>
          <p class="font-medium">Async compute queue</p>
          <p class="mt-0.5 text-xs text-muted">Dedicated D3D12 compute queue for higher 1% lows. Turn off if you see GPU device-removed crashes.</p>
        </div>
        <Switch label="Async compute" checked={p.async_compute !== false} onChange={(v) => void saveLaunch({ prefs: { async_compute: v } })} />
      </div>
      <div class={row}>
        <div>
          <p class="font-medium">Lazy pipeline compilation</p>
          <p class="mt-0.5 text-xs text-muted">Developer shortcut. Keep off to avoid long single-thread freezes in-world.</p>
        </div>
        <Switch label="Lazy pipelines" checked={!!p.lazy_pipelines} onChange={(v) => void saveLaunch({ prefs: { lazy_pipelines: v } })} />
      </div>
      <div class={row}>
        <div>
          <p class="font-medium">Subrender workers</p>
          <p class="mt-0.5 text-xs text-muted">Command recording threads (5–8).</p>
        </div>
        <Select
          class="w-28"
          label="Subrender workers"
          value={String(p.subrender_workers ?? 8)}
          options={[5, 6, 7, 8].map((n) => ({ value: String(n), label: String(n) }))}
          onChange={(v) => void saveLaunch({ prefs: { subrender_workers: Number(v) } })}
        />
      </div>
      <div class={row}>
        <div>
          <p class="font-medium">Texture mip bias</p>
          <p class="mt-0.5 text-xs text-muted">Negative values sharpen. Leave empty for Auto.</p>
        </div>
        <input
          value={p.mip_bias == null ? "" : String(p.mip_bias)}
          placeholder="Auto"
          disabled={running}
          onchange={(e) => {
            const t = e.currentTarget.value.trim();
            const n = t === "" ? null : Number(t);
            void saveLaunch({ prefs: { mip_bias: n != null && Number.isFinite(n) ? n : null } });
          }}
          class="h-8 w-28 rounded-md border border-line bg-surface-2 px-2.5 text-[13px] outline-none focus:border-accent disabled:opacity-50"
        />
      </div>
      <div class={row}>
        <div>
          <p class="font-medium">Stream budget</p>
          <p class="mt-0.5 text-xs text-muted">Caps texture/geometry streaming the title asks for (MB). Empty = Default.</p>
        </div>
        <div class="flex items-center gap-2">
          <input
            value={p.stream_budget == null ? "" : String(p.stream_budget)}
            placeholder="Default"
            disabled={running}
            onchange={(e) => {
              const t = e.currentTarget.value.trim();
              const n = t === "" ? null : Math.max(1, Math.floor(Number(t)));
              void saveLaunch({ prefs: { stream_budget: n != null && Number.isFinite(n) ? n : null } });
            }}
            class="h-8 w-28 rounded-md border border-line bg-surface-2 px-2.5 text-[13px] outline-none focus:border-accent disabled:opacity-50"
          />
          <span class="text-xs text-muted">MB</span>
        </div>
      </div>
      <div class={row}>
        <div>
          <p class="font-medium">Card VRAM budget</p>
          <p class="mt-0.5 text-xs text-muted">Caps the layer's VRAM budget (MB). Empty = Default.</p>
        </div>
        <div class="flex items-center gap-2">
          <input
            value={p.card_budget == null ? "" : String(p.card_budget)}
            placeholder="Default"
            disabled={running}
            onchange={(e) => {
              const t = e.currentTarget.value.trim();
              const n = t === "" ? null : Math.max(1, Math.floor(Number(t)));
              void saveLaunch({ prefs: { card_budget: n != null && Number.isFinite(n) ? n : null } });
            }}
            class="h-8 w-28 rounded-md border border-line bg-surface-2 px-2.5 text-[13px] outline-none focus:border-accent disabled:opacity-50"
          />
          <span class="text-xs text-muted">MB</span>
        </div>
      </div>
      <div class={row}>
        <div>
          <p class="font-medium">Texture retention cache</p>
          <p class="mt-0.5 text-xs text-muted"><code class="font-mono">LARP_KEPT_MIPS_MB</code>. Empty = Auto (128–512). Big cards can use 1024–2048.</p>
        </div>
        <div class="flex items-center gap-2">
          <input
            value={p.kept_mips_mb == null ? "" : String(p.kept_mips_mb)}
            placeholder="Auto"
            disabled={running}
            onchange={(e) => {
              const t = e.currentTarget.value.trim();
              const n = t === "" ? null : Math.max(1, Math.floor(Number(t)));
              void saveLaunch({ prefs: { kept_mips_mb: n != null && Number.isFinite(n) ? n : null } });
            }}
            class="h-8 w-28 rounded-md border border-line bg-surface-2 px-2.5 text-[13px] outline-none focus:border-accent disabled:opacity-50"
          />
          <span class="text-xs text-muted">MiB</span>
        </div>
      </div>
      <div class={row}>
        <div>
          <p class="font-medium">DirectStorage cache cap</p>
          <p class="mt-0.5 text-xs text-muted">Maximum decoded data kept in the DirectStorage disk cache.</p>
        </div>
        <div class="flex items-center gap-2">
          <input
            value={p.dstorage_cache_gb == null ? "" : String(p.dstorage_cache_gb)}
            placeholder="256"
            disabled={running}
            onchange={(e) => {
              const t = e.currentTarget.value.trim();
              const n = t === "" ? null : Math.max(0, Math.floor(Number(t)));
              void saveLaunch({ prefs: { dstorage_cache_gb: n != null && Number.isFinite(n) ? n : null } });
            }}
            class="h-8 w-28 rounded-md border border-line bg-surface-2 px-2.5 text-[13px] outline-none focus:border-accent disabled:opacity-50"
          />
          <span class="text-xs text-muted">GB</span>
        </div>
      </div>
      <div class={row}>
        <div>
          <p class="font-medium">Ultrawide</p>
          <p class="mt-0.5 text-xs text-muted">Play at the monitor's own shape (<code class="font-mono">LARP_ULTRAWIDE</code>).</p>
        </div>
        <Switch label="Ultrawide" checked={!!p.ultrawide} onChange={(v) => void saveLaunch({ prefs: { ultrawide: v } })} />
      </div>
      <div class={row}>
        <div>
          <p class="font-medium">Allow tearing</p>
          <p class="mt-0.5 text-xs text-muted">Off sets <code class="font-mono">LARP_NO_TEARING=1</code>.</p>
        </div>
        <Switch label="Allow tearing" checked={p.allow_tearing !== false} onChange={(v) => void saveLaunch({ prefs: { allow_tearing: v } })} />
      </div>
      <div class={row}>
        <div>
          <p class="font-medium">VSync</p>
          <p class="mt-0.5 text-xs text-muted">Force vsync (<code class="font-mono">LARP_VSYNC=1</code>).</p>
        </div>
        <Switch label="VSync" checked={!!p.vsync} onChange={(v) => void saveLaunch({ prefs: { vsync: v } })} />
      </div>
      <div class={row}>
        <div>
          <p class="font-medium">Weather fix</p>
          <p class="mt-0.5 text-xs text-muted"><code class="font-mono">LARP_WEATHER_FIX=1</code> when on.</p>
        </div>
        <Switch label="Weather fix" checked={!!p.weather_fix} onChange={(v) => void saveLaunch({ prefs: { weather_fix: v } })} />
      </div>
    </div>
  </section>
  {/if}

  {#if chip === "variables"}
  <section>
    <h3 class="eyebrow">Controller</h3>
    <p class="mt-1 mb-3 text-xs text-muted">PlayStation pad features. Off by default for Xbox pads so rumble/triggers stay stock (same as Vodka's launcher).</p>
    <div class="panel flex flex-col divide-y divide-line p-0!">
      <div class={row}>
        <div>
          <p class="font-medium">Adaptive triggers</p>
          <p class="mt-0.5 text-xs text-muted">Game PS5 trigger effects on L2/R2 over USB and Bluetooth.</p>
        </div>
        <Switch label="Adaptive triggers" checked={p.ds_triggers !== false} onChange={(v) => void saveLaunch({ prefs: { ds_triggers: v } })} />
      </div>
      <div class={row}>
        <div>
          <p class="font-medium">Trigger strength</p>
          <p class="mt-0.5 text-xs text-muted">How stiff the adaptive triggers feel.</p>
        </div>
        <Select
          class="w-40"
          label="Trigger strength"
          value={p.ds_trigger_strength || "strong"}
          options={[
            { value: "strong", label: "Strong (PS5)" },
            { value: "medium", label: "Medium" },
            { value: "weak", label: "Weak" },
            { value: "off", label: "Off" },
          ]}
          onChange={(v) => void saveLaunch({ prefs: { ds_trigger_strength: v } })}
        />
      </div>
      <div class={row}>
        <div>
          <p class="font-medium">Light bar</p>
          <p class="mt-0.5 text-xs text-muted">Dynamic follows the game (e.g. police lights).</p>
        </div>
        <Select
          class="w-40"
          label="Light bar"
          value={p.ds_lightbar || "dynamic"}
          options={[
            { value: "dynamic", label: "Dynamic (game)" },
            { value: "blue", label: "Blue" },
            { value: "red", label: "Red" },
            { value: "green", label: "Green" },
            { value: "white", label: "White" },
            { value: "off", label: "Off" },
          ]}
          onChange={(v) => void saveLaunch({ prefs: { ds_lightbar: v } })}
        />
      </div>
      <div class={row}>
        <div>
          <p class="font-medium">USB haptics</p>
          <p class="mt-0.5 text-xs text-muted">Pad actuators over USB. Controller speaker stays silent.</p>
        </div>
        <Switch label="USB haptics" checked={p.ds_haptics !== false} onChange={(v) => void saveLaunch({ prefs: { ds_haptics: v } })} />
      </div>
    </div>
  </section>
  {/if}

  {#if chip === "setup" && inst.launch !== "script" && cli && cli.flags.length}
    <section>
      <h3 class="eyebrow">What this build accepts</h3>
      <p class="mt-1 mb-3 text-xs text-muted">
        Taken from <code class="font-mono">{inst.exe} {cli.command} --help</code>. A value left on default is left out of the command, so the build uses its own.
        {#if cli.command === "play"}Series S or Series X still comes from the console picture.{/if}
      </p>
      <div class="panel flex flex-col divide-y divide-line p-0!">
        {#each cli.flags as f (f.flag)}
          <div class={row}>
            <div class="min-w-0">
              <p class="font-medium">{f.flag}</p>
              {#if f.about}<p class="mt-0.5 text-xs text-muted">{f.about}</p>{/if}
            </div>
            {#if f.kind === "switch"}
              <Switch label={f.flag} checked={f.value === "on"} onChange={(v) => void setCli(f.flag, v ? "on" : "off")} />
            {:else if f.kind === "choice" && f.choices.length}
              <Select class="w-48" label={f.flag} value={f.value || f.default} options={f.choices.map((c) => ({ value: c, label: c === f.default ? `${c} (default)` : c }))} onChange={(v) => void setCli(f.flag, v)} />
            {:else}
              <input
                value={f.value}
                aria-label={f.flag}
                placeholder={f.default}
                onchange={(e) => void setCli(f.flag, e.currentTarget.value.trim())}
                class="h-8 w-48 rounded-md border border-line bg-surface-2 px-2.5 text-[13px] outline-none focus:border-accent"
              />
            {/if}
          </div>
        {/each}
      </div>
    </section>
  {/if}

  {#if chip === "display" && inst.launch === "script" && inst.has_script}
    <section>
      <div class="flex items-end gap-3">
        <div class="flex-1">
          <h3 class="eyebrow">Game options</h3>
          <p class="mt-1 mb-3 text-xs text-muted">The few keys this build's starter reads (<code class="font-mono">options.ini</code>) at each start, so a change is used the next time you press Play. The frame rate here wins over the same key in the picture settings.</p>
        </div>
        {#if optionsChanged}<Button size="sm" variant="ghost" class="mb-3" onclick={() => void resetOptions()}><RotateCcw class="size-3.5" />Reset to the build's defaults</Button>{/if}
      </div>
      {#if loading}
        <div class="skeleton h-32 rounded-2xl"></div>
      {:else if options.length === 0}
        <div class="panel px-5 py-4 text-muted">This build has no options here. Its in-game menu has the rest.</div>
      {:else}
        <div class="panel flex flex-col divide-y divide-line p-0!">
          {#each main as o (o.key)}{@render option(o)}{/each}
          {#if advanced.length}
            <button type="button" class="flex items-center gap-2 px-5 py-3 text-left text-[13px] text-muted hover:text-fg" onclick={() => (showAdvanced = !showAdvanced)}>
              <ChevronDown class="size-4 transition-transform {showAdvanced ? 'rotate-180' : ''}" />
              <span class="flex-1">{showAdvanced ? "Hide" : "Show"} {advanced.length} advanced options</span>
              <span class="text-xs text-faint">Fixes for one card or one problem. Leave them on default otherwise.</span>
            </button>
            {#if showAdvanced}
              {#each advanced as o (o.key)}{@render option(o)}{/each}
            {/if}
          {/if}
        </div>
      {/if}
    </section>
  {/if}

  {#if isKelvaroq(inst) && (pictureChip || chip === "memory")}
    <KelvaroqSettings {inst} group={chip} query={find} {changedOnly} />
  {:else if pictureChip}
    <PictureSettings {inst} group={chip} query={find} {changedOnly} />
  {/if}

  {#if chip === "setup"}
  <section data-jump="build-setups">
    <h3 class="eyebrow">Setups</h3>
    <p class="mt-1 mb-3 text-xs text-muted">
      Save this build's start, options and picture (and the launcher accent / console) under a name. Load one to put those settings back. The game folder stays on this PC.
    </p>
    <div class="panel flex flex-col divide-y divide-line p-0!">
      <div class="flex flex-wrap items-center gap-2 px-5 py-4">
        <label class="field w-56">
          <input bind:value={packName} placeholder="Setup name" maxlength="48" class="min-w-0 flex-1 bg-transparent text-[13px] outline-none placeholder:text-faint" />
        </label>
        <Button variant="primary" busy={packing} disabled={!packName.trim()} onclick={() => void savePack()}>Save</Button>
        <Button variant="secondary" onclick={() => void exportPack()}><Download class="size-3.5" />Export</Button>
        <Button variant="secondary" onclick={() => void importPack()}><Upload class="size-3.5" />Import</Button>
      </div>
    </div>
    {#if packs.length}
      <div class="mt-3 grid grid-cols-[repeat(auto-fill,minmax(280px,1fr))] gap-3">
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
      <p class="mt-3 text-sm text-muted">No saved setups yet. Name one above and press Save.</p>
    {/if}
  </section>
  {/if}

  {#if chip === "setup" && tools.length}
    <section>
      <h3 class="eyebrow">Tools in the build</h3>
      <p class="mt-1 mb-3 text-xs text-muted">Extra scripts the build ships. Each opens in its own window. Play does not need them.</p>
      <div class="panel flex flex-col divide-y divide-line p-0!">
        {#each tools as s (s)}
          <div class="flex items-center gap-3 px-5 py-2.5">
            <code class="flex-1 truncate font-mono text-xs">{s}</code>
            {#if /admin/i.test(s)}<span class="text-[11px] text-faint">asks for Administrator</span>{/if}
            <Button
              size="sm"
              variant="ghost"
              onclick={async () => {
                const ok = await app.run(() => api.runScript(inst.id, s));
                if (ok !== null) toasts.show(`Started ${s}.`);
              }}><Play class="size-3" />Run</Button
            >
          </div>
        {/each}
      </div>
    </section>
  {/if}
</div>
