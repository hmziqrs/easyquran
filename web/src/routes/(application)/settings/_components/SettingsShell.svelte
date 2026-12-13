<script lang="ts">
  import { PageIntro } from "@hmziqrs/brand-svelte";
  import { Container } from "#lib/components/index.js";
  import type { Snippet } from "svelte";
  import { cn } from "#lib/utils.js";
  import { Icon, type IconName } from "#lib/components/icon/index.js";
  import type { SettingsCopy } from "#lib/i18n/settings-copy.js";

  let {
    copy,
    sections,
    active,
    onSelect,
    children,
  }: {
    copy: Pick<SettingsCopy, "title" | "sectionsLabel">;
    sections: { id: string; label: string; icon: IconName }[];
    active: string;
    onSelect: (id: string) => void;
    children: Snippet;
  } = $props();

  function navItemClass(isActive: boolean): string {
    const base =
      "-mb-px flex items-center gap-2 whitespace-nowrap border-b-2 py-3 text-sm font-medium transition-colors";
    if (isActive) {
      return cn(base, "border-primary text-foreground");
    }
    return cn(base, "border-transparent text-muted-foreground hover:text-foreground");
  }
</script>

<Container class="px-4 py-8 sm:px-6 md:py-12 lg:px-8">
  <PageIntro title={copy.title} size="title" />

  <nav
    aria-label={copy.sectionsLabel}
    class="mt-6 border-b border-border"
  >
    <ul class="flex gap-6 overflow-x-auto [scrollbar-width:none] [&::-webkit-scrollbar]:hidden">
      {#each sections as section (section.id)}
        <li class="shrink-0">
          <a
            href={"#" + section.id}
            aria-current={section.id === active ? "page" : undefined}
            class={cn(
              navItemClass(section.id === active),
              "focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-focus-ring",
            )}
            onclick={(event) => {
              event.preventDefault();
              onSelect(section.id);
            }}
          >
            <Icon
              name={section.icon}
              size={16}
              class={cn(
                "shrink-0 transition-colors",
                section.id === active ? "text-brand-ink" : "text-muted-foreground",
              )}
            />
            {section.label}
          </a>
        </li>
      {/each}
    </ul>
  </nav>

  <div class="mt-8" aria-live="polite">
    {#key active}
      <div class="animate-fade-up">
        {@render children()}
      </div>
    {/key}
  </div>
</Container>
