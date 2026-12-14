<script lang="ts">
  import { Tag } from "@hmziqrs/brand-svelte";
  import type { TranslationCatalogueEntry } from "#lib/data/quran-types.js";
  import { flagFor, nativeNameFor, translationSourceOf } from "#lib/quran/catalogue.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import { readerHrefFor } from "#lib/i18n/reader.js";
  import type { ReaderUiCopy } from "#lib/i18n/reader-copy.js";
  import { Icon } from "#lib/components/icon/index.js";
  import { Tooltip, TooltipContent, TooltipTrigger } from "#lib/components/ui/tooltip/index.js";
  import { cn } from "#lib/utils.js";
  import {
    PROVENANCE_DOT,
    SOURCE_SHORT,
    formatSize,
    hasAuthorLine,
    rowLabel,
    scriptFontClass,
    type TranslationListKind,
  } from "./translation-modal-helpers";

  let {
    entry,
    withLanguage,
    list,
    picking,
    checked,
    disabled,
    href,
    cached,
    copy,
    offlineLabel,
    downloadedLabel,
    needsInternetLabel,
    sources,
    onPick,
    onToggle,
    onToggleSources,
    onNavigate,
  }: {
    entry: TranslationCatalogueEntry;
    withLanguage: boolean;
    list: TranslationListKind;
    picking: boolean;
    checked: boolean;
    disabled: boolean;
    href: `/${string}` | null;
    cached: boolean;
    copy: ReaderUiCopy;
    offlineLabel: string;
    downloadedLabel: string;
    needsInternetLabel: string;
    sources?: { key: string; count: number; expanded: boolean };
    onPick: (id: string) => void;
    onToggle: (id: string) => void;
    onToggleSources: (key: string) => void;
    onNavigate: () => void;
  } = $props();

  const source = $derived(translationSourceOf(entry.id));
  const native = $derived(nativeNameFor(entry.languageCode));
  const domId = $derived(`tmodal-${list}-${entry.id}`);
  const fontClass = $derived(scriptFontClass(entry.languageCode));

  function rowCoverClass(locked: boolean): string {
    const base = "flex min-h-11 min-w-0 flex-1 touch-manipulation items-center gap-3 px-3 py-2";
    if (locked) return `${base} cursor-not-allowed opacity-50`;
    return `${base} cursor-pointer`;
  }
</script>

