<script lang="ts" module>
  /** A stable number for a name, so a build keeps its colours everywhere. */
  export function hashOf(s: string): number {
    let h = 2166136261;
    for (let i = 0; i < s.length; i++) {
      h ^= s.charCodeAt(i);
      h = Math.imul(h, 16777619);
    }
    return h >>> 0;
  }
</script>

<script lang="ts">
  import { images } from "$lib/stores/images.svelte";

  interface Props {
    name: string;
    /** Shows the name in large type on the art. */
    title?: boolean;
    /** The PortWatch picture key (see `imageKey`); the generated art shows while it loads or when there is none. */
    art?: string | null;
    class?: string;
    /** Where a square picture's tile sits from the right edge (CSS length), so it can make room for something on the art. */
    tileRight?: string;
    /** Shows a square picture as a tile on the art. Off where the page shows it itself. */
    tile?: boolean;
    /** Told whether the picture is wide (a banner) or square, once it is loaded. */
    onShape?: (wide: boolean) => void;
  }
  let { name, title = false, art = null, class: extra = "", tileRight = "8%", tile = true, onShape }: Props = $props();

  const src = $derived(images.get(art));
  /** Wide art (a banner) fills the right side; a square one (an owner's avatar, a logo) is
   *  shown as a tile, because stretched across a banner it turns into blurry blocks. */
  let wide = $state<boolean | null>(null);
  $effect(() => {
    void src;
    wide = null;
  });
  function measure(e: Event) {
    const img = e.currentTarget as HTMLImageElement;
    wide = img.naturalWidth >= img.naturalHeight * 1.5;
    onShape?.(wide);
  }

  const h = $derived(hashOf(name.toLowerCase()));
  const hue = $derived(h % 360);
  const hue2 = $derived((hue + 35 + ((h >> 9) % 50)) % 360);
  const x1 = $derived(15 + ((h >> 3) % 40));
  const x2 = $derived(55 + ((h >> 13) % 40));
  const angle = $derived((h >> 5) % 180);
  const id = $derived(`c${h.toString(36)}`);
  const initials = $derived(
    name
      .split(/[\s_-]+/)
      .filter(Boolean)
      .slice(0, 2)
      .map((w) => w[0]?.toUpperCase() ?? "")
      .join(""),
  );
</script>

<div class="@container overflow-hidden bg-[#0b0b10] {extra.includes('absolute') ? '' : 'relative'} {extra}" aria-hidden="true">
  <div
    class="absolute inset-0"
    style:background="radial-gradient(120% 90% at {x1}% 10%, hsl({hue} 62% 50% / 0.5), transparent 60%), radial-gradient(90% 80% at {x2}% 100%, hsl({hue2} 65% 42% / 0.45), transparent 65%), linear-gradient({angle}deg, hsl({hue} 40% 12%), hsl({hue2} 45% 8%))"
  ></div>
  <svg class="absolute inset-0 size-full opacity-[0.13] mix-blend-overlay">
    <defs>
      <pattern {id} width="14" height="14" patternUnits="userSpaceOnUse" patternTransform="rotate({angle})">
        <line x1="0" y1="0" x2="0" y2="14" stroke="white" stroke-width="1" />
      </pattern>
    </defs>
    <rect width="100%" height="100%" fill="url(#{id})" />
  </svg>
  {#if src}
    <!-- The PortWatch picture: blurred as the backdrop; sharp, fading in from the right, on wide art. -->
    <!-- Wide art is blurred behind itself. A square logo keeps the painted gradient, or the blur turns the banner into mud. -->
    <img {src} alt="" class="absolute inset-0 size-full scale-150 object-cover blur-3xl saturate-150 transition-opacity duration-500 {title && wide === false ? 'opacity-0' : 'opacity-40'}" />
    {#if title}
      {#if wide !== false}
        <img {src} alt="" onload={measure} class="cover-fade absolute inset-y-0 right-0 h-full w-auto max-w-[75%] object-cover transition-opacity duration-300 {wide ? 'opacity-100' : 'opacity-0'}" />
      {:else if tile}
        <div class="absolute top-1/2 aspect-square h-[52%] max-h-40 -translate-y-1/2 animate-fade-in" style:right={tileRight}>
          <div class="absolute -inset-8 rounded-full opacity-70 blur-2xl" style:background="hsl({hue} 75% 52% / 0.55)"></div>
          <div class="relative size-full overflow-hidden rounded-2xl shadow-[0_22px_50px_-14px_rgb(0_0_0/0.85)] ring-1 ring-white/25">
            <img {src} alt="" class="size-full object-cover" />
            <div class="absolute inset-0 bg-linear-to-tr from-black/20 via-transparent to-white/15"></div>
          </div>
        </div>
      {/if}
    {:else}
      <img {src} alt="" class="absolute inset-0 size-full object-cover" />
    {/if}
  {/if}
  <div class="absolute inset-0 bg-[radial-gradient(transparent_46%,rgba(0,0,0,0.38))]"></div>
  {#if src}
    <!-- no initials over a real picture -->
  {:else if title}
    <span class="absolute right-4 bottom-2 font-display text-[64px] leading-none font-bold tracking-tighter text-white/12 select-none">{initials}</span>
  {:else}
    <span class="absolute inset-0 grid place-items-center font-display text-[40cqmin] font-bold text-white/85">{initials}</span>
  {/if}
</div>
