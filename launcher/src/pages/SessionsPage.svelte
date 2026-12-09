<script lang="ts">
  import { History } from "@lucide/svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { changes } from "$lib/stores/changes.svelte";
  import { toasts } from "$lib/stores/toast.svelte";
  import { duration, num } from "$lib/services/format";
  import type { Session } from "$lib/types";
  import Button from "$lib/components/ui/Button.svelte";
  import Empty from "$lib/components/ui/Empty.svelte";
  import Confirm from "$lib/components/ui/Confirm.svelte";
  import Segmented from "$lib/components/ui/Segmented.svelte";
  import SessionRow from "$lib/components/library/SessionRow.svelte";
  import SessionSheet from "$lib/components/library/SessionSheet.svelte";

  let sessions = $state<Session[] | null>(null);
  let confirmClear = $state(false);
  let filter = $state("all");
  let opened = $state<Session | null>(null);
  let doomed = $state<Session | null>(null);
  let confirmDelete = $state(false);

  async function load() {
    sessions = (await app.run(() => api.sessions())) ?? [];
  }
  $effect(() => {
    void app.running;
    void changes.sessions;
    void load();
  });

  const builds = $derived([...new Set((sessions ?? []).map((s) => s.build))]);
  const shown = $derived((sessions ?? []).filter((s) => filter === "all" || s.build === filter));

  const summary = $derived.by(() => {
    const list = shown;
    const withFps = list.filter((s) => s.fps.avg !== null);
    const mean = (f: (s: Session) => number | null) => {
      const v = withFps.map(f).filter((x): x is number => x !== null);
      return v.length ? v.reduce((a, b) => a + b, 0) / v.length : null;
    };
    return {
      count: list.length,
      played: list.reduce((a, s) => a + (s.ended - s.started), 0),
      avg: mean((s) => s.fps.avg),
      low1: mean((s) => s.fps.low1),
      crashes: list.filter((s) => s.ended_how === "crashed").length,
    };
  });

  const names = $derived.by(() => {
    const map = new Map<string, string>();
    for (const s of sessions ?? []) if (!map.has(s.build)) map.set(s.build, s.name);
    return [...map.entries()].map(([build, name]) => ({ value: build, label: name }));
  });

  const tone = (v: number | null) => (v === null ? "var(--text-faint)" : v >= 30 ? "var(--ok)" : v >= 24 ? "var(--warn)" : "var(--bad)");

  async function clear() {
    const ok = await app.run(() => api.clearSessions());
    if (ok !== null) await load();
    void app.loadSessions();
  }

  async function remove() {
    const s = doomed;
    if (!s) return;
    const ok = await app.run(() => api.deleteSession(s.build, s.started));
    if (ok !== null) {
      sessions = (sessions ?? []).filter((x) => !(x.build === s.build && x.started === s.started));
      if (opened?.started === s.started && opened.build === s.build) opened = null;
      toasts.show("Session deleted.", "ok");
    }
    doomed = null;
    void app.loadSessions();
  }

  /** The shown sessions by day, newest first, each day with its play time. */
  const days = $derived.by(() => {
    const out: { key: string; label: string; list: Session[]; played: number }[] = [];
    const today = new Date();
    const yesterday = new Date(today);
    yesterday.setDate(today.getDate() - 1);
    const same = (a: Date, b: Date) => a.toDateString() === b.toDateString();
    for (const s of shown) {
      const d = new Date(s.started * 1000);
      const key = d.toDateString();
      let day = out.find((x) => x.key === key);
      if (!day) {
        const label = same(d, today) ? "Today" : same(d, yesterday) ? "Yesterday" : d.toLocaleDateString(undefined, { weekday: "long", month: "short", day: "numeric", year: d.getFullYear() === today.getFullYear() ? undefined : "numeric" });
        day = { key, label, list: [], played: 0 };
        out.push(day);
      }
      day.list.push(s);
      day.played += s.ended - s.started;
    }
    return out;
  });
</script>

