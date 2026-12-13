<script lang="ts">
  import ChevronDownIcon from "@lucide/svelte/icons/chevron-down";

  import { Icon } from "#lib/components/icon/index.js";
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

  // svelte-ignore state_referenced_locally
  const copy = getReaderUiCopy(locale);

  const pill =
    "flex h-8 min-w-0 flex-1 items-center justify-center gap-2 rounded-button px-3 text-xs font-medium transition-colors text-foreground-secondary hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring aria-pressed:bg-foreground aria-pressed:text-background aria-pressed:hover:text-background sm:flex-none";
</script>

<div
  class={cn("flex w-full items-center gap-1 rounded-control border border-border p-1", className)}
  role="group"
  aria-label={copy.shell.readingTranslationPick}
>
  <button type="button" aria-pressed={flowing === "arabic"} onclick={onArabic} class={pill}>
    <Icon name="continuous" size={13} />
    <span>{copy.shell.readingArabic}</span>
  </button>
  <button
    type="button"
    aria-pressed={flowing === "translation"}
    onclick={onTranslation}
    class={pill}
  >
    <span class="max-w-[11rem] truncate" dir="auto">
      {flowing === "translation" && translationName ? translationName : copy.shell.readingTranslation}
    </span>
  </button>
  <button
    type="button"
    aria-haspopup="dialog"
    aria-label={copy.shell.readingTranslationPick}
    title={copy.shell.readingTranslationPick}
    onclick={onOpen}
    class="flex h-8 w-8 flex-none items-center justify-center rounded-button text-foreground-secondary transition-colors hover:bg-surface-hover hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
  >
    <ChevronDownIcon class="size-4" />
  </button>
</div>
