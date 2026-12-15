<script lang="ts">
  import { Search, RefreshCw, LayoutList, FolderInput } from "@lucide/svelte";
  import { app } from "$lib/stores/app.svelte";
  import { jobs } from "$lib/stores/jobs.svelte";
  import { portwatch } from "$lib/stores/portwatch.svelte";
  import { blockOf, fpsOf, modeOf, onTheRace, reported, RT_OPTIONS, scoreOf } from "$lib/services/portwatch";
  import { ago, num, pct } from "$lib/services/format";
  import Segmented from "$lib/components/ui/Segmented.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import Badge from "$lib/components/ui/Badge.svelte";
  import Empty from "$lib/components/ui/Empty.svelte";
  import { imageKey } from "$lib/stores/images.svelte";
  import { system } from "$lib/stores/system.svelte";
  import Cover from "$lib/components/ui/Cover.svelte";
  import BuildSheet from "$lib/components/builds/BuildSheet.svelte";

  let query = $state("");
  let vendor = $state<"" | "nvidia" | "amd">("");
  let os = $state<"" | "windows" | "linux">("");

  const rows = $derived.by(() => {
    const q = query.trim().toLowerCase();
    return portwatch.list.filter((e) => {
      if (!onTheRace(e.pw)) return false;
      if (q && !e.name.toLowerCase().includes(q) && !(e.repo ?? "").toLowerCase().includes(q)) return false;
      const m = modeOf(e.pw, portwatch.rt);
      // A build PortWatch has not scored yet (LarpCity Neo) stays in the list.
      if (vendor && e.pw && !reported(m?.byVendor, vendor)) return false;
      if (os && e.pw && !reported(m?.byOs, os)) return false;
      return true;
    });
  });
  const open = $derived.by(() => {
    if (!app.detail) return null;
    const inst = app.installs.find((x) => x.id === app.detail);
    return portwatch.byKey(app.detail) ?? (inst ? portwatch.forInstall(inst.id, inst.repo) : null) ?? installedEntry(app.detail);
  });

  /** Top Windows builds PortWatch has scored on this PC's card. Americas and Ember do the same on their home page. */
  const forThisPc = $derived.by(() => {
    const v = system.vendor === "nvidia" || system.vendor === "amd" ? system.vendor : "";
    if (!v || query.trim()) return [];
    return portwatch.list
      .filter((e) => {
        if (!onTheRace(e.pw) || blockOf(portwatch.data, e)) return false;
        const m = modeOf(e.pw, "best");
        return reported(m?.byVendor, v) && reported(m?.byOs, "windows");
      })
      .sort((a, b) => (scoreOf(modeOf(b.pw, "best")) ?? 0) - (scoreOf(modeOf(a.pw, "best")) ?? 0))
      .slice(0, 4);
  });

  function pickVendor(value: string) {
    vendor = vendor === value ? "" : value === "amd" ? "amd" : "nvidia";
  }
  function pickOs(value: string) {
    os = os === value ? "" : value === "linux" ? "linux" : "windows";
  }

  function installedEntry(id: string) {
    const i = app.installs.find((x) => x.id === id);
    return i ? { key: i.id, name: i.name, repo: i.repo, pw: null, effort: null } : null;
  }

  $effect(() => {
    if (!portwatch.data && !portwatch.loading) void portwatch.load();
  });
</script>

