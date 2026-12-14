<script lang="ts">
  import { Keyboard, Plus, X, RotateCcw, Save, TriangleAlert, Search, FolderOpen, MousePointer2 } from "@lucide/svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { toasts } from "$lib/stores/toast.svelte";
  import { GROUPS, conflicts, keyLabel, keyName, keysOf, mouseName, valueOf } from "$lib/services/keys";
  import type { Binding, ControlsFile, Install } from "$lib/types";
  import Button from "$lib/components/ui/Button.svelte";
  import Badge from "$lib/components/ui/Badge.svelte";
  import Switch from "$lib/components/ui/Switch.svelte";
  import Select from "$lib/components/ui/Select.svelte";
  import Empty from "$lib/components/ui/Empty.svelte";
  import Confirm from "$lib/components/ui/Confirm.svelte";

  /** Choice lists for `bindings.ini` options that vodka-launcher exposes as dropdowns. */
  const CHOICES: Record<string, { value: string; label: string }[]> = {
    Prompts: [
      { value: "auto", label: "Auto (PC)" },
      { value: "keys", label: "PC Keys" },
      { value: "xbox", label: "Xbox" },
      { value: "playstation", label: "PlayStation" },
    ],
    SprintMode: [
      { value: "tap", label: "Tap A" },
      { value: "hold", label: "Hold A" },
      { value: "click_ls", label: "Click LS" },
      { value: "hold_ls", label: "Hold LS" },
    ],
    VehicleAutoCenter: [
      { value: "auto", label: "Auto" },
      { value: "on", label: "On" },
      { value: "off", label: "Off" },
    ],
  };

  interface Props {
    inst: Install;
  }
  let { inst }: Props = $props();

  let file = $state<ControlsFile | null>(null);
  let failed = $state<string | null>(null);
  let values = $state<Record<string, string>>({});
  let opts = $state<Record<string, string>>({});
  let query = $state("");
  let saving = $state(false);
  /** The action waiting for a key press. */
  let capturing = $state<Binding | null>(null);
  let presetAsk = $state<"classic" | "modern" | null>(null);
  let presetOpen = $state(false);
  const running = $derived(app.running === inst.id);

  function take(f: ControlsFile) {
    file = f;
    values = Object.fromEntries(f.bindings.map((b) => [b.key, b.value]));
    opts = Object.fromEntries(f.options.map((o) => [o.key, o.value]));
  }

  async function load() {
    try {
      take(await api.controls(inst.id));
      failed = null;
    } catch (e) {
      failed = typeof e === "string" ? e : "The controls could not be read.";
    }
  }

  $effect(() => {
    void inst.id;
    void load();
  });

  const changedBindings = $derived(file ? Object.fromEntries(file.bindings.filter((b) => values[b.key] !== b.value).map((b) => [b.key, values[b.key] ?? "none"])) : {});
  const changedOptions = $derived(file ? Object.fromEntries(file.options.filter((o) => opts[o.key] !== o.value).map((o) => [o.key, opts[o.key] ?? o.value])) : {});
  const dirty = $derived(Object.keys(changedBindings).length + Object.keys(changedOptions).length);
  const clash = $derived(file ? conflicts(file.bindings, values) : {});
  const clashCount = $derived(Object.keys(clash).length);

  let feel = $state<"mouse" | "camera" | "vehicle" | "controller" | "keys">("mouse");
  const feelTabs = [
    ["mouse", "Mouse"],
    ["camera", "Camera"],
    ["vehicle", "Vehicle"],
    ["controller", "Controller"],
    ["keys", "Key bindings"],
  ] as const;
  const mouseKeys = new Set(["sensitivity", "ads_sensitivity", "invert_y", "wheel_invert", "NativeAim", "AimSensitivity", "Sensitivity", "InvertY", "MenuMouse", "WheelWeaponSwitch", "lmb_melee"]);
  const cameraKeys = new Set(["vehicle_auto_center", "flight_mouse", "VehicleAutoCenter"]);
  const vehicleKeys = new Set(["keyboard_driving", "KeyboardDriving"]);
  function feelOf(key: string): "mouse" | "camera" | "vehicle" | "controller" {
    if (mouseKeys.has(key)) return "mouse";
    if (cameraKeys.has(key)) return "camera";
    if (vehicleKeys.has(key)) return "vehicle";
    return "controller";
  }
  const feelOptions = $derived(file && feel !== "keys" ? file.options.filter((o) => feelOf(o.key) === feel) : []);
  const feelName = $derived(feelTabs.find((t) => t[0] === feel)?.[1] ?? "Mouse");

  const groups = $derived(
    file
      ? GROUPS.map((g) => ({
          name: g,
          rows: file!.bindings.filter((b) => b.group === g && (!query.trim() || `${b.label} ${b.about} ${b.key} ${keysOf(values[b.key] ?? "").map(keyLabel).join(" ")}`.toLowerCase().includes(query.trim().toLowerCase()))),
        })).filter((g) => g.rows.length)
      : [],
  );

  function add(b: Binding, key: string) {
    if (!file?.keys.includes(key)) {
      toasts.show(`larp has no name for that key.`, "bad");
      return;
    }
    const now = keysOf(values[b.key] ?? "none");
    if (now.includes(key)) return;
    if (now.length >= 4) {
      toasts.show("Up to four keys an action.", "bad");
      return;
    }
    values[b.key] = valueOf([...now, key]);
  }

  function drop(b: Binding, key: string) {
    values[b.key] = valueOf(keysOf(values[b.key] ?? "none").filter((k) => k !== key));
  }

  function onKey(e: KeyboardEvent) {
    if (!capturing) return;
    e.preventDefault();
    e.stopPropagation();
    const name = keyName(e);
    if (name) add(capturing, name);
    else toasts.show("larp has no name for that key.", "bad");
    capturing = null;
  }

  function onPad(e: MouseEvent) {
    if (!capturing) return;
    e.preventDefault();
    const name = mouseName(e.button);
    if (name) add(capturing, name);
    capturing = null;
  }

  async function save() {
    saving = true;
    const f = await app.run(() => api.saveControls(inst.id, changedBindings, changedOptions));
    saving = false;
    if (!f) return;
    take(f);
    toasts.show(f.profile === "classic" ? "Saved. The keys match Classic PC." : "Saved as your own layout (Custom).", "ok");
  }

  async function preset(p: "classic" | "modern") {
    const f = await app.run(() => api.controlsPreset(inst.id, p));
    if (!f) return;
    take(f);
    toasts.show(p === "classic" ? "Classic PC keys are in place." : "Modern: larp's built-in keys are in place.", "ok");
  }

  const profileName = { classic: "Classic PC", modern: "Modern", custom: "Custom" } as const;
