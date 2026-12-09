<script lang="ts">
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { duration, num } from "$lib/services/format";
  import type { Session } from "$lib/types";
  import Button from "$lib/components/ui/Button.svelte";
  import Empty from "$lib/components/ui/Empty.svelte";
  import Confirm from "$lib/components/ui/Confirm.svelte";
  import Segmented from "$lib/components/ui/Segmented.svelte";
  import SessionRow from "$lib/components/library/SessionRow.svelte";

  let sessions = $state<Session[] | null>(null);
  let confirmClear = $state(false);
  let filter = $state("all");

  async function load() {
    sessions = (await app.run(() => api.sessions())) ?? [];
  }
  $effect(() => {
    void app.running;
    void load();
  });

  const builds = $derived([...new Set((sessions ?? []).map((s) => s.build))]);
  const shown = $derived((sessions ?? []).filter((s) => filter === "all" || s.build === filter));

  /** Per build: how many sessions, time played, the mean of the sessions' averages and 1 % lows. */
  const summary = $derived.by(() => {
    const by = new Map<string, Session[]>();
    for (const s of sessions ?? []) by.set(s.build, [...(by.get(s.build) ?? []), s]);
    return [...by.entries()].map(([build, list]) => {
      const withFps = list.filter((s) => s.fps.avg !== null);
      const mean = (f: (s: Session) => number | null) => {
        const v = withFps.map(f).filter((x): x is number => x !== null);
        return v.length ? v.reduce((a, b) => a + b, 0) / v.length : null;
      };
      return {
        build,
        name: list[0]?.name ?? build,
        count: list.length,
        played: list.reduce((a, s) => a + (s.ended - s.started), 0),
        avg: mean((s) => s.fps.avg),
        low1: mean((s) => s.fps.low1),
        crashes: list.filter((s) => s.ended_how === "crashed").length,
      };
    });
  });

  async function clear() {
    const ok = await app.run(() => api.clearSessions());
    if (ok !== null) await load();
  }
</script>

<div class="page-glow flex h-full flex-col">
  <div class="flex items-end gap-4 px-8 pt-8 pb-5">
    <div class="flex-1">
      <h1 class="font-display text-[28px] leading-tight font-semibold">Sessions</h1>
      <p class="mt-1 text-muted">Every time you played: frame rate from the build's log, how long, and how it ended.</p>
    </div>
    {#if sessions?.length}<Button variant="danger" size="sm" onclick={() => (confirmClear = true)}>Clear all</Button>{/if}
  </div>

  <div class="min-h-0 flex-1 overflow-y-auto px-8 pb-8">
    {#if sessions === null}
      <div class="h-40 animate-pulse rounded-lg bg-surface"></div>
    {:else if sessions.length === 0}
      <Empty title="No sessions yet" body="Play a build from the Library. When the game closes, its session shows here." />
    {:else}
      <div class="mb-7 grid grid-cols-[repeat(auto-fill,minmax(260px,1fr))] gap-3">
        {#each summary as b (b.build)}
          <div class="panel p-4">
            <p class="truncate font-display font-semibold">{b.name}</p>
            <p class="mt-2 font-display text-3xl font-semibold tabular">{num(b.avg)}<span class="ml-1 text-xs font-medium text-muted">fps avg</span></p>
            <div class="mt-3 h-1.5 overflow-hidden rounded-full bg-surface-3">
              <div class="h-full rounded-full bg-accent" style:width="{Math.max(4, Math.min(100, ((b.avg ?? 0) / 60) * 100))}%"></div>
            </div>
            <p class="mt-2 text-xs text-muted">
              1 % low {num(b.low1)} · {b.count} sessions · {duration(b.played)}{b.crashes ? ` · ${b.crashes} crashed` : ""}
            </p>
          </div>
        {/each}
      </div>

      <div class="mb-3 flex items-center gap-3">
        <h3 class="flex-1 eyebrow">All sessions</h3>
        {#if builds.length > 1}
          <Segmented
            label="Build"
            value={filter}
            options={[{ value: "all", label: "All" }, ...summary.map((b) => ({ value: b.build, label: b.name }))]}
            onChange={(v) => (filter = v)}
          />
        {/if}
      </div>
      <div class="grid grid-cols-[repeat(auto-fill,minmax(320px,1fr))] gap-3">
        {#each shown as s (s.started)}<SessionRow {s} showName={filter === "all"} />{/each}
      </div>
    {/if}
  </div>
</div>

<Confirm bind:open={confirmClear} title="Clear all sessions?" body="This forgets every recorded session. The builds' own logs stay." action="Clear" danger onConfirm={() => void clear()} />
