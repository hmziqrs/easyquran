<script lang="ts">
  import { cn } from "#lib/utils.js";
  import { scriptFontClass, type LanguageGroup } from "./translation-modal-helpers";

  let {
    languages,
    activeCode,
    paneVisible,
    languagesInUse,
    priorityCodes,
    label,
    onSelect,
    onKeySelect,
  }: {
    languages: readonly LanguageGroup[];
    activeCode: string | undefined;
    paneVisible: boolean;
    languagesInUse: ReadonlySet<string>;
    priorityCodes: readonly string[];
    label: string;
    onSelect: (code: string) => void;
    onKeySelect: (code: string) => void;
  } = $props();

  function isSuggested(group: LanguageGroup | undefined): boolean {
    return group !== undefined && priorityCodes.includes(group.code);
  }

  function onRailKeydown(event: KeyboardEvent, index: number): void {
    let next: number;
    if (event.key === "ArrowDown") next = (index + 1) % languages.length;
    else if (event.key === "ArrowUp") next = (index - 1 + languages.length) % languages.length;
    else return;
    event.preventDefault();
    const group = languages[next];
    if (group === undefined) return;
    onKeySelect(group.code);
    document
      .querySelector<HTMLElement>(`[data-language-option="${CSS.escape(group.language)}"]`)
      ?.focus();
  }
</script>

<nav
  data-language-rail
  aria-label={label}
  class={cn(
    "row-start-2 min-h-0 flex-col gap-1 overflow-y-auto overscroll-contain border-border p-2 md:col-start-1 md:flex md:border-e",
    paneVisible ? "hidden" : "flex",
  )}
>
  {#each languages as group, i (group.code)}
    {@const active = group.code === activeCode}
    {#if i > 0 && isSuggested(languages[i - 1]) && !isSuggested(group)}
      <div data-rail-divider class="mx-2 my-2 h-px flex-none bg-border" aria-hidden="true"></div>
    {/if}
    <button
      data-language-option={group.language}
      type="button"
      tabindex={active ? 0 : -1}
      aria-current={active ? "true" : undefined}
      onclick={() => onSelect(group.code)}
      onkeydown={(event) => onRailKeydown(event, i)}
      class={cn(
        "flex h-11 flex-none cursor-pointer touch-manipulation items-center gap-2 rounded-control px-3 text-start transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring md:h-9",
        active
          ? "bg-brand/10 text-brand-ink dark:bg-brand/20"
          : "text-foreground-secondary hover:bg-foreground/[0.04] hover:text-foreground",
      )}
    >
      <span class="flex-none text-base leading-none" aria-hidden="true">{group.flag}</span>
      <span class="flex min-w-0 flex-1 items-baseline gap-2">
        <span data-language-name class={cn("flex-none text-sm", active ? "font-medium" : "font-normal")}>
          {group.language}
        </span>
        {#if group.autonym !== null}
          <bdi
            data-language-autonym
            dir="auto"
            class={cn(
              "min-w-0 truncate text-xs",
              active ? "text-brand-ink/80" : "text-muted-foreground",
              scriptFontClass(group.code),
            )}
          >
            {group.autonym}
          </bdi>
        {/if}
      </span>
      {#if languagesInUse.has(group.code)}
        <span
          data-language-in-use
          class="size-2 flex-none rounded-full bg-brand"
          aria-hidden="true"
        ></span>
      {/if}
      <span
        class={cn(
          "flex-none text-xs tabular-nums",
          active ? "text-brand-ink/80" : "text-muted-foreground",
        )}
      >
        {group.entries.length}
      </span>
    </button>
  {/each}
</nav>
