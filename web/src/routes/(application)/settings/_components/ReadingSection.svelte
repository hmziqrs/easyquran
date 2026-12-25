<script lang="ts">
  import Notice from "@hmziqrs/brand-svelte/components/notice.svelte";
  import TabStrip from "@hmziqrs/brand-svelte/components/tab-strip.svelte";
  import SettingRow from "@hmziqrs/brand-svelte/blocks/app/settings/setting-row.svelte";
  import SettingsSection from "@hmziqrs/brand-svelte/blocks/app/settings/settings-section.svelte";
  import { onMount, type Component } from "svelte";

  import {
    TRANSLATION_FAMILIES,
    arabicFontStack,
    enabledArabicFontIds,
    type ArabicFontId,
  } from "#lib/config/reader-fonts.js";
  import { loadArabicFont } from "#lib/fonts/arabic-fonts.js";
  import {
    ARABIC_FONT_MAX,
    ARABIC_FONT_MIN,
    TRANSLATION_FONT_MAX,
    TRANSLATION_FONT_MIN,
  } from "#lib/stores/reader-core.svelte.js";
  import { QuranSourceId, type QuranSourceId as QuranSourceIdValue } from "#lib/data/quran-types.js";
  import { clientQuranEnvironment } from "#lib/quran/client-environment.js";
  import { isScriptEnabled } from "#lib/quran/script-availability.js";
  import { parseTajweedSegments, tajweedRuleColor } from "#lib/quran/view/tajweed.js";
  import { reader } from "#lib/stores/reader.svelte.js";
  import { prefs } from "#lib/stores/prefs.svelte.js";
  import { cn } from "#lib/utils.js";
  import type { SettingsCopy } from "#lib/i18n/settings-copy.js";
  import {
    Tooltip,
    TooltipContent,
    TooltipProvider,
    TooltipTrigger,
  } from "@hmziqrs/brand-svelte/ui/tooltip";
  import SettingSwitch from "./SettingSwitch.svelte";

  let {
    id,
    heading,
    copy,
  }: {
    id: string;
    heading: string;
    copy: SettingsCopy["reading"];
  } = $props();

  interface SpecimenVerse {
    readonly marker: string;
    readonly text: string;
    readonly sample: () => string;
  }

  function specimenVerses(first: string, second: string): readonly SpecimenVerse[] {
    return [
      { marker: "٥", text: first, sample: () => copy.sampleAlt },
      { marker: "٦", text: second, sample: () => copy.sample },
    ];
  }

  const SPECIMEN = {
    [QuranSourceId.AnnotatedUthmani]: specimenVerses(
      "فَإِنَّ مَعَ ٱلْعُسْرِ يُسْرًا",
      "إِنَّ مَعَ ٱلْعُسْرِ يُسْرًۭا",
    ),
    [QuranSourceId.TanzilUthmani]: specimenVerses(
      "فَإِنَّ مَعَ ٱلْعُسْرِ يُسْرًا",
      "إِنَّ مَعَ ٱلْعُسْرِ يُسْرًا",
    ),
    [QuranSourceId.TanzilSimpleClean]: specimenVerses("فإن مع العسر يسرا", "إن مع العسر يسرا"),
    [QuranSourceId.Indopak]: specimenVerses(
      "فَاِنَّ مَعَ الۡعُسۡرِ يُسۡرًا ۙ",
      "اِنَّ مَعَ الۡعُسۡرِ يُسۡرًا ؕ",
    ),
    [QuranSourceId.Tajweed]: specimenVerses(
      "فَإِ[g[نّ]َ مَعَ [h:14550[ٱ]لْعُسْرِ يُسْرًا",
      "إِ[g[نّ]َ مَعَ [h:14550[ٱ]لْعُسْرِ يُسْرًا",
    ),
  } satisfies Record<QuranSourceIdValue, readonly SpecimenVerse[]>;

  const specimen = $derived(SPECIMEN[reader.arabicScript]);
  const specimenIsTajweed = $derived(reader.arabicScript === QuranSourceId.Tajweed);
  const specimenIsIndopak = $derived(reader.arabicScript === QuranSourceId.Indopak);

  let WordByWord = $state<Component | null>(null);

  onMount(() => {
    if (__WORD_MEANINGS__) {
      void import("./WordByWordSetting.svelte").then((module) => {
        WordByWord = module.default;
      });
    }
    for (const fontId of enabledArabicFontIds(clientQuranEnvironment())) {
      void loadArabicFont(fontId);
    }
  });

  const environment = clientQuranEnvironment();
  const arabicFonts = enabledArabicFontIds(environment);

  const SCRIPTS: readonly QuranSourceIdValue[] = [
    QuranSourceId.AnnotatedUthmani,
    QuranSourceId.TanzilUthmani,
    QuranSourceId.TanzilSimpleClean,
    QuranSourceId.Indopak,
    QuranSourceId.Tajweed,
  ];

  const hasDisabledScripts = SCRIPTS.some((script) => !isScriptEnabled(script, environment));

  const choiceBase =
    "rounded-control border px-3 py-2 text-start text-sm font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring";
  const choiceActive = "border-primary bg-primary/10 text-brand-ink dark:bg-primary/20";
  const choiceIdle = "border-border bg-transparent text-muted-foreground hover:border-border-strong hover:text-foreground";
  const choiceDisabled = "cursor-not-allowed opacity-40";

  function choiceClass(active: boolean, enabled = true): string {
    if (!enabled) return cn(choiceBase, choiceIdle, choiceDisabled);
    return cn(choiceBase, active ? choiceActive : choiceIdle);
  }

  function scriptLabel(script: QuranSourceIdValue): string {
    if (script === QuranSourceId.AnnotatedUthmani) return copy.scriptNames.annotatedUthmani;
    if (script === QuranSourceId.TanzilSimpleClean) return copy.scriptNames.simpleClean;
    if (script === QuranSourceId.Indopak) return copy.scriptNames.indopak;
    if (script === QuranSourceId.Tajweed) return copy.scriptNames.tajweed;
    return copy.scriptNames.uthmani;
  }

  function fontLabel(fontId: ArabicFontId): string {
    if (fontId === "amiri") return copy.fontNames.amiri;
    if (fontId === "scheherazade-new") return copy.fontNames.scheherazade;
    if (fontId === "kfgqpc-hafs") return copy.fontNames.hafs;
    if (fontId === "kfgqpc-taha-v1") return copy.fontNames.tahaV1;
    if (fontId === "kfgqpc-taha-v1-bold") return copy.fontNames.tahaV1Bold;
    if (fontId === "digitalkhatt-indopak") return copy.fontNames.digitalkhattIndopak;
    return copy.fontNames.notoNaskh;
  }

  const modeOptions = $derived([
    { value: "verse", label: copy.modeNames.verse },
    { value: "reading", label: copy.modeNames.reading },
  ]);

  function onModeChange(value: string): void {
    if (value === "verse" || value === "reading") {
      reader.setMode(value);
    }
  }

  function chooseScript(script: QuranSourceIdValue): void {
    if (!isScriptEnabled(script, environment)) return;
    reader.setArabicScript(script);
  }

  function chooseArabicFont(fontId: ArabicFontId): void {
    reader.setArabicFont(fontId);
    void loadArabicFont(fontId);
  }

  const familyOptions = $derived(
    TRANSLATION_FAMILIES.map((family) => ({
      value: family.id,
      label: family.id === "sans" ? copy.fontFamilies.sans : copy.fontFamilies.serif,
    })),
  );

  function onFamilyChange(value: string): void {
    if (value === "sans" || value === "serif") {
      reader.setTranslationFamily(value);
    }
  }

  const stepperButton =
    "flex h-full w-8 items-center justify-center rounded-control-inner text-sm font-medium text-muted-foreground transition-colors hover:bg-primary/10 hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring disabled:pointer-events-none disabled:opacity-40";

  function toggleInstantResume(): void {
    prefs.setInstantResume(!prefs.instantResume);
  }
