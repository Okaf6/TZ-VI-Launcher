<script lang="ts">
  import { DoorOpen, FlaskConical, Plane, Warehouse } from "@lucide/svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import type { ExpStatus } from "$lib/types";
  import Switch from "$lib/components/ui/Switch.svelte";

  let status = $state<ExpStatus | null>(null);

  $effect(() => {
    if (app.status?.config.experimental !== true) {
      app.open("library");
      return;
    }
    const id = app.selected?.id ?? "";
    void api.experimentalStatus(id).then((s) => {
      status = s;
    });
  });

  async function setFeature(feature: string, on: boolean) {
    const id = app.selected?.id ?? "";
    const next = await app.run(() => api.experimentalSet(id, feature, on));
    if (next) status = next;
  }
</script>

<div class="page-glow h-full overflow-y-auto px-8 pt-8 pb-10">
  <h1 class="page-title flex items-center gap-3"><span class="icon-well"><FlaskConical /></span>Experimental</h1>
  <p class="mt-1 mb-6 max-w-2xl text-muted">
    Things still being tried. Each one has its own switch. The menu is copied into mods. The height cap is written into the running game, and only when the height values are the ones this knows.
  </p>

  <section class="panel rise p-0" style="--i: 0" data-jump="exp-menu">
    <div class="flex items-start justify-between gap-4 border-b border-line px-5 py-4">
      <div class="flex min-w-0 items-start gap-4">
        <span class="grid size-9 shrink-0 place-items-center rounded-lg bg-accent/15 text-accent-strong"><FlaskConical class="size-4" /></span>
        <div class="min-w-0">
          <p class="font-display text-[17px] leading-tight font-bold tracking-wide uppercase">TZ-VI menu</p>
          <p class="mt-1 text-[13px] text-muted">A story-mode menu in the game. ViceHook loads it. The name on screen is TZ-VI.</p>
        </div>
      </div>
      <Switch label="TZ-VI menu" checked={status?.menu === true} onChange={(v) => void setFeature("menu", v)} />
    </div>
    <div class="px-5 py-4 text-[13px] text-muted">
      {#if status}
        <p>{status.note}</p>
        {#if status.mods}
          <p class="mt-2 truncate text-xs text-faint selectable">{status.mods}</p>
        {/if}
      {:else}
        <p>Checking this build.</p>
      {/if}
    </div>
  </section>

  <section class="panel rise mt-4 p-0" style="--i: 1" data-jump="exp-sky">
    <div class="flex items-start justify-between gap-4 border-b border-line px-5 py-4">
      <div class="flex min-w-0 items-start gap-4">
        <span class="grid size-9 shrink-0 place-items-center rounded-lg bg-accent/15 text-accent-strong"><Plane class="size-4" /></span>
        <div class="min-w-0">
          <p class="font-display text-[17px] leading-tight font-bold tracking-wide uppercase">The sky is not a ceiling</p>
          <p class="mt-1 text-[13px] text-muted">Aircraft stop at a height the game sets. On raises that cap. Off puts it back. Nothing is written unless the height values are the ones this expects.</p>
        </div>
      </div>
      <Switch label="Height cap" checked={status?.sky === true} onChange={(v) => void setFeature("sky", v)} />
    </div>
    <div class="px-5 py-4 text-[13px] text-muted">
      <p>{status?.sky_note ?? "Checking this build."}</p>
    </div>
  </section>

  <section class="panel rise mt-4 p-0" style="--i: 2" data-jump="exp-garage">
    <div class="flex items-start justify-between gap-4 border-b border-line px-5 py-4">
      <div class="flex min-w-0 items-start gap-4">
        <span class="grid size-9 shrink-0 place-items-center rounded-lg bg-accent/15 text-accent-strong"><Warehouse class="size-4" /></span>
        <div class="min-w-0">
          <p class="font-display text-[17px] leading-tight font-bold tracking-wide uppercase">Garage space</p>
          <p class="mt-1 text-[13px] text-muted">The house garage holds a handful of cars. Opening it out to 99 slots needs the layout addresses, and those are not verified, so this stays off.</p>
        </div>
      </div>
      <Switch label="Garage space" checked={false} disabled />
    </div>
  </section>

  <section class="panel rise mt-4 p-0" style="--i: 3" data-jump="exp-doors">
    <div class="flex items-start justify-between gap-4 border-b border-line px-5 py-4">
      <div class="flex min-w-0 items-start gap-4">
        <span class="grid size-9 shrink-0 place-items-center rounded-lg bg-accent/15 text-accent-strong"><DoorOpen class="size-4" /></span>
        <div class="min-w-0">
          <p class="font-display text-[17px] leading-tight font-bold tracking-wide uppercase">Doors that open</p>
          <p class="mt-1 text-[13px] text-muted">Interiors you can see but not enter. The calls that open them are not verified in the script hook this uses, so this stays off.</p>
        </div>
      </div>
      <Switch label="Doors that open" checked={false} disabled />
    </div>
  </section>
</div>