<div class="page-glow flex h-full min-h-0 flex-col">
  <div class="flex items-end gap-4 px-8 pt-8 pb-4">
    <div class="flex-1">
      <h1 class="page-title flex items-center gap-3"><span class="icon-well"><History /></span>Sessions</h1>
      <p class="mt-1 text-muted">Every time you played: frame rate, how long, and how it ended.</p>
    </div>
    {#if builds.length > 1}
      <Segmented label="Build" value={filter} options={[{ value: "all", label: "All" }, ...names]} onChange={(v) => (filter = v)} />
    {/if}
    {#if sessions?.length}<Button variant="danger" size="sm" onclick={() => (confirmClear = true)}>Clear all</Button>{/if}
  </div>

  <div class="flex min-h-0 flex-1 flex-col px-8 pb-8">
    {#if sessions === null}
      <div class="h-40 skeleton rounded-lg"></div>
    {:else if sessions.length === 0}
      <Empty title="No sessions yet" body="Play a build. When the game closes, its session shows here." />
    {:else}
      <div class="panel flex min-h-0 flex-1 flex-col overflow-hidden">
        <div class="grid shrink-0 grid-cols-5 divide-x divide-line border-b border-line">
          {#each [
            { n: String(summary.count), l: summary.count === 1 ? "Session" : "Sessions", c: "var(--text)" },
            { n: summary.played ? duration(summary.played) : "—", l: "Played", c: "var(--text)" },
            { n: num(summary.avg), l: "fps avg", c: tone(summary.avg) },
            { n: num(summary.low1), l: "1% low", c: tone(summary.low1) },
            { n: String(summary.crashes), l: summary.crashes === 1 ? "Crash" : "Crashes", c: summary.crashes ? "var(--bad)" : "var(--text)" },
          ] as t, k (t.l)}
            <div class="rise px-5 py-4" style="--i: {k}">
              <p class="eyebrow">{t.l}</p>
              <p class="num mt-1.5 text-[32px] leading-none" style:color={t.c}>{t.n}</p>
            </div>
          {/each}
        </div>
        <p class="border-b border-line px-5 py-2 text-[11px] text-faint">Click a session for its frame rate over time, how it ended and the errors its log had.</p>
        <div class="min-h-0 flex-1 overflow-y-auto bg-black/25 px-3 pb-3">
          {#each days as day (day.key)}
            <div class="sticky top-0 z-20 -mx-3 flex items-baseline gap-3 bg-[#0d0d11]/92 px-6 pt-4 pb-2 backdrop-blur-md">
              <h3 class="text-[11px] font-bold tracking-[0.14em] text-muted uppercase">{day.label}</h3>
              <span class="text-[11px] text-faint">{day.list.length} {day.list.length === 1 ? "session" : "sessions"} · {duration(day.played)}</span>
            </div>
            <div class="overflow-hidden rounded-lg border border-line bg-card divide-y divide-line">
              {#each day.list as s, k (`${s.build}-${s.started}`)}
                <SessionRow
                  bare
                  {s}
                  i={k}
                  timeOnly
                  showName={filter === "all"}
                  onOpen={() => (opened = s)}
                  onDelete={() => {
                    doomed = s;
                    confirmDelete = true;
                  }}
                />
              {/each}
            </div>
          {/each}
        </div>
      </div>
    {/if}
  </div>
</div>

{#if opened}
  {#key opened.started}
    <SessionSheet s={opened} onClose={() => (opened = null)} />
  {/key}
{/if}

<Confirm
  bind:open={confirmDelete}
  title="Delete this session?"
  body={doomed ? `${doomed.name}, ${new Date(doomed.started * 1000).toLocaleString()}: its frame rate and how it ended are forgotten. The build's own logs stay.` : ""}
  action="Delete"
  danger
  onConfirm={() => void remove()}
/>

<Confirm bind:open={confirmClear} title="Clear all sessions?" body="This forgets every recorded session. The builds' own logs stay." action="Clear" danger onConfirm={() => void clear()} />
