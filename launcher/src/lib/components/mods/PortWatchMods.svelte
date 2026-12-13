<script lang="ts">
  import { ExternalLink, Heart, Star, Check, Tag } from "@lucide/svelte";
  import GithubMark from "$lib/components/ui/GithubMark.svelte";
  import type { Snippet } from "svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { portwatch } from "$lib/stores/portwatch.svelte";
  import { ago, dateOf } from "$lib/services/format";
  import { imageKey } from "$lib/stores/images.svelte";
  import type { PwMod, PwMods } from "$lib/types";
  import Cover from "$lib/components/ui/Cover.svelte";
  import Badge from "$lib/components/ui/Badge.svelte";
  import Button from "$lib/components/ui/Button.svelte";

  interface Props {
    /** Bumped by the page's refresh button. */
    force?: number;
    /** Extra lines under a card. The page uses this to say when the mod is already in the selected build. */
    controls?: Snippet<[PwMod]>;
  }
  let { force = 0, controls }: Props = $props();

  let data = $state<PwMods | null>(null);
  let cat = $state("all");
  /** Americas and Las Vegas hide mods players have not confirmed on the build you play. */
  let worksHere = $state(false);

  $effect(() => {
    const f = force > 0;
    void api
      .portwatchMods(f)
      .then((d) => (data = d))
      .catch(() => undefined);
  });

  const CATS: Record<string, string> = { menus: "Menus", hooks: "Hooks", graphics: "Graphics", launchers: "Launchers", multiplayer: "Multiplayer", other: "Other" };
  const cats = $derived(["all", ...new Set((data?.mods ?? []).map((m) => m.category))]);
  const shown = $derived(
    (data?.mods ?? [])
      .filter((m) => cat === "all" || m.category === cat)
      .filter((m) => !worksHere || worksOnInstalled(m))
      .slice()
      .sort((a, b) => Number(!!b.catalog) - Number(!!a.catalog) || b.likes - a.likes || b.stars - a.stars),
  );

  /** The builds installed here, as PortWatch names them: its key for the same repository
   *  (an install's own id can differ), the id and the name. */
  const mine = $derived(
    new Set(app.installs.flatMap((i) => [i.id, i.name, portwatch.forInstall(i.id, i.repo)?.key ?? "", portwatch.forInstall(i.id, i.repo)?.name ?? ""].filter(Boolean).map((s) => s.toLowerCase()))),
  );
  $effect(() => {
    if (!portwatch.data && !portwatch.loading) void portwatch.load();
  });
  const isMine = (w: PwMod["works"][number]) => mine.has(w.build.toLowerCase()) || mine.has(w.name.toLowerCase());
  /** Three or more reports, and at least three in four say it worked, on a build installed here. */
  const worksOnInstalled = (m: PwMod) => m.works.some((w) => isMine(w) && w.n >= 3 && w.yes * 4 >= w.n * 3);
</script>

<section>
  <div class="mb-3 flex flex-wrap items-end gap-3">
    <div class="flex-1">
      <h2 class="section-title">PortWatch's mods</h2>
      <p class="mt-0.5 text-xs text-muted">
        What players list and like on portwatch-vi.xyz, with the builds they say each one works on. Flagged and archived projects are left out.
        {#if data}Updated {ago(data.age)}.{/if}
      </p>
    </div>
    <div class="flex flex-wrap gap-1">
      <button type="button" class="chip press" aria-pressed={worksHere} onclick={() => (worksHere = !worksHere)}>Works here</button>
      {#each cats as c (c)}
        <button
          type="button"
          onclick={() => (cat = c)}
          aria-pressed={cat === c}
          class="chip press"
        >
          {c === "all" ? "All" : (CATS[c] ?? c)}
        </button>
      {/each}
    </div>
    <Button size="sm" variant="ghost" onclick={() => void app.run(() => api.openUrl("https://portwatch-vi.xyz/mods/"))}>portwatch-vi.xyz/mods<ExternalLink class="size-3" /></Button>
  </div>

  {#if !data}
    <div class="grid grid-cols-3 gap-4">{#each Array(3) as _, i (i)}<div class="h-44 skeleton rounded-lg"></div>{/each}</div>
  {:else if data.mods.length === 0}
    <p class="panel px-5 py-4 text-muted">{data.error ? `PortWatch did not answer: ${data.error}` : "PortWatch lists no mods right now."}</p>
  {:else if shown.length === 0}
    <p class="panel px-5 py-4 text-muted">{worksHere ? "No mod on the list has three reports, three in four positive, for a build installed here." : "Nothing in this category."}</p>
  {:else}
    <div class="grid grid-cols-[repeat(auto-fill,minmax(340px,1fr))] gap-4">
      {#each shown as m, k (m.id)}
        <article class="group panel rise flex flex-col gap-2.5 p-4 transition-colors duration-200 hover:border-line-strong" style="--i: {k}">
          <div class="flex items-start gap-3">
            <Cover name={m.name} art={imageKey(m.repo)} class="size-11 shrink-0 rounded-lg ring-1 ring-white/10 transition-transform duration-300 group-hover:scale-105" />
            <div class="min-w-0 flex-1">
              <h3 class="truncate font-display text-[18px] leading-tight font-bold tracking-wide uppercase">{m.name}</h3>
              <p class="truncate text-xs text-muted">{m.repo}</p>
            </div>
            <Badge>{CATS[m.category] ?? m.category}</Badge>
          </div>
          <p class="line-clamp-3 flex-1 text-[13px] text-muted" title={m.lead || m.description}>{m.lead || m.description || "No description."}</p>
          <div class="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-faint">
            <span class="flex items-center gap-1" title="Likes on PortWatch"><Heart class="size-3" />{m.likes}</span>
            <span class="flex items-center gap-1" title="GitHub stars"><Star class="size-3" />{m.stars}</span>
            {#if m.release}<span>{m.release}{m.released ? ` · ${dateOf(m.released)}` : ""}</span>{:else}<span>No release yet</span>{/if}
          </div>
          {#if m.works.length}
            <div class="flex flex-wrap gap-1">
              {#each m.works.slice(0, 6) as w (w.build)}
                <span
                  class="inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[11px] {isMine(w) ? 'bg-accent-soft text-fg ring-1 ring-accent/30 ring-inset' : 'bg-white/4 text-muted'}"
                  title="{w.yes} of {w.n} players say it works on {w.name}{isMine(w) ? ' (installed here)' : ''}"
                >
                  {#if w.n && w.yes === w.n}<Check class="size-3 text-ok" />{/if}{w.name} {w.yes}/{w.n}
                </span>
              {/each}
            </div>
          {/if}
          <div class="flex items-center gap-1.5">
            <Button size="sm" variant="ghost" onclick={() => void app.run(() => api.openUrl(`https://github.com/${m.repo}`))}><GithubMark />GitHub</Button>
            {#if m.release}<Button size="sm" variant="ghost" onclick={() => void app.run(() => api.openUrl(`https://github.com/${m.repo}/releases`))}><Tag class="size-3.5" />Releases</Button>{/if}
          </div>
          {#if controls}{@render controls(m)}{/if}
        </article>
      {/each}
    </div>
  {/if}
</section>
