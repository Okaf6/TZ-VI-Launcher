<script lang="ts">
  import { ExternalLink, RefreshCw, Search, Users, Globe } from "@lucide/svelte";
  import { api, errorText } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { toasts } from "$lib/stores/toast.svelte";
  import { ago } from "$lib/services/format";
  import type { Servers } from "$lib/types";
  import Badge from "$lib/components/ui/Badge.svelte";
  import Button from "$lib/components/ui/Button.svelte";

  let data = $state<Servers | null>(null);
  let loading = $state(false);
  let query = $state("");

  async function load(force = false) {
    loading = true;
    try {
      data = await api.servers(force);
    } catch (e) {
      toasts.show(errorText(e), "bad");
    } finally {
      loading = false;
    }
  }
  $effect(() => {
    void load();
  });

  const players = $derived((data?.servers ?? []).reduce((sum, s) => sum + s.players, 0));
  /** Every word typed must be in the name, the tags or the description. */
  const shown = $derived.by(() => {
    const words = query.toLowerCase().split(/\s+/).filter(Boolean);
    return (data?.servers ?? []).filter((s) => {
      const all = `${s.name} ${s.tags.join(" ")} ${s.about}`.toLowerCase();
      return words.every((w) => all.includes(w));
    });
  });
  const blocked = $derived(!data?.installed ? "AmericasM is not installed" : app.running ? "Close the game first: AmericasM starts it itself" : undefined);
</script>

<div class="page-glow flex h-full flex-col">
  <div class="flex items-end gap-4 px-8 pt-8 pb-5">
    <div class="min-w-0 flex-1">
      <h1 class="page-title flex items-center gap-3"><span class="icon-well"><Globe /></span>Servers</h1>
      <p class="mt-1 max-w-2xl text-muted">
        The public servers of AmericasM, a multiplayer program of its own. Join opens AmericasM on that server.
        {#if data?.servers.length}{data.servers.length} servers, {players} playing. Updated {ago(data.age)}.{/if}
      </p>
    </div>
    <Button variant="ghost" onclick={() => void load(true)} disabled={loading} aria-label="Refresh"><RefreshCw class="size-3.5 {loading ? 'animate-spin' : ''}" /></Button>
  </div>

  <div class="min-h-0 flex-1 overflow-y-auto px-8 pb-8">
    {#if data && !data.installed}
      <section class="panel mb-4 flex flex-wrap items-center gap-3 p-4">
        <div class="min-w-0 flex-1 basis-60">
          <p class="font-medium">AmericasM is not installed</p>
          <p class="mt-1 text-xs text-muted">The launcher does not download it. The button opens its download page in your browser. Refresh this page once it is installed.</p>
        </div>
        <Button variant="primary" onclick={() => void app.run(() => api.openUrl("https://americasm.tech/download"))}><ExternalLink class="size-3.5" />Get AmericasM</Button>
      </section>
    {/if}

    {#if !data}
      <div class="flex flex-col gap-2">{#each Array(5) as _, i (i)}<div class="skeleton h-[74px] rounded-lg"></div>{/each}</div>
    {:else if data.servers.length === 0}
      <p class="panel px-5 py-4 text-muted">{data.error ? `The server list did not load: ${data.error}` : "No public server is online right now."}</p>
    {:else}
      <label class="mb-3 flex h-9 items-center gap-2 rounded-lg border border-line bg-white/4 px-3 focus-within:border-line-strong">
        <Search class="size-4 text-faint" />
        <input bind:value={query} placeholder="Search by name, tag or language" aria-label="Search servers" class="min-w-0 flex-1 bg-transparent text-[13px] outline-none placeholder:text-faint" />
      </label>
      {#if data.error}<p class="mb-3 text-xs text-warn">A newer list did not load ({data.error}). This one is from {ago(data.age)}.</p>{/if}

      <div class="flex flex-col gap-2">
        {#each shown as s (s.id)}
          <article class="panel flex items-center gap-4 px-4 py-3 transition-colors duration-200 hover:border-line-strong">
            <div class="w-12 shrink-0 text-center" title="{s.players} playing{s.max ? `, room for ${s.max}` : ''}">
              <p class="num text-[22px] leading-none {s.players ? 'text-accent-strong' : 'text-faint'}">{s.players}</p>
              <p class="mt-1 text-[11px] text-faint tabular">/ {s.max || "?"}</p>
            </div>
            <div class="min-w-0 flex-1">
              <div class="flex items-center gap-2">
                <p class="truncate text-[14px] font-semibold" title={s.name}>{s.name}</p>
                {#if s.max && s.players >= s.max}<Badge>Full</Badge>{/if}
                {#if s.whitelist}<Badge tone="warn" title="Only players its owner let in can join">Whitelist</Badge>{/if}
              </div>
              {#if s.tags.length}<p class="mt-0.5 truncate text-[12px] text-muted">{s.tags.join(" · ")}</p>{/if}
              {#if s.about}<p class="mt-0.5 line-clamp-2 text-[12px] text-faint [overflow-wrap:anywhere]" title={s.about}>{s.about}</p>{/if}
            </div>
            <span title={blocked}><Button disabled={!!blocked} onclick={() => void app.run(() => api.serverJoin(s.id))}><Users class="size-3.5" />Join</Button></span>
          </article>
        {:else}
          <p class="panel px-5 py-4 text-muted">No server matches that search.</p>
        {/each}
      </div>
      <p class="mt-4 text-xs text-faint">AmericasM starts the game with its own settings: the build, picture settings and saves picked here are not used.</p>
    {/if}
  </div>
</div>
