<script lang="ts">
  import ShaderMaterial from "@hmziqrs/brand-svelte/components/shader-material.svelte";
  import { CAUSTIC } from "#lib/theme/caustic.js";
</script>

<div class="caustic absolute inset-0">
  <img
    src={CAUSTIC.poster}
    alt=""
    aria-hidden="true"
    loading="eager"
    fetchpriority="high"
    decoding="async"
    class="absolute inset-0 size-full object-cover"
  />
  <ShaderMaterial
    recipe={CAUSTIC.recipe}
    poster={CAUSTIC.poster}
    rendering="live"
    animated
    transparent
    loading="lazy"
    class="size-full"
  />
</div>

<style>
  :global(:root[data-mode="dark"]) .caustic :global(:is(img, canvas)) {
    mask-image: linear-gradient(to bottom, black 78%, transparent);
  }

  .caustic :global([data-shader-static]) {
    display: none;
  }

  .caustic :global([data-status="ready"] canvas) {
    animation: surface 1.2s ease-out;
  }

  @keyframes surface {
    from {
      opacity: 0;
    }
  }
</style>
