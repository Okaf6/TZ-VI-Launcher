<script lang="ts">
  import { app } from "$lib/stores/app.svelte";
  import { images, installArt } from "$lib/stores/images.svelte";

  const art = $derived(app.selected ? installArt(app.selected.id, app.selected.repo) : null);
  const src = $derived(images.get(art));
</script>

<div class="scene-bg" aria-hidden="true">
  {#if src}
    <img src={src} alt="" />
  {/if}
</div>
