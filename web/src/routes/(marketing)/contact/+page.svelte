<script lang="ts">
  import { CopyButton, IconTile, SocialIcon } from "@hmziqrs/brand-svelte";
  import * as recipes from "@hmziqrs/brand-core/recipes";
  import { page } from "$app/state";
  import { Icon, Page, PageHeader, Seo } from "#lib/components/index.js";
  import { SITE } from "#lib/config/site.js";
  import { resolveContactCopy } from "#lib/i18n/contact-copy.js";
  import { marketingLocaleFromPath } from "#lib/i18n/marketing-copy.js";
  import { cn, externalLinkAttrs } from "#lib/utils.js";

  let { data } = $props();

  const locale = $derived(marketingLocaleFromPath(page.url.pathname));
  const copy = $derived(resolveContactCopy(locale));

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
      href: data.owner.x,
      value: data.owner.xHandle,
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
    {
      id: "abuse",
      name: copy.abuseTitle,
      href: `mailto:${SITE.abuseEmail}`,
      value: SITE.abuseEmail,
      platform: "mail",
      copyText: SITE.abuseEmail,
    },
  ]);
</script>

<Seo
  path="/contact"
  schemaSubtype="ContactPage"
  title={copy.seo.title}
  description={copy.seo.description}
  inLanguage={locale}
/>

<Page measure="wide">
  <PageHeader title={copy.heading} />

  <div class="flex flex-col gap-8">
    <p class={cn("text-body text-foreground-secondary", recipes.measure)}>{copy.intro}</p>

    <ul class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
      {#each channels as channel (channel.id)}
        <li
          class={cn(
            "group/channel relative isolate flex h-full min-h-[13.5rem] flex-col gap-2 overflow-hidden rounded-card p-6",
            channel.primary
              ? "band-brand"
              : "ring-1 ring-foreground/10 transition-shadow hover:ring-primary/50 motion-reduce:transition-none",
          )}
        >
          <span class="mb-auto flex items-start justify-between gap-3 pb-8">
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
  </div>
</Page>
