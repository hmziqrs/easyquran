<script lang="ts">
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

  /* §38 tab grammar: the active section trigger carries the primary fill +
     --primary-foreground; the hover override keeps the fill from washing out. */
  function navItemClass(isActive: boolean): string {
    const base =
      "flex items-center gap-2.5 whitespace-nowrap rounded-pill border px-3.5 py-1.5 text-caption transition-colors";
    if (isActive) {
      return cn(
        base,
        "border-transparent bg-primary font-medium text-primary-foreground hover:bg-primary hover:text-primary-foreground",
      );
    }
    return cn(base, "border-border-strong bg-surface text-foreground-secondary hover:border-border hover:text-foreground");
  }
</script>

<div class="mx-auto max-w-[1180px] px-6 pt-5 pb-10 sm:px-7 sm:pt-6 sm:pb-12">
  <h1 class="text-[28px] font-medium leading-tight tracking-[-0.02em] text-foreground">{copy.title}</h1>

  <nav aria-label={copy.sectionsLabel} class="mt-5 sm:mt-6">
    <ul class="-mx-1 flex gap-1.5 overflow-x-auto px-1 pb-1">
      {#each sections as section (section.id)}
        <li class="shrink-0">
          <a
            href={"#" + section.id}
            aria-current={section.id === active ? "page" : undefined}
            class={cn(
              navItemClass(section.id === active),
              "focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring",
            )}
            onclick={(event) => {
              event.preventDefault();
              onSelect(section.id);
            }}
          >
            <Icon
              name={section.icon}
              size={15}
              class={cn(
                "shrink-0 transition-colors",
                section.id === active ? "text-primary-foreground" : "text-muted-foreground",
              )}
            />
            {section.label}
          </a>
        </li>
      {/each}
    </ul>
  </nav>

  <div class="mt-5 sm:mt-6" aria-live="polite">
    {#key active}
      <div class="animate-fade-up">
        {@render children()}
      </div>
    {/key}
  </div>
</div>
