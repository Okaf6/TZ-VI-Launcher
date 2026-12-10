<script lang="ts">
  import { ExternalLink, RefreshCw, Hammer, Play } from "@lucide/svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { jobs } from "$lib/stores/jobs.svelte";
  import { portwatch } from "$lib/stores/portwatch.svelte";
  import { system } from "$lib/stores/system.svelte";
  import { blockOf, bestAsset, fpsOf, modeOf, repoHost, repoPage, scoreOf, windowsAsset, FEATURE_NAMES } from "$lib/services/portwatch";
  import { ago, bytes, dateOf, grouped, num, pct } from "$lib/services/format";
  import type { Asset, Entry, GitHubInfo, Release } from "$lib/types";
  import Sheet from "$lib/components/ui/Sheet.svelte";
  import Badge from "$lib/components/ui/Badge.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import Stat from "$lib/components/ui/Stat.svelte";
  import Empty from "$lib/components/ui/Empty.svelte";
  import { imageKey } from "$lib/stores/images.svelte";
  import Cover from "$lib/components/ui/Cover.svelte";
  import JobCard from "./JobCard.svelte";

  interface Props {
    entry: Entry;
    onClose: () => void;
  }
  let { entry, onClose }: Props = $props();

  let open = $state(true);
  let gh = $state<GitHubInfo | null>(null);
  let ghLoading = $state(false);

  const m = $derived(modeOf(entry.pw, portwatch.rt));
  const why = $derived(blockOf(portwatch.data, entry));
  const installed = $derived(app.installFor(entry.key, entry.repo));
  /** The folder it goes in: the existing install's, so an update never makes a second copy. */
  const id = $derived(installed?.id ?? entry.key);
  const busy = $derived(jobs.running(id));
  const data = $derived(gh?.data ?? null);
  /** Every Windows release the forge or GitHub returned, newest first, tests included. */
  const usable = $derived((data?.releases ?? []).filter((r) => r.assets.some(windowsAsset)));
  function isTest(r: Release): boolean {
    if (r.prerelease === true) return true;
    return /\b(test|experimental|pre-release|prerelease)\b|(^|[^a-z])rc([.\d]|$)/i.test(`${r.tag} ${r.name ?? ""}`);
  }
  const stableTag = $derived(usable.find((r) => !isTest(r))?.tag ?? "");
  const features = $derived(Object.entries(entry.pw?.features ?? {}).filter((x): x is [string, number] => typeof x[1] === "number"));
  const vendors = $derived(Object.entries(m?.byVendor ?? {}));
  const host = $derived(repoHost(entry.repo));

  async function loadGitHub(force: boolean) {
    if (!entry.repo || why) return;
    ghLoading = true;
    gh = await app.run(() => api.github(entry.repo ?? "", force));
    ghLoading = false;
  }

  $effect(() => {
    void entry.key;
    gh = null;
    void loadGitHub(false);
    if (!system.tools) void system.load().catch(() => undefined);
  });

  async function install(r: Release, a: Asset) {
    if (!entry.repo) return;
    const ok = await app.run(() =>
      api.installRelease({ id, name: entry.name, repo: entry.repo ?? "", tag: r.tag, asset: a.name, url: a.url, size: a.size, digest: a.digest ?? "" }),
    );
    if (ok !== null) jobs.begin(id, `Downloading ${a.name}`, a.size);
  }

  async function build(branch: string) {
    if (!entry.repo) return;
    const ok = await app.run(() => api.buildSource(id, entry.name, entry.repo ?? "", branch));
    if (ok !== null) jobs.begin(id, "Getting the source");
  }
</script>

