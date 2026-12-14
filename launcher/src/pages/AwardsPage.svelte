<script lang="ts">
  import { Trophy } from "@lucide/svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { changes } from "$lib/stores/changes.svelte";
  import type { Award, Awards } from "$lib/types";
  import Switch from "$lib/components/ui/Switch.svelte";

  let awards = $state<Awards | null>(null);
  let loaded = $state(false);
  let filter = $state<"all" | "unlocked" | "locked">("all");
  let reveal = $state(false);

  const build = $derived(app.selected);
  const story = $derived(awards?.percent ?? null);

  $effect(() => {
    const id = build?.id ?? "";
    void changes.saves;
    if (!id) {
      awards = null;
      loaded = true;
      return;
    }
    let on = true;
    loaded = false;
    void api.saves(id).then((v) => {
      if (!on) return;
      awards = v.awards ?? null;
      loaded = true;
    });
    return () => {
      on = false;
    };
  });

  const rows = $derived.by((): Award[] => {
    const items = awards?.items ?? [];
    return items.filter((a) => {
      if (filter === "unlocked") return a.unlocked;
      if (filter === "locked") return !a.unlocked;
      return true;
    });
  });

  function shown(a: Award): boolean {
    return a.unlocked || !a.secret || reveal;
  }
</script>

<div class="page-glow h-full overflow-y-auto px-8 pt-8 pb-10">
  <h1 class="page-title flex items-center gap-3"><span class="icon-well"><Trophy /></span>Achievements</h1>
  <p class="mt-1 mb-2 text-muted">The list the story save keeps for {build?.name ?? "this build"}.</p>

  {#if !build}
    <p class="panel mt-6 px-5 py-4 text-[13px] text-muted">Install a build, then play. The awards are read from its story save.</p>
  {:else if !loaded}
    <div class="skeleton mt-6 h-28 rounded-2xl"></div>
  {:else if !awards}
    <p class="panel mt-6 px-5 py-4 text-[13px] text-muted">Not read yet. Play once and the story save is read from there.</p>
  {:else}
    <section class="panel mt-6 flex flex-wrap items-center gap-6 px-5 py-4">
      <div>
        <p class="eyebrow">Gamerscore</p>
        <p class="mt-2 num text-[36px] leading-none">{awards.score}<span class="text-[16px] text-muted"> / {awards.score_total}G</span></p>
      </div>
      <div
        class="grid size-16 place-items-center rounded-full"
        style="background: conic-gradient(var(--accent) {(awards.total ? (awards.unlocked / awards.total) * 100 : 0)}%, rgb(255 255 255 / 0.08) 0)"
      >
        <div class="grid size-[52px] place-items-center rounded-full bg-[var(--card)] text-center">
          <span class="num text-[12px] leading-tight">{awards.unlocked}/{awards.total}</span>
        </div>
      </div>
      <div class="min-w-0 flex-1">
        <p class="eyebrow">Story</p>
        <p class="mt-2 text-[13px] text-muted">{story == null ? "Not read yet" : `${Math.round(story * 10) / 10}% complete`}</p>
        <p class="mt-1 text-[12px] text-faint">Unlocks are recorded when the game writes a story save.</p>
      </div>
    </section>

    <div class="mt-4 flex flex-wrap items-center gap-2">
      <button type="button" class="chip press" aria-pressed={filter === "all"} onclick={() => (filter = "all")}>All {awards.total}</button>
      <button type="button" class="chip press" aria-pressed={filter === "unlocked"} onclick={() => (filter = "unlocked")}>Unlocked {awards.unlocked}</button>
      <button type="button" class="chip press" aria-pressed={filter === "locked"} onclick={() => (filter = "locked")}>Locked {awards.total - awards.unlocked}</button>
      <span class="flex-1"></span>
      <span class="text-[12px] text-muted">Reveal secrets</span>
      <Switch label="Reveal secrets" bind:checked={reveal} />
    </div>

    <div class="mt-3 flex flex-col gap-2">
      {#each rows as a (a.id)}
        <article class="panel flex items-center gap-4 px-4 py-3">
          <div class="grid size-12 shrink-0 place-items-center rounded-lg bg-white/5 text-[18px] font-semibold text-faint">
            {#if shown(a)}{a.unlocked ? "✓" : a.name.slice(0, 1)}{:else}?{/if}
          </div>
          <div class="min-w-0 flex-1">
            <p class="truncate text-[14px] font-semibold">{shown(a) ? a.name : "Secret achievement"}</p>
            <p class="mt-0.5 truncate text-[12px] text-muted">{shown(a) ? a.about : "Hidden until you unlock it or reveal secrets."}</p>
          </div>
          <span class="num text-[14px] text-muted">{a.points}G</span>
        </article>
      {:else}
        <p class="panel px-5 py-4 text-[13px] text-muted">None in this filter.</p>
      {/each}
    </div>
  {/if}
</div>