<Tooltip>
  <TooltipTrigger tabindex={-1}>
    {#snippet child({ props })}
      {@const { type: _triggerType, ...rowProps } = props}
      <li
        {...rowProps}
        onfocusin={rowProps.onfocus as ((event: FocusEvent) => void) | undefined}
        onfocusout={rowProps.onblur as ((event: FocusEvent) => void) | undefined}
        data-translation-row={entry.id}
        class={cn(
          "group/row flex rounded-control transition-colors",
          list === "variant" && "ms-6",
          checked ? "bg-brand/10 dark:bg-brand/20" : "hover:bg-foreground/[0.04]",
        )}
      >
        {#snippet coverBody()}
          {#if picking}
            <span
              class="flex size-5 flex-none items-center justify-center text-brand-ink"
              aria-hidden="true"
            >
              {#if checked}
                <Icon name="check" size={16} />
              {/if}
            </span>
          {:else}
            <span class="relative flex size-5 flex-none items-center justify-center">
              <input
                id={domId}
                type="checkbox"
                {checked}
                {disabled}
                onchange={() => onToggle(entry.id)}
                aria-label={rowLabel(entry)}
                class="peer size-4 flex-none cursor-pointer touch-manipulation appearance-none rounded border border-border-strong bg-transparent transition-colors checked:border-brand checked:bg-brand focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring disabled:cursor-not-allowed"
              />
              <Icon
                name="check"
                size={12}
                class="pointer-events-none absolute text-primary-foreground opacity-0 peer-checked:opacity-100"
              />
            </span>
          {/if}
          <span class="flex min-w-0 flex-1 flex-col gap-1">
            <span
              class={cn(
                "truncate text-sm font-medium leading-snug",
                checked ? "text-brand-ink" : "text-foreground",
                fontClass,
              )}
            >
              <bdi>{entry.name}</bdi>
            </span>
            <span class="flex min-w-0 items-center gap-2 text-xs leading-tight text-muted-foreground">
              {#if withLanguage}
                <Tag
                  data-row-language
                  class="border border-border bg-transparent text-muted-foreground"
                >
                  <span aria-hidden="true">{flagFor(entry.languageCode).flag}</span>
                  {entry.language}
                </Tag>
              {/if}
              {#if list === "variant"}
                <span data-row-size class="min-w-0 truncate tabular-nums">
                  {formatSize(entry.sizeBytes)}
                </span>
                <span class="flex-none" aria-hidden="true">·</span>
              {:else if hasAuthorLine(entry)}
                <span data-author-line class={cn("min-w-0 truncate", fontClass)}>
                  <bdi>{entry.translator}</bdi>
                </span>
                <span class="flex-none" aria-hidden="true">·</span>
              {/if}
              <span
                data-row-source
                class="flex-none"
                title={copy.translations.sourceLabel(source)}
              >
                {SOURCE_SHORT[source]}
              </span>
            </span>
          </span>
        {/snippet}

        {#if picking}
          <button
            type="button"
            data-row-pick={entry.id}
            aria-pressed={checked}
            onclick={() => onPick(entry.id)}
            class="{rowCoverClass(false)} rounded-control text-start focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
          >
            {@render coverBody()}
          </button>
        {:else}
          <label data-row-target for={domId} class={rowCoverClass(disabled)}>
            {@render coverBody()}
          </label>
        {/if}

        {#if sources}
          <button
            type="button"
            data-sources-toggle={entry.id}
            aria-expanded={sources.expanded}
            onclick={() => onToggleSources(sources.key)}
            class="flex h-11 flex-none cursor-pointer touch-manipulation items-center gap-1 self-stretch rounded-control px-2 text-xs tabular-nums text-muted-foreground transition-colors hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring md:h-auto"
          >
            {copy.translations.results(sources.count)}
            <Icon
              name="arrow-right"
              size={12}
              class={cn(
                "flex-none transition-transform",
                sources.expanded ? "-rotate-90" : "rotate-90",
              )}
            />
          </button>
        {/if}

        {#if href}
          <Tooltip>
            <TooltipTrigger>
              {#snippet child({ props: switchProps })}
                <a
                  {...switchProps}
                  href={publicHref(readerHrefFor(copy.locale, href))}
                  data-switch
                  data-sveltekit-preload-data="hover"
                  onclick={onNavigate}
                  aria-label={`${copy.translations.goTo}: ${rowLabel(entry)}`}
                  class="flex w-11 flex-none cursor-pointer touch-manipulation items-center justify-center self-stretch rounded-control text-muted-foreground transition-[opacity,color] hover:text-foreground focus-visible:opacity-100 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring [@media(hover:hover)]:opacity-0 [@media(hover:hover)]:group-hover/row:opacity-100 [@media(hover:hover)]:group-focus-within/row:opacity-100"
                >
                  <Icon name="arrow-right" size={15} />
                </a>
              {/snippet}
            </TooltipTrigger>
            <TooltipContent>{copy.translations.goTo}</TooltipContent>
          </Tooltip>
        {/if}
      </li>
    {/snippet}
  </TooltipTrigger>
  <TooltipContent
    class="flex w-64 max-w-64 flex-col items-start gap-2 whitespace-normal rounded-control px-3 py-2 text-start leading-snug"
  >
    <span class={cn("text-xs font-medium", fontClass)}><bdi>{entry.name}</bdi></span>
    <span class="inline-flex items-center gap-2 rounded-pill bg-background/15 px-2 py-1 text-xs font-medium">
      <span class={cn("size-2 flex-none rounded-full", PROVENANCE_DOT[source])} aria-hidden="true"></span>
      {copy.translations.sourceLabel(source)}
    </span>
    <dl class="flex w-full flex-col gap-1 text-xs">
      {#if entry.translator !== null}
        <div class="flex w-full gap-2">
          <dt class="w-16 flex-none text-background/60">
            {copy.translations.tooltipTranslator}
          </dt>
          <dd class={cn("min-w-0 flex-1", fontClass)}><bdi>{entry.translator}</bdi></dd>
        </div>
      {/if}
      <div class="flex w-full gap-2">
        <dt class="w-16 flex-none text-background/60">
          {copy.translations.tooltipLanguage}
        </dt>
        <dd class="min-w-0 flex-1">
          <span aria-hidden="true">{flagFor(entry.languageCode).flag}</span>
          {entry.language}
          {#if native !== null}
            (<span dir="auto" class={fontClass}>{native}</span>)
          {/if}
        </dd>
      </div>
      <div class="flex w-full gap-2">
        <dt class="w-16 flex-none text-background/60">
          {offlineLabel}
        </dt>
        <dd class="min-w-0 flex-1">
          {cached ? downloadedLabel : needsInternetLabel}
        </dd>
      </div>
      <div class="flex w-full gap-2">
        <dt class="w-16 flex-none text-background/60">
          {copy.translations.tooltipDirection}
        </dt>
        <dd class="min-w-0 flex-1">{copy.translations.dirLabel(entry.direction)}</dd>
      </div>
    </dl>
  </TooltipContent>
</Tooltip>
