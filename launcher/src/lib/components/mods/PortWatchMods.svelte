<script lang="ts">
  import { ExternalLink, Heart, Star, Check } from "@lucide/svelte";
  import type { Snippet } from "svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { ago, dateOf } from "$lib/services/format";
  import { imageKey } from "$lib/stores/images.svelte";
  import type { PwMod, PwMods } from "$lib/types";
  import Cover from "$lib/components/ui/Cover.svelte";
  import Badge from "$lib/components/ui/Badge.svelte";
  import Button from "$lib/components/ui/Button.svelte";

  interface Props {
    /** Bumped by the page's refresh button. */
    force?: number;
    /** The launcher's install controls for a mod it can install (its catalog id). */
    controls: Snippet<[string]>;
  }
  let { force = 0, controls }: Props = $props();

  let data = $state<PwMods | null>(null);
  let cat = $state("all");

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
      .slice()
      .sort((a, b) => Number(!!b.catalog) - Number(!!a.catalog) || b.likes - a.likes || b.stars - a.stars),
  );

  /** PortWatch's build keys for the builds installed here (LarpCity is "cnf" there). */
  const mine = $derived(
    new Set(app.installs.flatMap((i) => [i.id.toLowerCase(), i.name.toLowerCase(), ...(i.id === "larpcity" || i.repo.toLowerCase() === "larpcity/larp" ? ["cnf", "larpcity"] : [])])),
  );
  const isMine = (w: PwMod["works"][number]) => mine.has(w.build.toLowerCase()) || mine.has(w.name.toLowerCase());
</script>

<section>
  <div class="mb-3 flex flex-wrap items-end gap-3">
    <div class="flex-1">
      <h2 class="font-display text-lg font-semibold">PortWatch's mods</h2>
      <p class="mt-0.5 text-xs text-muted">
        What players list and like on portwatch-vi.xyz, with the builds they say each one works on. Flagged and archived projects are left out.
        {#if data}Updated {ago(data.age)}.{/if}
      </p>
    </div>
    <div class="flex flex-wrap gap-1">
      {#each cats as c (c)}
        <button
          type="button"
          onclick={() => (cat = c)}
          class="h-7 rounded-full border px-3 text-xs transition-colors {cat === c ? 'border-accent bg-accent-soft text-fg' : 'border-line text-muted hover:text-fg'}"
        >
          {c === "all" ? "All" : (CATS[c] ?? c)}
        </button>
      {/each}
    </div>
    <Button size="sm" variant="ghost" onclick={() => void app.run(() => api.openUrl("https://portwatch-vi.xyz/mods/"))}>portwatch-vi.xyz/mods<ExternalLink class="size-3" /></Button>
  </div>

  {#if !data}
    <div class="grid grid-cols-3 gap-4">{#each Array(3) as _, i (i)}<div class="h-44 animate-pulse rounded-lg bg-surface"></div>{/each}</div>
  {:else if data.mods.length === 0}
    <p class="panel px-5 py-4 text-muted">{data.error ? `PortWatch did not answer: ${data.error}` : "PortWatch lists no mods right now."}</p>
  {:else}
    <div class="grid grid-cols-[repeat(auto-fill,minmax(340px,1fr))] gap-4">
      {#each shown as m (m.id)}
        <article class="panel flex flex-col gap-2.5 p-4">
          <div class="flex items-start gap-3">
            <Cover name={m.name} art={imageKey(m.repo)} class="size-10 shrink-0 rounded-lg" />
            <div class="min-w-0 flex-1">
              <h3 class="truncate font-display text-[15px] font-semibold">{m.name}</h3>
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
                  class="inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 text-[11px] {isMine(w) ? 'bg-accent-soft text-fg' : 'bg-surface-3 text-muted'}"
                  title="{w.yes} of {w.n} players say it works on {w.name}{isMine(w) ? ' (installed here)' : ''}"
                >
                  {#if w.n && w.yes === w.n}<Check class="size-3 text-ok" />{/if}{w.name} {w.yes}/{w.n}
                </span>
              {/each}
            </div>
          {/if}
          {#if m.catalog}
            {@render controls(m.catalog)}
          {:else}
          <div class="flex items-center gap-2 border-t border-line pt-2.5">
              <span class="flex-1 text-xs text-faint">Install it by its own instructions.</span>
              <Button size="sm" variant="ghost" onclick={() => void app.run(() => api.openUrl(`https://github.com/${m.repo}`))}>Page<ExternalLink class="size-3" /></Button>
              {#if m.release}<Button size="sm" onclick={() => void app.run(() => api.openUrl(`https://github.com/${m.repo}/releases`))}>Releases<ExternalLink class="size-3" /></Button>{/if}
          </div>
          {/if}
        </article>
      {/each}
    </div>
  {/if}
</section>
