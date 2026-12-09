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
      <h1 class="page-title">Sessions</h1>
      <p class="mt-1 text-muted">Every time you played: frame rate from the build's log, how long, and how it ended.</p>
    </div>
    {#if sessions?.length}<Button variant="danger" size="sm" onclick={() => (confirmClear = true)}>Clear all</Button>{/if}
  </div>

  <div class="min-h-0 flex-1 overflow-y-auto px-8 pb-8">
    {#if sessions === null}
      <div class="h-40 skeleton rounded-lg"></div>
    {:else if sessions.length === 0}
      <Empty title="No sessions yet" body="Play a build from the Library. When the game closes, its session shows here." />
    {:else}
      <div class="mb-7 grid grid-cols-[repeat(auto-fill,minmax(280px,1fr))] gap-3">
        {#each summary as b, k (b.build)}
          {@const tone = b.avg === null ? "var(--text-faint)" : b.avg >= 30 ? "var(--ok)" : b.avg >= 24 ? "var(--warn)" : "var(--bad)"}
          <div class="panel stripe rise p-4 pl-5" style="--i: {k}; --tone: {tone}">
            <p class="truncate font-display text-[17px] leading-tight font-bold tracking-wide uppercase">{b.name}</p>
            <p class="mt-2 num text-[34px] leading-none">{num(b.avg)}<span class="ml-1.5 eyebrow">fps avg</span></p>
            <div class="meter mt-3">
              <div class="absolute inset-y-0 left-0" style:width="{Math.max(4, Math.min(100, ((b.avg ?? 0) / 60) * 100))}%" style:background={tone}></div>
              <div class="absolute inset-y-0 left-1/2 w-px bg-white/30"></div>
            </div>
            <p class="mt-2 text-xs text-muted">
              1% low {num(b.low1)} · {b.count} {b.count === 1 ? "session" : "sessions"} · {duration(b.played)}{b.crashes ? ` · ${b.crashes} crashed` : ""}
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
      <div class="panel overflow-hidden p-0!">
        <div class="flex flex-col divide-y divide-line">
          {#each shown as s, k (s.started)}<SessionRow bare {s} i={k + summary.length} showName={filter === "all"} />{/each}
        </div>
      </div>
    {/if}
  </div>
</div>

<Confirm bind:open={confirmClear} title="Clear all sessions?" body="This forgets every recorded session. The builds' own logs stay." action="Clear" danger onConfirm={() => void clear()} />
