<script lang="ts">
  import { onMount, type Snippet } from "svelte";
  import { Container } from "#lib/components/index.js";
  import { cn } from "#lib/utils.js";
  import { Icon, type IconName } from "#lib/components/icon/index.js";
  import { stickyNav } from "#lib/stores/sticky-nav.svelte.js";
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

  let headerTop = $derived(stickyNav.collapsed ? "0px" : `${stickyNav.height}px`);

  onMount(() => {
    stickyNav.hasSubHeader = true;
    return () => {
      stickyNav.hasSubHeader = false;
    };
  });

  function navItemClass(isActive: boolean): string {
    const base =
      "-mb-px flex flex-none items-center gap-2 border-b-2 py-3 text-body font-medium whitespace-nowrap transition-colors focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-focus-ring";
    if (isActive) {
      return cn(base, "border-primary text-foreground");
    }
    return cn(base, "border-transparent text-muted-foreground hover:text-foreground");
  }
</script>

<div class="h-(--nav-h)">
  <header
    style:top={headerTop}
    style:padding-right="var(--scrollbar-width, 0px)"
    class="fixed inset-x-0 z-50 transition-[top] duration-200 ease-out"
  >
    <div class="mx-auto flex h-14 w-full max-w-[82rem] items-center px-6">
      <h1 class="sr-only">{copy.title}</h1>
      <nav
        aria-label={copy.sectionsLabel}
        class="flex h-14 min-w-0 flex-1 items-stretch overflow-x-auto overflow-y-hidden [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
      >
        <ul class="flex flex-none items-stretch gap-6">
          {#each sections as section (section.id)}
            <li class="flex shrink-0 items-stretch">
              <a
                href={"#" + section.id}
                aria-current={section.id === active ? "page" : undefined}
                class={navItemClass(section.id === active)}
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
    </div>
  </header>
</div>

<Container class="py-8 md:py-12">
  <div aria-live="polite">
    {#key active}
      <div class="animate-fade-up">
        {@render children()}
      </div>
    {/key}
  </div>
</Container>
