<script lang="ts">
  import { Search, FolderOpen } from "@lucide/svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import type { LogTail } from "$lib/types";
  import Select from "$lib/components/ui/Select.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import Empty from "$lib/components/ui/Empty.svelte";

  let build = $state(app.running ?? app.selected?.id ?? "");
  let tail = $state<LogTail | null>(null);
  let filter = $state("");
  let box = $state<HTMLPreElement | null>(null);

  $effect(() => {
    const id = build;
    if (!id) return;
    const poll = async () => {
      const t = await api.logTail(id).catch(() => null);
      if (t) tail = t;
    };
    void poll();
    const timer = window.setInterval(() => void poll(), app.running === id ? 1500 : 6000);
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

  const tags: Record<string, string> = {
    error: "text-bad",
    fatal: "text-bad",
    panic: "text-bad",
    warn: "text-warn",
    warning: "text-warn",
    nvidia: "text-ok",
    dlss: "text-info",
    fsr: "text-info",
    settings: "text-accent-strong",
    build: "text-warn",
    title: "text-fg",
    bound: "text-muted",
    frame: "text-ok",
    d3d12: "text-info",
    dxgi: "text-info",
  };

  function paint(line: string): { tag: string; rest: string; cls: string } {
    const low = line.toLowerCase();
    const split = line.match(/^(\S+)\s{2,}([\s\S]*)$/);
    const word = (split?.[1] ?? "").toLowerCase();
    const cls = tags[word] ?? (/\b(error|panic|fatal|failed)\b/.test(low) ? "text-bad" : /\bwarn(ing)?\b/.test(low) ? "text-warn" : "text-muted");
    if (split) return { tag: split[1] ?? "", rest: split[2] ?? "", cls };
    return { tag: "", rest: line, cls };
  }
</script>

<div class="page-glow flex h-full flex-col">
  <div class="flex items-end gap-3 px-8 pt-8 pb-4">
    <div class="flex-1">
      <h1 class="font-display text-[28px] leading-tight font-semibold">Console</h1>
      <p class="mt-1 truncate text-muted selectable">{tail?.path || "The newest log of the build."}</p>
    </div>
    {#if app.installs.length}
      <Select class="w-52" label="Build" bind:value={build} options={app.installs.map((i) => ({ value: i.id, label: i.name }))} />
    {/if}
    <label class="flex h-8 w-56 items-center gap-2 rounded-md border border-line bg-surface-2 px-2.5 focus-within:border-accent">
      <Search class="size-3.5 text-faint" />
      <input bind:value={filter} placeholder="Filter lines" class="min-w-0 flex-1 bg-transparent text-[13px] outline-none placeholder:text-faint" />
    </label>
    {#if build}<Button variant="ghost" onclick={() => void app.run(() => api.openBuild(build, "logs"))}><FolderOpen class="size-3.5" />Logs</Button>{/if}
  </div>
  <div class="min-h-0 flex-1 px-8 pb-8">
    {#if !build}
      <Empty title="Nothing to show" body="Install a build and play it; its log shows here." />
    {:else if !tail?.text}
      <Empty title="No log yet" body="This build has not written a log. Play it once." />
    {:else}
      <pre bind:this={box} class="panel h-full overflow-auto p-4 font-mono text-[11.5px] leading-relaxed selectable">{#each lines as line, i (i)}{@const p = paint(line)}{#if p.tag}<span class="font-semibold {p.cls}">{p.tag}</span><span class="text-faint">  </span><span class={p.cls === "text-bad" || p.cls === "text-warn" ? p.cls : "text-muted"}>{p.rest}</span>{:else}<span class={p.cls}>{p.rest}</span>{/if}{"\n"}{/each}</pre>
    {/if}
  </div>
</div>