</script>

<svelte:window onkeydown={onKey} />

{#if failed}
  <Empty title="The controls could not be read" body={failed} tone="bad" />
{:else if !file}
  <div class="h-40 skeleton rounded-lg"></div>
{:else if !file.supported}
  <Empty title="This build has no controls file" body="The key editor works with builds that read controls.ini (larp and the builds made from it). This one sets its keys elsewhere." />
{:else}
  <div class="flex flex-col gap-5">
    <section class="panel stripe relative overflow-hidden p-5 pl-6">
      <div class="flex flex-wrap items-center gap-4">
        <span class="icon-well size-10"><Keyboard class="size-5" /></span>
        <div class="min-w-0 flex-1">
          <p class="eyebrow">Keyboard and mouse</p>
          <p class="mt-0.5 flex items-center gap-2 font-display text-[24px] leading-none font-bold tracking-wide uppercase">
            {profileName[file.profile]}
            {#if clashCount}<Badge tone="warn"><TriangleAlert class="size-3" />{clashCount} with a shared key</Badge>{/if}
          </p>
          <p class="mt-1 text-xs text-muted">The same file the game's F10 → Controls edits. Changes count at the next start.</p>
        </div>
        <div class="flex items-center gap-2">
          <Button size="sm" variant="ghost" disabled={running} onclick={() => ((presetAsk = "classic"), (presetOpen = true))}>Classic PC</Button>
          <Button size="sm" variant="ghost" disabled={running} onclick={() => ((presetAsk = "modern"), (presetOpen = true))}>Modern</Button>
          <Button size="sm" variant="ghost" onclick={() => void app.run(() => api.openBuild(inst.id, "app"))} title={file.path}><FolderOpen class="size-3.5" /></Button>
        </div>
      </div>
      {#if running}
        <p class="mt-3 rounded-md border border-warn/30 bg-warn/8 px-3 py-2 text-xs text-warn">The game is running. Change keys in its F10 → Controls, or close it to edit here.</p>
      {/if}
    </section>

    <div class="flex flex-wrap gap-1.5">
      {#each feelTabs as [id, name] (id)}
        <button type="button" class="chip press" aria-pressed={feel === id} onclick={() => (feel = id)}>{name}</button>
      {/each}
    </div>

    {#if feel !== "keys"}
      <section class="panel p-0">
        <h3 class="border-b border-line px-4 py-2.5 eyebrow">{feelName}</h3>
        <div class="flex flex-col divide-y divide-line">
          {#each feelOptions as o (o.key)}
            {@const picks = CHOICES[o.key]}
            <div class="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-6 px-4 py-3.5">
              <div class="min-w-0">
                <p class="text-[13px] font-medium">{o.label}</p>
                <p class="mt-0.5 text-[11px] text-faint">{o.about}</p>
              </div>
              {#if o.kind === "bool"}
                <Switch label={o.label} checked={opts[o.key] === "1"} disabled={running} onChange={(v) => (opts[o.key] = v ? "1" : "0")} />
              {:else if o.kind === "choice" || o.kind === "text" || picks}
                <Select
                  class="w-44"
                  label={o.label}
                  disabled={running}
                  value={opts[o.key] ?? o.default}
                  options={picks ?? [{ value: opts[o.key] ?? o.default, label: opts[o.key] ?? o.default }]}
                  onChange={(v) => (opts[o.key] = v)}
                />
              {:else}
                <label class="field w-28">
                  <input
                    type="number"
                    min={o.min}
                    max={o.max}
                    step={o.kind === "float" || o.key === "AimSensitivity" ? "0.0001" : "0.05"}
                    disabled={running}
                    value={opts[o.key]}
                    oninput={(e) => (opts[o.key] = e.currentTarget.value)}
                    class="num min-w-0 flex-1 bg-transparent text-right text-[13px] outline-none"
                    aria-label={o.label}
                  />
                </label>
              {/if}
            </div>
          {:else}
            <p class="px-4 py-4 text-[13px] text-muted">Nothing in this group for this build.</p>
          {/each}
        </div>
      </section>
    {/if}

    <div class="flex items-center gap-3">
      {#if feel === "keys"}
        <label class="field w-72">
          <Search class="size-3.5 text-faint" />
          <input bind:value={query} placeholder="Find an action or a key" class="min-w-0 flex-1 bg-transparent text-[13px] outline-none placeholder:text-faint" />
        </label>
      {/if}
      <span class="flex-1"></span>
      {#if dirty}
        <span class="text-xs text-muted">{dirty} change{dirty === 1 ? "" : "s"}</span>
        <Button size="sm" variant="ghost" onclick={() => file && take(file)}><RotateCcw class="size-3.5" />Undo</Button>
        <Button size="sm" variant="primary" busy={saving} disabled={running} onclick={() => void save()}><Save class="size-3.5" />Save</Button>
      {/if}
    </div>

    {#if feel === "keys"}
    <div class="grid grid-cols-2 gap-4 max-xl:grid-cols-1">
      {#each groups as g, gi (g.name)}
        <section class="panel rise p-0" style="--i: {gi}">
          <h3 class="border-b border-line px-4 py-2.5 eyebrow">{g.name}</h3>
          <div class="flex flex-col divide-y divide-line">
            {#each g.rows as b (b.key)}
              {@const keys = keysOf(values[b.key] ?? "none")}
              {@const mine = clash[b.key] ?? {}}
              {@const changed = values[b.key] !== b.value}
              <div class="flex items-center gap-3 px-4 py-2 {capturing?.key === b.key ? 'bg-accent/8' : ''}">
                <div class="min-w-0 flex-1" title={b.about}>
                  <p class="truncate text-[13px] font-medium">
                    {b.label}{#if changed}<span class="ml-1.5 inline-block size-1.5 rounded-full bg-accent align-middle" title="Changed, not saved"></span>{/if}
                  </p>
                  <p class="truncate text-[11px] text-faint">{b.about}</p>
                </div>
                <div class="flex shrink-0 flex-wrap items-center justify-end gap-1">
                  {#each keys as k (k)}
                    {@const others = mine[k]}
                    <span
                      class="keycap group {others ? 'keycap-clash' : ''}"
                      title={others ? `Also: ${others.join(", ")}` : undefined}
                    >
                      {#if k.startsWith("MOUSE")}<MousePointer2 class="size-3 opacity-70" />{/if}{keyLabel(k)}
                      <button type="button" class="ml-0.5 hidden rounded-sm opacity-60 group-hover:inline-grid hover:opacity-100 disabled:hidden" aria-label="Remove {keyLabel(k)} from {b.label}" disabled={running} onclick={() => drop(b, k)}><X class="size-3" /></button>
                    </span>
                  {:else}
                    <span class="text-[11px] text-faint italic">no key</span>
                  {/each}
                  <button
                    type="button"
                    class="grid size-6 place-items-center rounded-md border border-dashed border-line-strong text-faint transition-colors hover:border-accent/60 hover:text-accent-strong disabled:opacity-40"
                    aria-label="Add a key to {b.label}"
                    disabled={running || keys.length >= 4}
                    onclick={() => (capturing = b)}><Plus class="size-3" /></button
                  >
                </div>
              </div>
            {/each}
          </div>
        </section>
      {/each}
    </div>
    {/if}
  </div>
{/if}

{#if capturing}
  <!-- Waits for one key or mouse button. Esc binds Esc; Cancel stops waiting. -->
  <div class="fixed inset-0 z-50 grid place-items-center bg-black/60 backdrop-blur-sm animate-fade-in" role="dialog" aria-modal="true" aria-label="Press a key">
    <div class="panel w-[420px] p-6 text-center animate-pop-in">
      <p class="eyebrow">Add a key to</p>
      <p class="mt-1 font-display text-[24px] leading-tight font-bold tracking-wide uppercase">{capturing.label}</p>
      <button
        type="button"
        class="mt-5 grid h-28 w-full place-items-center rounded-lg border border-dashed border-accent/50 bg-accent/6 text-sm text-muted"
        onmousedown={onPad}
        oncontextmenu={(e) => e.preventDefault()}
      >
        <span><span class="block font-semibold text-fg">Press a key</span>or click here with any mouse button</span>
      </button>
      <Button class="mt-4" variant="ghost" size="sm" onmousedown={(e) => e.stopPropagation()} onclick={() => (capturing = null)}>Cancel</Button>
    </div>
  </div>
{/if}

<Confirm
  bind:open={presetOpen}
  title={presetAsk === "classic" ? "Put the Classic PC keys in place?" : "Use larp's built-in keys (Modern)?"}
  body={presetAsk === "classic"
    ? "Every action gets the Classic PC key. Your own keys in this file are replaced; the options stay. A copy of the file is kept as controls.ini.bak."
    : "Every key line is taken out of the file, so larp's own layout counts. The options stay. A copy of the file is kept as controls.ini.bak."}
  action="Put in place"
  onConfirm={() => presetAsk && void preset(presetAsk)}
/>

<style>
  .keycap {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    height: 24px;
    min-width: 24px;
    justify-content: center;
    padding: 0 7px;
    border-radius: 5px;
    border: 1px solid var(--border-strong);
    border-bottom-width: 2px;
    background: rgb(255 255 255 / 0.05);
    font-size: 11.5px;
    font-weight: 700;
    letter-spacing: 0.02em;
    color: var(--text);
  }
  .keycap-clash {
    border-color: color-mix(in oklab, var(--warn) 70%, transparent);
    background: color-mix(in oklab, var(--warn) 14%, transparent);
    color: var(--warn);
  }
</style>
