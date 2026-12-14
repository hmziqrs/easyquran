<script lang="ts">
  import ChevronDownIcon from "@lucide/svelte/icons/chevron-down";

  import { Icon } from "#lib/components/icon/index.js";
  import {
    Tooltip,
    TooltipContent,
    TooltipProvider,
    TooltipTrigger,
  } from "#lib/components/ui/tooltip/index.js";
  import { getReaderUiCopy } from "#lib/i18n/reader-copy.js";
  import type { UiLocale } from "#lib/i18n/locales.js";
  import { cn } from "#lib/utils.js";

  let {
    locale,
    flowing,
    translationName,
    onArabic,
    onTranslation,
    onOpen,
    class: className,
  }: {
    locale?: UiLocale;
    flowing: "arabic" | "translation";
    translationName: string | null;
    onArabic: () => void;
    onTranslation: () => void;
    onOpen: () => void;
    class?: string;
  } = $props();

  const copy = $derived(getReaderUiCopy(locale));

  const pill =
    "flex h-full cursor-pointer touch-manipulation items-center justify-center gap-2 rounded-control-inner px-3 text-xs font-medium text-foreground-secondary transition-colors hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring aria-pressed:bg-brand/10 aria-pressed:text-brand-ink dark:aria-pressed:bg-brand/20";
</script>

<TooltipProvider delayDuration={400}>
  <div
    class={cn("flex h-9 w-full items-center gap-1 rounded-control border border-border p-1", className)}
    role="group"
    aria-label={copy.shell.readingTranslationPick}
  >
    <button
      type="button"
      aria-pressed={flowing === "arabic"}
      onclick={onArabic}
      class={cn(pill, "flex-none")}
    >
      <Icon name="continuous" size={13} />
      <span>{copy.shell.readingArabic}</span>
    </button>
    <button
      type="button"
      aria-pressed={flowing === "translation"}
      onclick={onTranslation}
      class={cn(pill, "min-w-0 flex-1 sm:flex-none")}
    >
      <span class="truncate sm:max-w-44" dir="auto">
        {flowing === "translation" && translationName
          ? translationName
          : copy.shell.readingTranslation}
      </span>
    </button>
    <Tooltip>
      <TooltipTrigger>
        {#snippet child({ props })}
          <button
            {...props}
            type="button"
            aria-haspopup="dialog"
            aria-label={copy.shell.readingTranslationPick}
            onclick={onOpen}
            class="flex h-full w-8 flex-none cursor-pointer touch-manipulation items-center justify-center rounded-control-inner text-foreground-secondary transition-colors hover:bg-foreground/[0.04] hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
          >
            <ChevronDownIcon class="size-4" aria-hidden="true" />
          </button>
        {/snippet}
      </TooltipTrigger>
      <TooltipContent>{copy.shell.readingTranslationPick}</TooltipContent>
    </Tooltip>
  </div>
</TooltipProvider>
