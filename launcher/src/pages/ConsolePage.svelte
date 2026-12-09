<script lang="ts">
  import { Search, FolderOpen, Terminal } from "@lucide/svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import type { LogTail } from "$lib/types";
  import Select from "$lib/components/ui/Select.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import Empty from "$lib/components/ui/Empty.svelte";
  import Segmented from "$lib/components/ui/Segmented.svelte";

  type View = "game" | "all" | "mods";

  let build = $state(app.running ?? app.selected?.id ?? "");
  let view = $state<View>("game");
  /** With "mods": one mod's log, or "mods" for all of them. */
  let modLog = $state("mods");
  const source = $derived(view === "mods" ? modLog : view);
  let tail = $state<LogTail | null>(null);
  let filter = $state("");
  let box = $state<HTMLPreElement | null>(null);

  $effect(() => {
    const id = build;
    const which = source;
    if (!id) return;
    const poll = async () => {
      const t = await api.logTail(id, which).catch(() => null);
      if (!t) return;
      tail = t;
      if (view === "mods" && modLog !== "mods" && !t.sources.some((s) => s.id === modLog)) modLog = "mods";
    };
    void poll();
    const timer = window.setInterval(() => void poll(), app.running === id ? 1200 : 3000);
    return () => window.clearInterval(timer);
  });

  const lines = $derived.by(() => {
    const all = (tail?.text ?? "").split(/\r?\n/);
    const q = filter.trim().toLowerCase();
    return (q ? all.filter((l) => l.toLowerCase().includes(q)) : all).slice(-2000);
  });

  $effect(() => {
    void lines.length;
    if (box && box.scrollHeight - box.scrollTop - box.clientHeight < 120) box.scrollTop = box.scrollHeight;
  });

  const modLogs = $derived((tail?.sources ?? []).filter((x) => x.kind === "mod"));
  const counts = $derived.by(() => {
    let errors = 0;
    let warnings = 0;
    for (const l of lines) {
      if (BAD.test(l)) errors += 1;
      else if (WARN.test(l)) warnings += 1;
    }
    return { errors, warnings };
  });

  // How a log line is coloured. Text is white; what a line *is* gets a colour: its level,
  // its source tag, times, key=value pairs, numbers, paths. Nothing here touches the HTML:
  // every piece is a text node with a class.
  const BAD = /\bexit -\d+|\b(error|errors|fatal|panic|panicked|failed|failure|crash(ed)?|exception|denied|missing)\b/i;
  const WARN = /\b(warn|warning|deprecated|retry(ing)?|slow|timeout|stall(ed)?)\b/i;
  const GOOD = /\b(ok|ready|loaded|started|success(ful)?|done|hooked|found|enabled|connected)\b/i;
  const LEVEL: Record<string, string> = {
    error: "lv-bad", err: "lv-bad", fatal: "lv-bad", panic: "lv-bad", e: "lv-bad",
    warn: "lv-warn", warning: "lv-warn", w: "lv-warn",
    info: "lv-info", i: "lv-info", notice: "lv-info",
    debug: "lv-dim", trace: "lv-dim", verbose: "lv-dim", d: "lv-dim", t: "lv-dim",
  };
  const TAG_TONES = ["c-violet", "c-cyan", "c-green", "c-amber", "c-pink", "c-blue", "c-lime", "c-orange"];
  function tagTone(tag: string): string {
    const low = tag.toLowerCase();
    if (LEVEL[low]) return LEVEL[low] ?? "";
    let h = 0;
    for (const ch of low) h = (h * 31 + ch.charCodeAt(0)) >>> 0;
    return TAG_TONES[h % TAG_TONES.length] ?? "c-violet";
  }

  type Piece = { t: string; c: string };
  const TOKEN = /(\b\d{1,2}:\d{2}:\d{2}(?:[.,]\d+)?\b|\b\d{4}-\d{2}-\d{2}[T ]?)|([A-Za-z_][\w.-]*=)|([A-Za-z]:\\[^\s"']+|(?:\.{0,2}\/)?(?:[\w.-]+\/)+[\w.-]+)|(\b0x[0-9a-fA-F]+\b|-?\b\d+(?:\.\d+)?(?:\s?(?:ms|fps|mb|gb|kb|mib|gib|%|s|x))?\b)|("[^"]*"|'[^']*')/gi;

  function pieces(text: string, base: string): Piece[] {
    const out: Piece[] = [];
    let at = 0;
    for (const m of text.matchAll(TOKEN)) {
      const i = m.index ?? 0;
      if (i > at) out.push({ t: text.slice(at, i), c: base });
      const c = m[1] ? "tok-time" : m[2] ? "tok-key" : m[3] ? "tok-path" : m[4] ? "tok-num" : "tok-str";
      out.push({ t: m[0], c });
      at = i + m[0].length;
    }
    if (at < text.length) out.push({ t: text.slice(at), c: base });
    return out;
  }

  type Painted = { kind: "head"; name: string } | { kind: "line"; tag: string; tagC: string; parts: Piece[]; row: string };
  function paint(line: string): Painted {
    const head = line.match(/^==> (.*) <==$/);
    if (head) return { kind: "head", name: head[1] ?? "" };
    // "[12:00:01] [WARN] text", "WARN: text", "tag    text" (two spaces after a one-word tag).
    const lead = line.match(/^(\s*(?:\[[^\]]{1,32}\]\s*)+)/);
    let rest = line;
    let tag = "";
    if (lead) {
      tag = (lead[1] ?? "").trimEnd();
      rest = line.slice((lead[1] ?? "").length);
    } else {
      const word = line.match(/^([A-Za-z][\w.-]{0,23})(:\s+|\s{2,})/);
      if (word) {
        tag = word[1] ?? "";
        rest = line.slice((word[0] ?? "").length);
      }
    }
    const levelWord = (tag.match(/\b(error|err|fatal|panic|warn|warning|info|notice|debug|trace|verbose)\b/i)?.[1] ?? "").toLowerCase();
    const tagC = levelWord ? (LEVEL[levelWord] ?? "") : tag.startsWith("[") ? "tok-time" : tag ? tagTone(tag) : "";
    const bad = levelWord ? LEVEL[levelWord] === "lv-bad" : BAD.test(rest);
    const warn = !bad && (levelWord ? LEVEL[levelWord] === "lv-warn" : WARN.test(rest));
    const dim = !bad && !warn && LEVEL[levelWord] === "lv-dim";
    const base = bad ? "lv-bad" : warn ? "lv-warn" : dim ? "lv-dim" : GOOD.test(rest) ? "tx-good" : "tx";
    return { kind: "line", tag, tagC, parts: pieces(rest, base), row: bad ? "row-bad" : warn ? "row-warn" : "" };
  }
</script>

<div class="page-glow flex h-full min-h-0 flex-col">
  <div class="flex items-end gap-3 px-8 pt-8 pb-4">
    <div class="flex-1">
      <h1 class="page-title flex items-center gap-3"><span class="icon-well"><Terminal /></span>Console</h1>
      <p class="mt-1 truncate text-muted">The build's newest game log and the logs its mods write, coloured by what each line is.</p>
    </div>
    {#if app.installs.length}
      <Select class="w-44" label="Build" bind:value={build} options={app.installs.map((i) => ({ value: i.id, label: i.name }))} />
    {/if}
    <Segmented
      label="Which logs"
      value={view}
      options={[
        { value: "game" as View, label: "Game" },
        { value: "all" as View, label: "Game + mods" },
        { value: "mods" as View, label: "Mods" },
      ]}
      onChange={(v) => (view = v)}
    />
    {#if view === "mods" && modLogs.length > 1}
      <Select
        class="w-48"
        label="Mod log"
        value={modLog}
        options={[{ value: "mods", label: "All mods" }, ...modLogs.map((x) => ({ value: x.id, label: x.name }))]}
        onChange={(v) => (modLog = v)}
      />
    {/if}
    <label class="field w-56">
      <Search class="size-3.5 text-faint" />
      <input bind:value={filter} placeholder="Filter lines" class="min-w-0 flex-1 bg-transparent text-[13px] outline-none placeholder:text-faint" />
    </label>
    {#if build}<Button variant="ghost" onclick={() => void app.run(() => api.openBuild(build, view === "mods" ? "mods" : "logs"))}><FolderOpen class="size-3.5" />{view === "mods" ? "Mods" : "Logs"}</Button>{/if}
  </div>
  <div class="flex min-h-0 flex-1 flex-col px-8 pb-8">
    {#if !build}
      <Empty title="Nothing to show" body="Install a build and play it; its log shows here." />
    {:else if !tail}
      <div class="h-40 skeleton rounded-lg"></div>
    {:else if !tail.text && tail.sources.length === 0}
      <Empty title="No log yet" body="This build has not written a log. Play it, or install a mod, and it shows here." />
    {:else if view === "mods" && modLogs.length === 0}
      <Empty title="No mod logs" body="None of this build's mods has written a .log yet. Mods that log write it beside themselves in mods\ or data\shvi." />
    {:else}
      <div class="panel flex min-h-0 flex-1 flex-col overflow-hidden">
        <div class="flex h-10 shrink-0 items-center gap-3 border-b border-line px-4">
          <span class="eyebrow">{view === "game" ? "Game log" : view === "all" ? "Game + mods" : modLog === "mods" ? "All mod logs" : (modLogs.find((x) => x.id === modLog)?.name ?? "Mod log")}</span>
          <span class="min-w-0 flex-1 truncate font-mono text-[11px] text-faint selectable">{tail?.path}</span>
          <span class="text-[11px] text-faint tabular">{lines.length} lines</span>
          {#if counts.warnings}<span class="rounded bg-warn/12 px-1.5 py-0.5 text-[10px] font-bold tracking-[0.08em] text-warn uppercase tabular">{counts.warnings} warn</span>{/if}
          {#if counts.errors}<span class="rounded bg-bad/12 px-1.5 py-0.5 text-[10px] font-bold tracking-[0.08em] text-bad uppercase tabular">{counts.errors} error</span>{/if}
          {#if app.running === build}<span class="flex items-center gap-1.5 text-[10px] font-bold tracking-[0.1em] text-ok uppercase"><span class="live-dot size-1.5 rounded-full bg-ok"></span>Live</span>{/if}
        </div>
        <pre bind:this={box} class="log min-h-0 flex-1 overflow-auto py-3 font-mono text-[12px] leading-[1.7] selectable">{#if !tail.text}<span class="px-4 text-faint">This log is empty so far. It fills as it is written.</span>{:else}{#each lines as line, i (i)}{@const p = paint(line)}{#if p.kind === "head"}<span class="log-head">{p.name}</span>{:else}<span class="log-row {p.row}">{#if p.tag}<span class="log-tag {p.tagC}">{p.tag}</span> {/if}{#each p.parts as part, j (j)}<span class={part.c}>{part.t}</span>{/each}</span>{/if}{"\n"}{/each}{/if}</pre>
      </div>
    {/if}
  </div>
</div>

<style>
  .log {
    background: #08080a;
    color: #ececf1;
  }
  .log-row {
    display: inline-block;
    min-width: 100%;
    padding: 0 16px;
    border-left: 2px solid transparent;
  }
  .log-row:hover {
    background: rgb(255 255 255 / 0.03);
  }
  .row-bad {
    background: color-mix(in oklab, var(--bad) 9%, transparent);
    border-left-color: var(--bad);
  }
  .row-warn {
    background: color-mix(in oklab, var(--warn) 6%, transparent);
    border-left-color: var(--warn);
  }
  .log-head {
    display: inline-block;
    min-width: 100%;
    margin: 6px 0 2px;
    padding: 3px 16px;
    border-top: 1px solid var(--border);
    border-bottom: 1px solid var(--border);
    background: color-mix(in oklab, var(--accent) 10%, transparent);
    color: var(--accent-strong);
    font-weight: 700;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    font-size: 11px;
  }
  .log-tag {
    font-weight: 700;
  }
  .tx {
    color: #ececf1;
  }
  .tx-good {
    color: #b8f5cf;
  }
  .lv-bad {
    color: #ff7b7f;
  }
  .lv-warn {
    color: #f7c75e;
  }
  .lv-info {
    color: #6cb6ff;
  }
  .lv-dim {
    color: #7c7c88;
  }
  .tok-time {
    color: #7c7c88;
  }
  .tok-key {
    color: #b9a8ff;
  }
  .tok-num {
    color: #5fd8ea;
  }
  .tok-path {
    color: #9b9ba6;
    text-decoration: underline dotted rgb(255 255 255 / 0.18);
  }
  .tok-str {
    color: #f6a8d0;
  }
  .c-violet { color: #b9a8ff; }
  .c-cyan { color: #5fd8ea; }
  .c-green { color: #6ee7a0; }
  .c-amber { color: #f7c75e; }
  .c-pink { color: #f68cc0; }
  .c-blue { color: #6cb6ff; }
  .c-lime { color: #b6e36b; }
  .c-orange { color: #ff9f5a; }
</style>
