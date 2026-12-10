<script lang="ts">
  import { RotateCcw, Play, ChevronDown } from "@lucide/svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { toasts } from "$lib/stores/toast.svelte";
  import type { BuildOption, BuildPrefs, CliView, Install, LaunchMode } from "$lib/types";
  import { settingLabel as label } from "$lib/services/settingNames";
  import PictureSettings from "$lib/components/library/PictureSettings.svelte";
  import Select from "$lib/components/ui/Select.svelte";
  import Switch from "$lib/components/ui/Switch.svelte";
  import Segmented from "$lib/components/ui/Segmented.svelte";
  import Button from "$lib/components/ui/Button.svelte";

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
  const running = $derived(app.running === inst.id);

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
        prefs: { ...inst.prefs, ...change.prefs },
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

<div class="flex flex-col gap-8">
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

  {#if inst.launch !== "script" && cli && cli.flags.length}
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

  {#if inst.launch === "script" && inst.has_script}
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

  <PictureSettings {inst} />

  {#if tools.length}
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