</script>

<div {id} tabindex="-1" class="flex scroll-mt-24 flex-col gap-12 outline-none">
  <SettingsSection title={copy.preview}>
    <div class="p-6" aria-label={copy.preview}>
      {#if reader.mode === "verse"}
        <div class="grid gap-6">
          {#each specimen as verse (verse.marker)}
            <div>
              <p class={["spec-arabic", specimenIsIndopak && "indopak-spec"]} dir="rtl" lang="ar"
                >{#if specimenIsTajweed}{#each parseTajweedSegments(verse.text) as segment}{#if segment.rule}<span
                      class="tajweed-run"
                      style:color={tajweedRuleColor(segment.rule)}>{segment.text}</span
                    >{:else}{segment.text}{/if}{/each}{:else}{verse.text}{/if}<span
                  class="ayah-marker">{verse.marker}</span></p
              >
              <p class="spec-translation" dir="auto">{verse.sample()}</p>
            </div>
          {/each}
        </div>
      {:else}
        <p class={["spec-flow", specimenIsIndopak && "indopak-spec"]} dir="rtl" lang="ar">
          {#each specimen as verse (verse.marker)}{#if specimenIsTajweed}{#each parseTajweedSegments(
              verse.text,
            ) as segment}{#if segment.rule}<span
                class="tajweed-run"
                style:color={tajweedRuleColor(segment.rule)}>{segment.text}</span
              >{:else}{segment.text}{/if}{/each}{:else}{verse.text}{/if}<span class="ayah-marker"
              >{verse.marker}</span
            >{" "}
          {/each}
        </p>
      {/if}
    </div>
  </SettingsSection>

  <SettingsSection title={heading} description={copy.intro}>
    <SettingRow label={copy.mode} orientation="horizontal">
      <TabStrip
        variant="segmented"
        driver="pressed"
        label={copy.mode}
        items={modeOptions}
        value={reader.mode}
        onValueChange={onModeChange}
      />
    </SettingRow>

    <SettingRow label={copy.arabicScript} orientation="vertical">
      <div class="flex flex-wrap gap-2 pt-1" role="group" aria-label={copy.arabicScript}>
        {#each SCRIPTS as script (script)}
          {const scriptEnabled = $derived(isScriptEnabled(script, environment))}
          <button
            type="button"
            class={choiceClass(reader.arabicScript === script, scriptEnabled)}
            aria-pressed={reader.arabicScript === script}
            disabled={!scriptEnabled}
            onclick={() => chooseScript(script)}
          >
            {scriptLabel(script)}
          </button>
        {/each}
      </div>
      {#if hasDisabledScripts}
        <Notice tone="info" title={copy.scriptDisabledNote} class="mt-3" />
      {/if}
    </SettingRow>

    <SettingRow label={copy.arabicFont} orientation="vertical">
      <div class="grid grid-cols-1 gap-2 pt-1 sm:grid-cols-2" role="group" aria-label={copy.arabicFont}>
        {#each arabicFonts as fontId (fontId)}
          <button
            type="button"
            class={choiceClass(reader.arabicFont === fontId)}
            aria-pressed={reader.arabicFont === fontId}
            style:font-family={arabicFontStack(fontId)}
            onclick={() => chooseArabicFont(fontId)}
          >
            {fontLabel(fontId)}
          </button>
        {/each}
      </div>
    </SettingRow>

    <SettingRow label={copy.arabicSize} orientation="horizontal">
      <TooltipProvider delayDuration={300}>
        <div
          class="inline-flex h-9 items-center gap-1 rounded-control border border-border p-1"
          role="group"
          aria-label={copy.arabicSize}
        >
          <Tooltip>
            <TooltipTrigger>
              {#snippet child({ props })}
                <button
                  {...props}
                  type="button"
                  class={stepperButton}
                  aria-label="{copy.arabicSize} −"
                  disabled={reader.arabicSizePx === `${ARABIC_FONT_MIN}px`}
                  onclick={() => reader.smaller()}
                >
                  −
                </button>
              {/snippet}
            </TooltipTrigger>
            <TooltipContent>{copy.arabicSize} −</TooltipContent>
          </Tooltip>
          <span
            class="min-w-12 text-center text-sm tabular-nums text-foreground"
            aria-live="polite"
          >
            {reader.arabicSizePx}
          </span>
          <Tooltip>
            <TooltipTrigger>
              {#snippet child({ props })}
                <button
                  {...props}
                  type="button"
                  class={stepperButton}
                  aria-label="{copy.arabicSize} +"
                  disabled={reader.arabicSizePx === `${ARABIC_FONT_MAX}px`}
                  onclick={() => reader.bigger()}
                >
                  +
                </button>
              {/snippet}
            </TooltipTrigger>
            <TooltipContent>{copy.arabicSize} +</TooltipContent>
          </Tooltip>
        </div>
      </TooltipProvider>
    </SettingRow>

    <SettingRow label={copy.translationFont} orientation="horizontal">
      <TabStrip
        variant="segmented"
        driver="pressed"
        label={copy.translationFont}
        items={familyOptions}
        value={reader.translationFamily}
        onValueChange={onFamilyChange}
      />
    </SettingRow>

    <SettingRow label={copy.translationSize} orientation="horizontal">
      <TooltipProvider delayDuration={300}>
        <div
          class="inline-flex h-9 items-center gap-1 rounded-control border border-border p-1"
          role="group"
          aria-label={copy.translationSize}
        >
          <Tooltip>
            <TooltipTrigger>
              {#snippet child({ props })}
                <button
                  {...props}
                  type="button"
                  class={stepperButton}
                  aria-label="{copy.translationSize} −"
                  disabled={reader.translationSizePx === `${TRANSLATION_FONT_MIN}px`}
                  onclick={() => reader.shrinkTranslation()}
                >
                  −
                </button>
              {/snippet}
            </TooltipTrigger>
            <TooltipContent>{copy.translationSize} −</TooltipContent>
          </Tooltip>
          <span
            class="min-w-12 text-center text-sm tabular-nums text-foreground"
            aria-live="polite"
          >
            {reader.translationSizePx}
          </span>
          <Tooltip>
            <TooltipTrigger>
              {#snippet child({ props })}
                <button
                  {...props}
                  type="button"
                  class={stepperButton}
                  aria-label="{copy.translationSize} +"
                  disabled={reader.translationSizePx === `${TRANSLATION_FONT_MAX}px`}
                  onclick={() => reader.growTranslation()}
                >
                  +
                </button>
              {/snippet}
            </TooltipTrigger>
            <TooltipContent>{copy.translationSize} +</TooltipContent>
          </Tooltip>
        </div>
      </TooltipProvider>
    </SettingRow>

    {#if WordByWord}
      <WordByWord />
    {/if}

    <SettingRow
      label={copy.resume}
      description={copy.resumeNote}
      for="reading-instant-resume"
      orientation="horizontal"
    >
      <SettingSwitch
        id="reading-instant-resume"
        checked={prefs.instantResume}
        onToggle={toggleInstantResume}
      />
    </SettingRow>
  </SettingsSection>
</div>

<style>
  .spec-arabic {
    font-family: var(--reader-arabic-family, var(--font-arabic));
    font-size: var(--reader-arabic-size, 33px);
    line-height: 2.15;
    margin: 0;
    text-align: right;
  }

  .spec-translation {
    font-family: var(--reader-translation-family, var(--font-sans));
    font-size: var(--reader-translation-size, 17px);
    line-height: 1.85;
    margin: 0.5rem 0 0;
    color: var(--fg-2);
  }

  .spec-flow {
    font-family: var(--reader-arabic-family, var(--font-arabic));
    font-size: var(--reader-arabic-size, 33px);
    line-height: 2.35;
    margin: 0;
    text-align: justify;
    text-align-last: center;
    word-spacing: 0.14em;
  }

  /* why: specimen renders IndoPak text locally without mounting the reader component tree. */
  @font-face {
    font-family: "IndoPak Reader Compat";
    src:
      url("/fonts/indopak-reader-compat-v4.woff2") format("woff2"),
      url("/fonts/indopak-reader-compat-v4.ttf") format("truetype");
    font-display: swap;
  }

  .indopak-spec {
    font-family: "IndoPak Reader Compat", var(--reader-arabic-family, var(--font-arabic));
  }

  .tajweed-run {
    text-decoration: none;
  }
</style>
