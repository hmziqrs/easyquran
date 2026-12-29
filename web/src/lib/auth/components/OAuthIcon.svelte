<script lang="ts">
  import { siDiscord, siGithub, type BrandIconGlyph } from "@hmziqrs/brand-core/brand-icons";
  import type { OAuthProvider } from "#lib/auth/oauth-flow.svelte.js";

  type Props = {
    provider: OAuthProvider;
    size?: number;
    class?: string;
  };

  const siGoogle: BrandIconGlyph = {
    path: "M12.48 10.92v3.28h7.84c-.24 1.84-.853 3.187-1.787 4.133-1.147 1.147-2.933 2.4-6.053 2.4-4.827 0-8.6-3.893-8.6-8.72s3.773-8.72 8.6-8.72c2.6 0 4.507 1.027 5.907 2.347l2.307-2.307C18.747 1.44 16.133 0 12.48 0 5.867 0 .307 5.387.307 12s5.56 12 12.173 12c3.573 0 6.267-1.173 8.373-3.36 2.16-2.16 2.84-5.213 2.84-7.667 0-.76-.053-1.467-.173-2.053H12.48z",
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