<div class="page-glow flex h-full flex-col">
  <div class="flex items-end gap-4 px-8 pt-8 pb-5">
    <div class="flex-1">
      <h1 class="page-title flex items-center gap-3"><span class="icon-well"><LayoutList /></span>Builds</h1>
      <p class="mt-1 text-muted">
        PortWatch's ranked builds, or a folder you already have. It does not have to be on the list.
        {#if portwatch.data}<span class="text-faint">Updated {ago(portwatch.data.age)}.</span>{/if}
      </p>
    </div>
    <label class="field w-60">
      <Search class="size-3.5 text-faint" />
      <input bind:value={query} placeholder="Search builds" class="min-w-0 flex-1 bg-transparent text-[13px] outline-none placeholder:text-faint" />
    </label>
    <Button variant="secondary" onclick={() => void app.importFolder()}><FolderInput class="size-3.5" />Add a folder</Button>
    <Button variant="ghost" busy={portwatch.loading} onclick={() => void portwatch.load(true)} aria-label="Refresh"><RefreshCw class="size-3.5" /></Button>
  </div>
  <div class="flex flex-wrap items-center gap-2 px-8 pb-4">
    <Segmented label="Ray tracing" value={portwatch.rt} options={RT_OPTIONS} onChange={(v) => (portwatch.rt = v)} />
    <span class="mx-1 hidden h-5 w-px bg-line sm:block"></span>
    <span class="eyebrow">Runs on</span>
    {#each [{ value: "nvidia", label: "NVIDIA" }, { value: "amd", label: "AMD" }] as item (item.value)}
      <button type="button" class="chip press" aria-pressed={vendor === item.value} onclick={() => pickVendor(item.value)}>{item.label}</button>
    {/each}
    <span class="mx-1 hidden h-5 w-px bg-line sm:block"></span>
    {#each [{ value: "windows", label: "Windows" }, { value: "linux", label: "Linux" }] as item (item.value)}
      <button type="button" class="chip press" aria-pressed={os === item.value} onclick={() => pickOs(item.value)}>{item.label}</button>
    {/each}
  </div>

  <div class="min-h-0 flex-1 overflow-y-auto px-8 pb-8">
    {#if portwatch.error && !portwatch.data?.community}
      <Empty title="PortWatch did not answer" body={portwatch.error} tone="bad">
        <Button onclick={() => void portwatch.load(true)}>Try again</Button>
      </Empty>
    {:else if !portwatch.data && portwatch.loading}
      <div class="flex flex-col gap-1.5">
        {#each Array(8) as _, i (i)}<div class="h-12 skeleton rounded-md"></div>{/each}
      </div>
    {:else}
      {#if forThisPc.length}
        <section class="mb-4" data-jump="for-this-pc">
          <p class="eyebrow mb-2">For this card{system.info?.gpu ? ` · ${system.info.gpu}` : ""}</p>
          <div class="grid grid-cols-2 gap-2 lg:grid-cols-4">
            {#each forThisPc as e (e.key)}
              {@const m = modeOf(e.pw, "best")}
              {@const inst = app.installFor(e.key, e.repo)}
              <button type="button" class="panel press flex items-center gap-3 px-3 py-2.5 text-left" onclick={() => (app.detail = e.key)}>
                <Cover name={e.name} art={imageKey(e.repo, e.effort)} class="size-9 shrink-0 rounded-lg" />
                <span class="min-w-0 flex-1">
                  <span class="block truncate font-medium">{e.name}</span>
                  <span class="block truncate text-[11px] text-faint">{inst ? "Installed" : "Open to install"}</span>
                </span>
                {#if scoreOf(m) != null}<span class="num text-[18px] text-accent-strong">{num(scoreOf(m))}</span>{/if}
              </button>
            {/each}
          </div>
        </section>
      {/if}
      <div class="panel overflow-clip p-0!">
      <table class="w-full border-separate border-spacing-0 text-[13px]">
        <thead class="sticky top-0 z-10 bg-[#16161b] text-left eyebrow shadow-[0_1px_0_var(--border)]">
          <tr>
            <th class="border-b border-line py-2.5 pr-3 pl-4 font-semibold">#</th>
            <th class="border-b border-line py-2.5 pr-3 font-semibold">Build</th>
            <th class="border-b border-line py-2.5 pr-3 text-right font-semibold">Score</th>
            <th class="border-b border-line py-2.5 pr-3 text-right font-semibold">FPS</th>
            <th class="border-b border-line py-2.5 pr-3 text-right font-semibold">Works</th>
            <th class="border-b border-line py-2.5 pr-3 text-right font-semibold">Testers</th>
            <th class="border-b border-line py-2.5 pr-3 font-semibold">State</th>
          </tr>
        </thead>
        <tbody>
          {#each rows as e, n (e.key)}
            {@const m = modeOf(e.pw, portwatch.rt)}
            {@const why = blockOf(portwatch.data, e)}
            {@const inst = app.installFor(e.key, e.repo)}
            <tr class="rise group cursor-pointer {why?.tone === 'bad' ? 'opacity-55' : inst ? 'bg-accent/[0.045]' : ''}" style="--i: {n}" onclick={() => (app.detail = e.key)}>
              <td class="num border-b border-line py-2.5 pr-3 pl-4 text-[18px] transition-colors duration-200 group-hover:bg-white/4 {n === 0 ? 'text-accent-strong' : n < 3 ? 'text-fg' : 'text-faint'}">{n + 1}</td>
              <td class="border-b border-line py-2.5 pr-3 transition-colors duration-200 group-hover:bg-white/4">
                <div class="flex items-center gap-3">
                  <Cover name={e.name} art={imageKey(e.repo, e.effort)} class="size-9 shrink-0 rounded-lg ring-1 ring-white/10 transition-transform duration-300 group-hover:scale-105" />
                  <div class="min-w-0">
                    <p class="truncate font-display text-[17px] leading-tight font-bold tracking-wide uppercase">{e.name}</p>
                    <p class="truncate text-xs text-faint">{e.repo ?? "no public source"}</p>
                  </div>
                </div>
              </td>
              <td class="border-b border-line py-2.5 pr-3 text-right transition-colors duration-200 group-hover:bg-white/4">
                {#if scoreOf(m) !== null}
                  {@const sc = scoreOf(m) ?? 0}
                  <span class="num inline-block min-w-11 rounded px-1.5 py-0.5 text-center text-[16px] {sc >= 75 ? 'bg-ok/12 text-ok' : sc >= 50 ? 'bg-warn/12 text-warn' : 'bg-bad/12 text-bad'}">{num(sc)}</span>
                {:else}<span class="text-faint">—</span>{/if}
              </td>
              <td class="border-b border-line py-2.5 pr-3 transition-colors duration-200 group-hover:bg-white/4">
                <div class="flex items-center justify-end gap-2">
                  {#if fpsOf(m) !== null}<span class="meter w-16"><span class="absolute inset-y-0 left-0 bg-accent" style:width="{Math.min(100, ((fpsOf(m) ?? 0) / 40) * 100)}%"></span></span>{/if}
                  <span class="num w-9 text-right text-[16px]">{num(fpsOf(m))}</span>
                </div>
              </td>
              <td class="border-b border-line py-2.5 pr-3 text-right tabular transition-colors duration-200 group-hover:bg-white/4">{pct(m?.worksShare)}</td>
              <td class="border-b border-line py-2.5 pr-3 text-right text-muted tabular transition-colors duration-200 group-hover:bg-white/4">{m?.testers ?? "—"}</td>
              <td class="border-b border-line py-2.5 pr-3 transition-colors duration-200 group-hover:bg-white/4">
                <div class="flex items-center gap-1.5">
                  {#if jobs.running(e.key)}
                    <Badge tone="accent">Working…</Badge>
                  {:else if inst}
                    <Badge tone="ok">Installed</Badge>
                    {#if app.hasUpdate(inst.id)}<Badge tone="accent">{app.updates[inst.id]?.latest ?? "Update"}</Badge>{/if}
                  {:else if why}
                    <Badge tone={why.tone} title={why.title}>{why.label}</Badge>
                  {/if}
                </div>
              </td>
            </tr>
          {:else}
            <tr><td colspan="7" class="py-10 text-center text-muted">No build matches “{query}”.</td></tr>
          {/each}
        </tbody>
      </table>
      </div>
    {/if}
  </div>
</div>

{#if open}
  {#key open.key}
    <BuildSheet entry={open} onClose={() => (app.detail = null)} />
  {/key}
{/if}
