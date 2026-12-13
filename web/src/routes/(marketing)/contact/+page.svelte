<script lang="ts">
  import {
    BrandIcon,
    ButtonLink,
    CopyButton,
    IconTile,
    Prose,
    SitePage,
    SocialIcon,
  } from "@hmziqrs/brand-svelte";
  import * as recipes from "@hmziqrs/brand-core/recipes";
  import type { SocialPlatform } from "@hmziqrs/brand-core/social";
  import { siTiktok } from "simple-icons";
  import { page } from "$app/state";
  import { Icon, Seo } from "#lib/components/index.js";
  import { SITE } from "#lib/config/site.js";
  import { resolveContactCopy } from "#lib/i18n/contact-copy.js";
  import { marketingLocaleFromPath } from "#lib/i18n/marketing-copy.js";
  import { cn, externalLinkAttrs } from "#lib/utils.js";

  const locale = $derived(marketingLocaleFromPath(page.url.pathname));
  const copy = $derived(resolveContactCopy(locale));

  const HANDLE = "easyquranfyi";
  const X_URL = `https://x.com/${HANDLE}`;

  interface ChannelCard {
    readonly id: string;
    readonly name: string;
    readonly href: string;
    readonly value: string;
    readonly platform: "x" | "mail";
    readonly external?: boolean;
    readonly copyText?: string;
    readonly primary?: boolean;
  }

  const channels: readonly ChannelCard[] = $derived([
    {
      id: "x",
      name: copy.xTitle,
      href: X_URL,
      value: `@${HANDLE}`,
      platform: "x",
      external: true,
      primary: true,
    },
    {
      id: "email",
      name: copy.emailTitle,
      href: `mailto:${SITE.contactEmail}`,
      value: SITE.contactEmail,
      platform: "mail",
      copyText: SITE.contactEmail,
    },
  ]);

  interface ElsewhereItem {
    readonly label: string;
    readonly href: string;
    readonly platform?: SocialPlatform;
    readonly logo?: { path: string };
  }

  const elsewhere: readonly ElsewhereItem[] = [
    { label: "Instagram", href: `https://instagram.com/${HANDLE}`, platform: "instagram" },
    { label: "X", href: X_URL, platform: "x" },
    { label: "Facebook", href: `https://facebook.com/${HANDLE}`, platform: "facebook" },
    { label: "TikTok", href: `https://tiktok.com/@${HANDLE}`, logo: siTiktok },
    { label: "Threads", href: `https://threads.net/@${HANDLE}`, platform: "threads" },
    { label: "Bluesky", href: "https://bsky.app/profile/easyquran.fyi", platform: "bluesky" },
  ];
</script>

<Seo
  path="/contact"
  schemaSubtype="ContactPage"
  title={copy.seo.title}
  description={copy.seo.description}
  inLanguage={locale}
/>

<SitePage title={copy.heading} class="pt-12 pb-16 md:pt-24">
  <div class={cn("flex flex-col gap-8", recipes.measure)}>
    <Prose size="page">
      <p>{copy.intro}</p>
    </Prose>

    <ul class="grid grid-cols-1 gap-4 sm:grid-cols-2">
      {#each channels as channel (channel.id)}
        <li
          class={cn(
            "group/channel relative isolate flex h-full min-h-[11rem] flex-col gap-2 overflow-hidden rounded-card p-6 sm:min-h-[13.5rem]",
            channel.primary
              ? "band-brand"
              : "ring-1 ring-foreground/10 transition-shadow hover:ring-primary/50 motion-reduce:transition-none",
          )}
        >
          <span class="mb-auto flex items-start justify-between gap-3 pb-6 sm:pb-8">
            <IconTile class="size-11 rounded-control">
              <SocialIcon platform={channel.platform} />
            </IconTile>
            <Icon
              name="arrow-right"
              size={16}
              class={cn(
                "transition-colors rtl:-scale-x-100",
                channel.primary
                  ? "text-foreground"
                  : "text-muted-foreground group-hover/channel:text-foreground",
              )}
            />
          </span>

          <div class="flex items-end justify-between gap-3">
            <div class="flex min-w-0 flex-col gap-2">
              <a
                href={channel.href}
                {...(channel.external ? externalLinkAttrs(channel.href, { me: true }) : {})}
                class={cn(
                  "text-xl font-medium text-foreground no-underline after:absolute after:inset-0 group-hover/channel:underline group-hover/channel:underline-offset-4",
                  recipes.focusRing,
                )}
              >
                {channel.name}
              </a>
              <span
                class={cn(
                  "truncate text-body",
                  channel.primary ? "text-foreground" : "text-muted-foreground",
                )}
              >
                {channel.value}
              </span>
            </div>
            {#if channel.copyText}
              <CopyButton text={channel.copyText} label="Copy" class="relative z-10" />
            {/if}
          </div>
        </li>
      {/each}
    </ul>

    <section aria-labelledby="contact-elsewhere" class="pt-4">
      <h2 id="contact-elsewhere" class={recipes.type.label}>Elsewhere</h2>
      <div class="mt-3 flex flex-wrap gap-2">
        {#each elsewhere as item (item.label)}
          <ButtonLink
            href={item.href}
            variant="outline"
            size="sm"
            target="_blank"
            rel="me noopener noreferrer"
          >
            {#if item.platform}
              <SocialIcon platform={item.platform} />
            {:else if item.logo}
              <BrandIcon icon={item.logo} class="size-4" />
            {/if}
            {item.label}
          </ButtonLink>
        {/each}
      </div>
    </section>
  </div>
</SitePage>
