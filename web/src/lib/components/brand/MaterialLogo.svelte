<script lang="ts">
  import type { Snippet } from "svelte";

  let { name, children }: { name: string; children: Snippet } = $props();
</script>

<div class="material-logo contents" style:--material-logo-name={`"${name}"`}>
  {@render children()}
</div>

<style>
  .material-logo :global(a:any-link > [data-slot="wordmark"]) {
    --material-bleed: -0.24em;
    --material-image: url("../../assets/caustic/logo-deep.webp");
    position: relative;
    color: inherit;
    background: none;
    transition: color 200ms ease-out;
  }

  .material-logo :global(a:any-link > [data-slot="wordmark"][data-glint]) {
    --material-bleed: 0em;
    color: inherit;
    background: none;
    transition: color 200ms ease-out;
  }

  .material-logo :global([data-slot="wordmark"] > [data-part="sparks"]) {
    display: none;
  }

  .material-logo :global(a:any-link > [data-slot="wordmark"]::before) {
    content: var(--material-logo-name);
    position: absolute;
    inset-block: var(--material-bleed);
    left: 0;
    padding-block: 0.24em;
    color: transparent;
    background-color: color-mix(in oklab, var(--primary) 60%, var(--foreground));
    background-image: none;
    background-size: 170% auto;
    background-position: 30% 45%;
    background-clip: text;
    opacity: 0;
    pointer-events: none;
    transition:
      opacity 200ms ease-out,
      background-image 0s linear 200ms;
    transition-behavior: allow-discrete;
  }

  :global(:is(.dark, :root[data-mode="dark"])) .material-logo :global(a:any-link > [data-slot="wordmark"]) {
    --material-image: url("../../assets/caustic/logo-lit.webp");
  }

  .material-logo :global(a:any-link:focus-visible > [data-slot="wordmark"]) {
    color: transparent;
  }

  .material-logo :global(a:any-link:focus-visible > [data-slot="wordmark"]::before) {
    background-image: var(--material-image);
    opacity: 1;
    transition: opacity 200ms ease-out;
  }

  @media (hover: hover) {
    .material-logo :global(a:any-link:hover > [data-slot="wordmark"]) {
      color: transparent;
    }

    .material-logo :global(a:any-link:hover > [data-slot="wordmark"]::before) {
      background-image: var(--material-image);
      opacity: 1;
      transition: opacity 200ms ease-out;
    }
  }

  @media (prefers-reduced-motion: no-preference) {
    .material-logo :global(a:any-link:focus-visible > [data-slot="wordmark"]::before) {
      animation: material-drift 7s ease-in-out infinite alternate;
    }
  }

  @media (hover: hover) and (prefers-reduced-motion: no-preference) {
    .material-logo :global(a:any-link:hover > [data-slot="wordmark"]::before) {
      animation: material-drift 7s ease-in-out infinite alternate;
    }
  }

  @keyframes material-drift {
    to {
      background-position: 75% 55%;
    }
  }
</style>
