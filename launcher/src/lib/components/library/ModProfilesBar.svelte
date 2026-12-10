<script lang="ts">
  import { Layers, Save, X, Power, PowerOff, Check } from "@lucide/svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { changes } from "$lib/stores/changes.svelte";
  import { toasts } from "$lib/stores/toast.svelte";
  import { num } from "$lib/services/format";
  import { modCost } from "$lib/services/sessions";
  import type { BuildMods, Install, ModProfiles } from "$lib/types";
  import Button from "$lib/components/ui/Button.svelte";
  import Confirm from "$lib/components/ui/Confirm.svelte";

  interface Props {
    inst: Install;
    /** The files after a profile or all on / off switched them. */
    onFiles: (m: BuildMods) => void;
    /** Changes whenever the files were switched elsewhere, so `active` is read again. */
    stamp: number;
  }
  let { inst, onFiles, stamp }: Props = $props();

  let profiles = $state<ModProfiles | null>(null);
  let naming = $state(false);
  let name = $state("");
  let busy = $state<string | null>(null);
  let dropping = $state<string | null>(null);
  let confirmOpen = $state(false);
  const running = $derived(app.running === inst.id);
  const cost = $derived(profiles?.active ? modCost(app.sessionsOf(inst.id), profiles.active) : null);

  $effect(() => {
    void stamp;
    void changes.mods;
    const id = inst.id;
    void api.modProfiles(id).then((p) => (profiles = p)).catch(() => undefined);
  });

  async function files() {
    const m = await app.run(() => api.buildMods(inst.id));
    if (m) onFiles(m);
  }

  async function apply(n: string) {
    busy = n;
    const p = await app.run(() => api.applyModProfile(inst.id, n));
    busy = null;
    if (!p) return;
    profiles = p;
    await files();
    toasts.show(`Profile "${n}" is in place.`, "ok");
  }

  async function save() {
    busy = "save";
    const p = await app.run(() => api.saveModProfile(inst.id, name));
    busy = null;
    if (!p) return;
    profiles = p;
    toasts.show(`Saved "${name.trim()}".`, "ok");
    name = "";
    naming = false;
  }

  async function all(on: boolean) {
    busy = on ? "on" : "off";
    const m = await app.run(() => api.setAllMods(inst.id, on));
    busy = null;
    if (!m) return;
    onFiles(m);
    profiles = await api.modProfiles(inst.id).catch(() => profiles);
  }

  async function drop(n: string) {
    const p = await app.run(() => api.deleteModProfile(inst.id, n));
    if (p) profiles = p;
  }
</script>

<section class="panel stripe relative overflow-hidden p-4 pl-5">
  <div class="flex flex-wrap items-center gap-3">
    <span class="icon-well size-9"><Layers class="size-4" /></span>
    <div class="min-w-0 flex-1">
      <p class="font-display text-[17px] leading-tight font-bold tracking-wide uppercase">Mod profiles</p>
      <p class="text-xs text-muted">
        {#if profiles?.active}Now: <span class="font-semibold text-accent-strong">{profiles.active}</span>. {/if}A profile remembers which files are on. Switching turns the others off.
        {#if cost} Last {cost.withN} with it {num(cost.withAvg)} avg, last {cost.bareN} with mods off {num(cost.bareAvg)}.{/if}
      </p>
    </div>
    <Button size="sm" variant="ghost" busy={busy === "on"} disabled={running || !!busy} onclick={() => void all(true)}><Power class="size-3.5" />All on</Button>
    <Button size="sm" variant="ghost" busy={busy === "off"} disabled={running || !!busy} onclick={() => void all(false)}><PowerOff class="size-3.5" />All off</Button>
    {#if !naming}
      <Button size="sm" disabled={running} onclick={() => (naming = true)}><Save class="size-3.5" />Save current as…</Button>
    {/if}
  </div>

  {#if naming}
    <form
      class="mt-3 flex items-center gap-2"
      onsubmit={(e) => {
        e.preventDefault();
        if (name.trim()) void save();
      }}
    >
      <label class="field flex-1">
        <!-- svelte-ignore a11y_autofocus -->
        <input class="min-w-0 flex-1 bg-transparent text-[13px] outline-none placeholder:text-faint" maxlength="32" placeholder="Vanilla, Full, Trainer only…" bind:value={name} autofocus aria-label="Profile name" />
      </label>
      <Button size="sm" variant="primary" type="submit" busy={busy === "save"} disabled={!name.trim()}>Save</Button>
      <Button size="sm" variant="ghost" type="button" onclick={() => ((naming = false), (name = ""))}>Cancel</Button>
    </form>
  {/if}

  {#if profiles && profiles.profiles.length}
    <div class="mt-3 flex flex-wrap gap-2">
      {#each profiles.profiles as p (p.name)}
        {@const on = profiles.active === p.name}
        <span class="group flex items-center overflow-hidden rounded-md border transition-colors {on ? 'border-accent/50 bg-accent-soft' : 'border-line bg-white/3 hover:border-white/20'}">
          <button
            type="button"
            class="flex h-7 items-center gap-1.5 pr-2 pl-2.5 text-[12px] font-semibold disabled:opacity-50 {on ? 'text-accent-strong' : 'text-fg'}"
            disabled={running || !!busy || on}
            title={on ? "In place now" : `Turn on the ${p.on.length} files of "${p.name}" and the rest off`}
            onclick={() => void apply(p.name)}
          >
            {#if on}<Check class="size-3.5" />{/if}{p.name}
            <span class="text-[10.5px] font-bold text-faint">{p.on.length}</span>
          </button>
          <button
            type="button"
            class="grid h-7 w-6 place-items-center border-l border-line text-faint hover:bg-bad/12 hover:text-bad"
            aria-label="Delete the profile {p.name}"
            onclick={() => ((dropping = p.name), (confirmOpen = true))}><X class="size-3" /></button
          >
        </span>
      {/each}
    </div>
  {/if}
</section>

<Confirm
  bind:open={confirmOpen}
  title="Delete the profile {dropping ?? ''}?"
  body="Only the profile goes. The mod files stay as they are now."
  action="Delete"
  danger
  onConfirm={() => dropping && void drop(dropping)}
/>
