<script lang="ts">
  import { siDiscord, siGithub, type BrandIconGlyph } from "@hmziqrs/brand-core/brand-icons";
  import { siGoogle } from "simple-icons";
  import type { OAuthProvider } from "#lib/auth/oauth-flow.svelte.js";

  type Props = {
    provider: OAuthProvider;
    size?: number;
    class?: string;
  };

  let { provider, size = 16, class: className }: Props = $props();

  const ICONS = {
    google: siGoogle,
    github: siGithub,
    discord: siDiscord,
  } satisfies Record<OAuthProvider, BrandIconGlyph>;

  let icon = $derived(ICONS[provider]);
</script>

<svg
  role="img"
  viewBox="0 0 24 24"
  width={size}
  height={size}
  class={className}
  aria-hidden="true"
  focusable="false"
>
  <path d={icon.path} fill="currentColor" />
</svg>