<Sheet bind:open title={entry.name} {onClose}>
  {#snippet header()}
    <div class="flex items-center gap-3">
      <Cover name={entry.name} art={imageKey(entry.repo, entry.effort)} class="h-12 w-20 shrink-0 rounded-lg" />
      <div class="min-w-0">
        <h2 class="font-display text-lg leading-tight font-semibold">{entry.name}</h2>
        {#if entry.repo}
          <button type="button" class="flex items-center gap-1 text-xs text-muted hover:text-accent-strong" onclick={() => void app.run(() => api.openUrl(repoPage(entry.repo ?? "")))}>
            {entry.repo}<ExternalLink class="size-3" />
          </button>
        {/if}
      </div>
    </div>
  {/snippet}

  <div class="flex flex-col gap-6">
    <div class="flex flex-wrap gap-1.5">
      {#if why}<Badge tone={why.tone} title={why.title}>{why.label}</Badge>{/if}
      {#if installed}<Badge tone="ok">Installed · {installed.version}{installed.kind === "source" ? " (built here)" : ""}</Badge>{/if}
      {#if installed && app.hasUpdate(installed.id)}<Badge tone="accent">Update: {app.updates[installed.id]?.latest}</Badge>{/if}
      {#if m?.lab?.reached}<Badge>Reaches: {m.lab.reached}</Badge>{/if}
      {#if entry.pw?.rt}<Badge>Ray tracing {entry.pw.rt}</Badge>{/if}
      {#each entry.effort?.gpu ?? [] as g (g)}<Badge>{g}</Badge>{/each}
    </div>

    {#if entry.effort?.summary}
      <p class="max-w-2xl text-muted selectable">{entry.effort.summary}</p>
    {/if}

    <JobCard {id} />

    <section>
      <h3 class="mb-3 eyebrow">Players' numbers · {portwatch.rt === "best" ? "best ray-tracing mode" : `ray tracing ${portwatch.rt}`}</h3>
      {#if !entry.pw}
        <p class="text-muted">Not on PortWatch's list yet, so no player numbers.</p>
      {:else if !m}
        <p class="text-muted">No reports for this ray-tracing mode.</p>
      {:else}
        <div class="grid grid-cols-3 gap-x-6 gap-y-4 panel p-4">
          <Stat value={num(scoreOf(m))} label="Score" />
          <Stat value={num(fpsOf(m))} unit="fps" label={m.fpsRange ? `FPS (${num(m.fpsRange[0])}–${num(m.fpsRange[1])})` : "FPS"} />
          <Stat value={pct(m.worksShare)} label="Works for" />
          <Stat value={num(m.crashesPerHour, 2)} label="Crashes an hour" />
          <Stat value={num(m.gta?.vramGb)} unit="GB" label="Video memory" />
          <Stat value={m.testers !== undefined ? grouped(m.testers) : "—"} label="Testers · {grouped(m.reports ?? 0)} reports" />
        </div>
      {/if}
    </section>

    {#if features.length || vendors.length}
      <section class="grid grid-cols-2 gap-6">
        <div>
          <h3 class="mb-3 eyebrow">Picture</h3>
          <div class="flex flex-col gap-2">
            {#each features as [k, v] (k)}
              <div class="grid grid-cols-[96px_1fr_28px] items-center gap-2.5 text-xs">
                <span class="text-muted">{FEATURE_NAMES[k] ?? k}</span>
                <span class="meter"><span class="absolute inset-y-0 left-0 bg-accent" style:width="{Math.round(v * 100)}%"></span></span>
                <span class="text-right tabular">{Math.round(v * 100)}</span>
              </div>
            {:else}
              <p class="text-muted">No picture reports.</p>
            {/each}
          </div>
        </div>
        <div>
          <h3 class="mb-3 eyebrow">By card</h3>
          <div class="flex flex-col divide-y divide-line">
            {#each vendors as [k, v] (k)}
              <div class="flex items-center justify-between py-1.5 text-xs">
                <span class="text-muted">{k} · {grouped(v.reports)} reports</span>
                <span class="font-medium tabular">{num(v.fps)} fps</span>
              </div>
            {:else}
              <p class="text-muted">No reports by card.</p>
            {/each}
          </div>
        </div>
      </section>
    {/if}

    {#if entry.effort?.highlights?.length || entry.effort?.blockers?.length}
      <section class="flex flex-col gap-1.5 text-[13px]">
        {#each (entry.effort?.highlights ?? []).slice(0, 4) as h (h)}<p class="flex gap-2"><span class="text-ok">+</span>{h}</p>{/each}
        {#each (entry.effort?.blockers ?? []).slice(0, 4) as b (b)}<p class="flex gap-2"><span class="text-bad">−</span>{b}</p>{/each}
      </section>
    {/if}

    <section class="flex flex-col gap-3">
      <div class="flex items-center gap-2">
        <h3 class="flex-1 eyebrow">Get it</h3>
        {#if gh}<span class="text-[11px] text-faint">{host} asked {ago(gh.age)}</span>{/if}
        <Button size="sm" variant="ghost" busy={ghLoading} onclick={() => void loadGitHub(true)} disabled={!!why}><RefreshCw class="size-3.5" />Ask again</Button>
      </div>

      {#if installed}
        <div class="flex items-center gap-3 panel p-3.5">
          <div class="min-w-0 flex-1">
            <p class="font-medium">Installed: {installed.version}</p>
            <p class="truncate text-xs text-muted">{installed.kind === "source" ? `Built here${installed.asset ? ` from ${installed.asset.slice(0, 7)}` : ""}` : installed.asset}</p>
          </div>
          <Button
            variant="primary"
            size="sm"
            onclick={() => {
              app.openBuild(installed.id);
              open = false;
              onClose();
            }}><Play class="size-3.5" />Open in Play</Button
          >
        </div>
      {/if}

      {#if why}
        <Empty title={why.label} body={why.title ?? "The launcher does not offer it."} tone={why.tone === "bad" ? "bad" : "neutral"} />
      {:else if !entry.repo}
        <Empty title="No public source" />
      {:else if ghLoading && !gh}
        <div class="h-24 skeleton rounded-lg"></div>
      {:else if !data}
        <Empty title={`${host} did not answer`} body={gh?.error ?? "Check the connection and ask again."} tone="bad" />
      {:else if data.status === 451}
        <Empty title="Taken down" body={`${host} says this repository was taken down (451, a DMCA notice).`} tone="bad" />
      {:else if data.status !== 200}
        <Empty title="Repository unavailable" body={`${host} answered ${data.status}${data.message ? `: ${data.message}` : ""}. It is gone or private.`} tone="bad" />
      {:else}
        {#if entry.repo?.toLowerCase().startsWith("larpcity/")}
          <p class="text-xs text-muted">Releases come from git.larpcity.xyz. The old GitHub page for this build is not updated.</p>
        {/if}
        {#each usable as r, n (r.tag)}
          {@const best = bestAsset(r.assets, system.vendor)}
          <div class="panel overflow-hidden p-0!">
            <div class="flex items-center gap-2 px-3.5 pt-2.5 pb-1">
              <p class="font-medium">{r.name || r.tag}</p>
              <span class="text-xs text-muted">{r.tag} · {dateOf(r.published)}</span>
              {#if n === 0}<Badge tone="ok">Newest</Badge>{/if}
              {#if isTest(r)}<Badge tone="warn">Pre-release</Badge>{/if}
              {#if r.tag === stableTag && usable[0] && isTest(usable[0])}<Badge tone="ok">Latest stable</Badge>{/if}
              <span class="flex-1"></span>
              {#if r.url}
                <Button size="sm" variant="ghost" onclick={() => void app.run(() => api.openUrl(r.url ?? ""))}>Release page<ExternalLink class="size-3" /></Button>
              {/if}
            </div>
            <div class="flex flex-col">
              {#each r.assets.filter(windowsAsset) as a (a.name)}
                <div class="flex items-center gap-3 px-3.5 py-2">
                  <span class="min-w-0 flex-1 truncate text-[13px]">{a.name}</span>
                  {#if a === best}<Badge tone="ok">Suggested</Badge>{/if}
                  <span class="w-20 text-right text-xs text-muted tabular">{bytes(a.size)}</span>
                  <Button size="sm" variant={a === best ? "primary" : "secondary"} disabled={busy} onclick={() => void install(r, a)}>
                    {installed ? (a.name.toLowerCase().includes("update") ? "Update" : "Install over") : "Install"}
                  </Button>
                </div>
              {/each}
            </div>
          </div>
        {:else}
          <p class="text-muted">{(data.releases ?? []).length ? "Its releases have no Windows files." : "This build has no releases. Build it from its source below."}</p>
        {/each}

        {@const branch = data.repo?.branch ?? "main"}
        {@const tc = system.tools}
        <div class="flex flex-col gap-2 panel p-3.5">
          <div class="flex items-center gap-2">
            <Hammer class="size-4 text-muted" />
            <p class="font-medium">Build from source</p>
            <span class="text-xs text-muted">{branch}{data.repo?.pushed ? ` · last change ${dateOf(data.repo.pushed)}` : ""}</span>
            <span class="flex-1"></span>
            <Button size="sm" disabled={busy || entry.repo?.toLowerCase() === "larpcity/larpcity-neo" || !tc?.cargo || !tc.msvc} onclick={() => void build(branch)}>Build it</Button>
          </div>
          <p class="text-xs text-muted">
            {#if entry.repo?.toLowerCase() === "larpcity/larpcity-neo"}
              The playable build is a release zip. It starts through its own bin\launch.ps1, the same way its series-x.cmd does. Building this source here does not produce that package.
            {:else if !tc}
              Checking for Rust…
            {:else if !tc.cargo}
              Needs Rust from <button type="button" class="text-accent-strong hover:underline" onclick={() => void api.openUrl("https://rustup.rs/")}>rustup.rs</button>, then Visual Studio's C++ build tools.
            {:else if !tc.msvc}
              {tc.version}. Missing the C++ build tools (the linker):
              <button type="button" class="text-accent-strong hover:underline" onclick={() => void api.openUrl("https://visualstudio.microsoft.com/visual-cpp-build-tools/")}>Build Tools for Visual Studio</button>, with "Desktop development with C++".
            {:else}
              Downloads the source of {branch} and runs <code class="font-mono">cargo build --release</code> with {tc.version}. This runs the project's own build code on this PC. The first build takes 5 to 20 minutes.
            {/if}
          </p>
        </div>
        <p class="text-[11px] text-faint">
          {host}: {data.repo?.stars ?? 0} stars{data.repo?.license ? `, ${data.repo.license}` : ""}{data.repo?.archived ? ", archived" : ""}.
        </p>
      {/if}
    </section>
  </div>
</Sheet>
