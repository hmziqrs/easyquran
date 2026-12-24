import type { FooterLinkLabels } from "#lib/i18n/footer-links.js";
import { uiDirection, type UiDirection, type UiLocale } from "#lib/i18n/locales.js";
import {
  footer_about,
  footer_blurb,
  footer_bookmarks,
  footer_built_by,
  footer_changelog,
  footer_company_heading,
  footer_company_label,
  footer_contact,
  footer_dmca,
  footer_faq,
  footer_legal_heading,
  footer_legal_label,
  footer_privacy,
  footer_product_heading,
  footer_product_label,
  footer_project_by,
  footer_read_quran,
  footer_social_x,
  footer_terms,
  footer_whats_inside,
  nav_bookmarks,
  nav_search_page,
  nav_settings,
  skip_to_content,
} from "#lib/i18n/m/chrome.js";
import {
  reader_account,
  reader_appearance,
  reader_arabic,
  reader_arabic_text_size,
  reader_ayah_by_ayah,
  reader_ayahs,
  reader_bookmark,
  reader_bookmark_range,
  reader_bookmark_verse,
  reader_browse,
  reader_browse_ayah,
  reader_browse_juz,
  reader_browse_manzil,
  reader_browse_page,
  reader_browse_ruku,
  reader_browse_sajda,
  reader_browse_surah,
  reader_clear_search,
  reader_close_note_tafsir,
  reader_close_panel,
  reader_continue_reading,
  reader_copied,
  reader_copy,
  reader_copy_ayah,
  reader_customize_appearance,
  reader_dark,
  reader_default,
  reader_dir_ltr,
  reader_dir_rtl,
  reader_dismiss_update,
  reader_downloading_offline_pack,
  reader_downloading_quran,
  reader_full_surah,
  reader_hizb_item,
  reader_home_label,
  reader_index_ayah_count,
  reader_index_juz_title,
  reader_index_page_sajda_legend,
  reader_index_pages_title,
  reader_index_sajda,
  reader_index_sajda_count,
  reader_index_surahs_title,
  reader_index_yours_continue,
  reader_index_yours_empty,
  reader_index_yours_recent,
  reader_index_yours_title,
  reader_index_yours_view_all,
  reader_jump,
  reader_juz,
  reader_juz_count,
  reader_juz_item,
  reader_manzil_item,
  reader_ruku_item,
  reader_sajda_obligatory,
  reader_sajda_recommended,
  reader_sort_label,
  reader_sort_mushaf,
  reader_sort_revelation,
  reader_larger_arabic_text,
  reader_light,
  reader_more_ayahs_unavailable,
  reader_navigation_description,
  reader_navigation_error,
  reader_navigation_loading,
  reader_nav_manual_pages,
  reader_next_surah,
  reader_position_hizb,
  reader_position_juz,
  reader_position_page,
  reader_prev_surah,
  reader_network_unavailable,
  reader_new_version_ready,
  reader_no_translations,
  reader_note_placeholder,
  reader_note_saved,
  reader_note_tafsir,
  reader_offline,
  reader_offline_cached,
  reader_offline_copy_unavailable,
  reader_offline_data_unavailable,
  reader_offline_download,
  reader_offline_download_failed,
  reader_offline_label,
  reader_offline_pack_ready,
  reader_offline_routes,
  reader_offline_title,
  reader_offline_working,
  reader_open_note_tafsir,
  reader_open_panel,
  reader_opening,
  reader_indopak_font_loading,
  reader_indopak_font_unavailable,
  reader_reload_page,
  reader_original,
  reader_page_abbreviation,
  reader_page_count,
  reader_page_item,
  reader_page_unavailable,
  reader_preparing_offline_pack,
  reader_primary_nav,
  reader_quran_book,
  reader_range_translation_unavailable,
  reader_reading,
  reader_reading_arabic,
  reader_reading_translation,
  reader_reading_translation_pick,
  reader_reading_recent,
  reader_reading_pick_note,
  reader_reading_mode,
  reader_reload_open_tabs,
  reader_reload_update,
  reader_remove_bookmark,
  reader_remove_offline,
  reader_retry,
  reader_saved_on,
  reader_search_quran,
  reader_seo_breadcrumb_surah,
  reader_seo_home,
  reader_seo_hizb_description,
  reader_seo_hizb_title,
  reader_seo_juz_description,
  reader_seo_juz_index_description,
  reader_seo_juz_index_title,
  reader_seo_juz_title,
  reader_seo_page_description,
  reader_seo_page_title,
  reader_seo_pages_index_description,
  reader_seo_pages_index_title,
  reader_seo_quran,
  reader_seo_surah_index_description,
  reader_seo_surah_index_title,
  reader_seo_surah_description_translation,
  reader_seo_surah_description_uthmani,
  reader_seo_surah_title,
  reader_seo_translation_hizb_description,
  reader_seo_translation_juz_description,
  reader_seo_translation_page_description,
  reader_seo_yours_description,
  reader_seo_yours_title,
  reader_share,
  reader_share_failed,
  reader_share_unavailable,
  reader_share_verse,
  reader_sidebar_title,
  reader_sidebar_toggle,
  reader_sign_in,
  reader_site_panel,
  reader_smaller_arabic_text,
  reader_source_qul,
  reader_source_quranenc,
  reader_source_tanzil,
  reader_source,
  reader_stacked_clear,
  reader_stacked_count,
  reader_stacked_error,
  reader_stacked_full,
  reader_stacked_hidden_note,
  reader_stacked_loading,
  reader_stacked_move_down,
  reader_stacked_move_up,
  reader_stacked_none_selected,
  reader_stacked_off,
  reader_stacked_on,
  reader_stacked_open,
  reader_stacked_remove,
  reader_stacked_search_placeholder,
  reader_stacked_selected,
  reader_stacked_show,
  reader_stacked_title,
  reader_staging_offline_pack,
  reader_storage,
  reader_surah_nav_label,
  reader_surah_page,
  reader_surah_pages,
  reader_tafsir,
  reader_theme,
  reader_toggle_theme,
  reader_tooltip_direction,
  reader_tooltip_language,
  reader_tooltip_size,
  reader_tooltip_translator,
  reader_translation_unavailable,
  reader_translations_back,
  reader_translations_cap_note,
  reader_translations_close,
  reader_translations_description,
  reader_translations_done,
  reader_translations_languages_label,
  reader_translations_no_matches,
  reader_translations_open,
  reader_translations_results,
  reader_translations_results_one,
  reader_translations_go_to,
  reader_your_note,
} from "#lib/i18n/m/reader.js";
import type { FooterResolvedCopy, NavResolvedCopy } from "#lib/i18n/marketing-copy.js";
import { getLocale } from "#lib/paraglide/runtime.js";
import type { TranslationProvenance } from "#lib/quran/catalogue.js";

type BrowseMode = "surah" | "ayah" | "juz" | "page" | "ruku" | "manzil" | "sajda";
type RangeKind = "juz" | "page" | "hizb" | "ruku" | "manzil";

export interface ReaderUiCopy {
  readonly locale: UiLocale;
  readonly direction: UiDirection;
  readonly skipToContent: string;
  readonly appearanceTrigger: string;
  readonly shell: {
    readonly opening: string;
    readonly indopakFontLoading: string;
    readonly indopakFontUnavailable: string;
    readonly reloadPage: string;
    readonly surahPage: (surah: number, page: number, count: number) => string;
    readonly surahPagesLabel: string;
    readonly surahNavLabel: string;
    readonly prevSurahLabel: string;
    readonly nextSurahLabel: string;
    readonly manualPagesLabel: string;
    readonly positionPage: (page: number) => string;
    readonly positionJuz: (juz: number) => string;
    readonly positionHizb: (hizb: number) => string;
    readonly arabicTextSizeLabel: string;
    readonly smallerArabicTextLabel: string;
    readonly largerArabicTextLabel: string;
    readonly readingModeLabel: string;
    readonly ayahByAyah: string;
    readonly ayahs: string;
    readonly reading: string;
    readonly readingArabic: string;
    readonly readingTranslation: string;
    readonly readingTranslationPick: string;
    readonly readingRecent: string;
    readonly readingPickNote: string;
    readonly continueReading: (reference: string) => string;
    readonly jump: string;
    readonly retry: string;
    readonly translationUnavailable: string;
    readonly pageUnavailable: (page: number) => string;
    readonly offlineCopyUnavailable: string;
    readonly networkUnavailable: string;
    readonly offlineDataUnavailable: string;
    readonly moreAyahsUnavailable: string;
  };
  readonly sidebar: {
    readonly clearSearch: string;
    readonly browseLabel: string;
    readonly mode: (mode: BrowseMode) => string;
    readonly loadingNavigation: string;
    readonly navigationError: string;
    readonly navigationDescription: string;
    readonly pageAbbreviation: string;
    readonly juzLabel: string;
    readonly rangeItem: (kind: RangeKind, index: number) => string;
    readonly sortLabel: string;
    readonly sortMushaf: string;
    readonly sortRevelation: string;
    readonly sajdaKind: (kind: "recommended" | "obligatory") => string;
  };
  readonly range: {
    readonly juz: string;
    readonly page: string;
    readonly pageAbbreviation: string;
    readonly fullSurah: string;
    readonly translationUnavailable: string;
    readonly item: (kind: RangeKind, index: number) => string;
    readonly juzCount: (count: number) => string;
  };
  readonly index: {
    readonly juzTitle: string;
    readonly surahsTitle: string;
    readonly pagesTitle: string;
    readonly yoursTitle: string;
    readonly yoursContinue: string;
    readonly yoursRecent: string;
    readonly yoursViewAll: string;
    readonly yoursEmpty: string;
    readonly ayahCount: (count: number) => string;
    readonly pageCount: (count: number) => string;
    readonly sajda: string;
    readonly sajdaCount: (count: number) => string;
    readonly pageSajdaLegend: string;
  };
  readonly sources: {
    readonly source: string;
    readonly arabic: string;
    readonly original: string;
    readonly default: string;
    readonly noTranslations: string;
  };
  readonly verse: {
    readonly bookmark: string;
    readonly removeBookmark: string;
    readonly bookmarkVerse: string;
    readonly bookmarkRange: string;
    readonly copy: string;
    readonly copied: string;
    readonly copyAyah: string;
    readonly share: string;
    readonly shareFailed: string;
    readonly shareUnavailable: string;
    readonly shareVerse: string;
    readonly noteTafsir: string;
    readonly openNoteTafsir: string;
    readonly closeNoteTafsir: string;
    readonly tafsir: string;
    readonly yourNote: string;
    readonly notePlaceholder: string;
    readonly noteSaved: string;
  };
  readonly nav: NavResolvedCopy & {
    readonly sidebarToggle: string;
    readonly sidebarTitle: string;
    readonly homeLabel: (siteName: string) => string;
  };
  readonly footer: FooterResolvedCopy;
  readonly footerLinks: FooterLinkLabels;
  readonly offline: {
    readonly label: string;
    readonly packReady: string;
    readonly preparingPack: string;
    readonly downloadingPack: string;
    readonly stagingPack: string;
    readonly downloadFailed: string;
    readonly download: string;
    readonly remove: string;
    readonly working: string;
    readonly routes: (count: number) => string;
    readonly savedOn: (date: string) => string;
    readonly storage: (usage: string, quota: string) => string;
    readonly preparingQuran: string;
  };
  readonly update: {
    readonly ready: string;
    readonly reloadDescription: string;
    readonly reloadOpenTabs: string;
    readonly dismiss: string;
  };
  readonly seo: {
    readonly home: string;
    readonly quran: string;
    readonly juzIndexTitle: string;
    readonly juzIndexDescription: string;
    readonly surahIndexTitle: string;
    readonly surahIndexDescription: string;
    readonly pagesIndexTitle: string;
    readonly pagesIndexDescription: string;
    readonly yoursTitle: string;
    readonly yoursDescription: string;
    readonly juzTitle: (index: number, first: string, last: string) => string;
    readonly juzDescription: (index: number, first: string, last: string) => string;
    readonly pageTitle: (index: number, first: string, last: string) => string;
    readonly pageDescription: (index: number, first: string, last: string) => string;
    readonly translationJuzDescription: (index: number, first: string, last: string) => string;
    readonly translationPageDescription: (index: number, first: string, last: string) => string;
    readonly surahTitle: (surah: number, name: string) => string;
    readonly hizbTitle: (index: number, first: string, last: string) => string;
    readonly hizbDescription: (index: number, first: string, last: string) => string;
    readonly translationHizbDescription: (index: number, first: string, last: string) => string;
    readonly surahDescriptionUthmani: (name: string, arabic: string) => string;
    readonly surahDescriptionTranslation: (name: string, arabic: string) => string;
    readonly breadcrumbSurah: (name: string) => string;
    readonly quranBook: string;
  };
  readonly stacked: {
    readonly title: string;
    readonly searchPlaceholder: string;
    readonly selected: string;
    readonly show: string;
    readonly on: string;
    readonly off: string;
    readonly clear: string;
    readonly count: (n: number, max: number) => string;
    readonly full: (max: number) => string;
    readonly moveUp: string;
    readonly moveDown: string;
    readonly remove: string;
    readonly open: string;
    readonly loading: string;
    readonly error: string;
    readonly noneSelected: string;
    readonly hiddenNote: string;
  };
  readonly translations: {
    readonly open: string;
    readonly close: string;
    readonly description: string;
    readonly done: string;
    readonly back: string;
    readonly languagesLabel: string;
    readonly goTo: string;
    readonly noMatches: string;
    readonly results: (count: number) => string;
    readonly capNote: (max: number) => string;
    readonly tooltipTranslator: string;
    readonly tooltipLanguage: string;
    readonly tooltipSize: string;
    readonly tooltipDirection: string;
    readonly sourceLabel: (provenance: TranslationProvenance) => string;
    readonly dirLabel: (direction: "ltr" | "rtl") => string;
  };
}

type ReaderNoArgs = <Inputs>(message: (inputs?: Inputs, options?: { locale?: UiLocale }) => string) => string;

function readerModeLabel(value: BrowseMode, noArgs: ReaderNoArgs): string {
  switch (value) {
    case "surah":
      return noArgs(reader_browse_surah);
    case "ayah":
      return noArgs(reader_browse_ayah);
    case "juz":
      return noArgs(reader_browse_juz);
    case "page":
      return noArgs(reader_browse_page);
    case "ruku":
      return noArgs(reader_browse_ruku);
    case "manzil":
      return noArgs(reader_browse_manzil);
    case "sajda":
      return noArgs(reader_browse_sajda);
    default: {
      const unreachable: never = value;
      throw new Error(`Unhandled browse mode: ${String(unreachable)}`);
    }
  }
}

function readerRangeItem(kind: RangeKind, index: number, options: { locale: UiLocale }): string {
  switch (kind) {
    case "juz":
      return reader_juz_item({ index }, options);
    case "page":
      return reader_page_item({ index }, options);
    case "hizb":
      return reader_hizb_item({ index }, options);
    case "ruku":
      return reader_ruku_item({ index }, options);
    case "manzil":
      return reader_manzil_item({ index }, options);
    default: {
      const unreachable: never = kind;
      throw new Error(`Unhandled range kind: ${String(unreachable)}`);
    }
  }
}

function buildReaderShellAndNav(
  options: { locale: UiLocale },
  noArgs: ReaderNoArgs,
): Pick<ReaderUiCopy, "shell" | "sidebar" | "range" | "index" | "sources"> {
  const mode = (value: BrowseMode): string => readerModeLabel(value, noArgs);
  const rangeItem = (kind: RangeKind, index: number): string => readerRangeItem(kind, index, options);
  return {
    shell: {
      opening: noArgs(reader_opening),
      indopakFontLoading: noArgs(reader_indopak_font_loading),
      indopakFontUnavailable: noArgs(reader_indopak_font_unavailable),
      reloadPage: noArgs(reader_reload_page),
      surahPage: (surah, page, count) => reader_surah_page({ surah, page, count }, options),
      surahPagesLabel: noArgs(reader_surah_pages),
      surahNavLabel: noArgs(reader_surah_nav_label),
      prevSurahLabel: noArgs(reader_prev_surah),
      nextSurahLabel: noArgs(reader_next_surah),
      manualPagesLabel: noArgs(reader_nav_manual_pages),
      positionPage: (page) => reader_position_page({ page }, options),
      positionJuz: (juz) => reader_position_juz({ juz }, options),
      positionHizb: (hizb) => reader_position_hizb({ hizb }, options),
      arabicTextSizeLabel: noArgs(reader_arabic_text_size),
      smallerArabicTextLabel: noArgs(reader_smaller_arabic_text),
      largerArabicTextLabel: noArgs(reader_larger_arabic_text),
      readingModeLabel: noArgs(reader_reading_mode),
      ayahByAyah: noArgs(reader_ayah_by_ayah),
      ayahs: noArgs(reader_ayahs),
      reading: noArgs(reader_reading),
      readingArabic: noArgs(reader_reading_arabic),
      readingTranslation: noArgs(reader_reading_translation),
      readingTranslationPick: noArgs(reader_reading_translation_pick),
      readingRecent: noArgs(reader_reading_recent),
      readingPickNote: noArgs(reader_reading_pick_note),
      continueReading: (reference) => reader_continue_reading({ reference }, options),
      jump: noArgs(reader_jump),
      retry: noArgs(reader_retry),
      translationUnavailable: noArgs(reader_translation_unavailable),
      pageUnavailable: (page) => reader_page_unavailable({ page }, options),
      offlineCopyUnavailable: noArgs(reader_offline_copy_unavailable),
      networkUnavailable: noArgs(reader_network_unavailable),
      offlineDataUnavailable: noArgs(reader_offline_data_unavailable),
      moreAyahsUnavailable: noArgs(reader_more_ayahs_unavailable),
    },
    sidebar: {
      clearSearch: noArgs(reader_clear_search),
      browseLabel: noArgs(reader_browse),
      mode,
      loadingNavigation: noArgs(reader_navigation_loading),
      navigationError: noArgs(reader_navigation_error),
      navigationDescription: noArgs(reader_navigation_description),
      pageAbbreviation: noArgs(reader_page_abbreviation),
      juzLabel: noArgs(reader_juz),
      rangeItem,
      sortLabel: noArgs(reader_sort_label),
      sortMushaf: noArgs(reader_sort_mushaf),
      sortRevelation: noArgs(reader_sort_revelation),
      sajdaKind: (kind) => (kind === "obligatory" ? noArgs(reader_sajda_obligatory) : noArgs(reader_sajda_recommended)),
    },
    range: {
      juz: noArgs(reader_juz),
      page: noArgs(reader_browse_page),
      pageAbbreviation: noArgs(reader_page_abbreviation),
      fullSurah: noArgs(reader_full_surah),
      translationUnavailable: noArgs(reader_range_translation_unavailable),
      item: rangeItem,
      juzCount: (count) => reader_juz_count({ count }, options),
    },
    index: {
      juzTitle: noArgs(reader_index_juz_title),
      surahsTitle: noArgs(reader_index_surahs_title),
      pagesTitle: noArgs(reader_index_pages_title),
      yoursTitle: noArgs(reader_index_yours_title),
      yoursContinue: noArgs(reader_index_yours_continue),
      yoursRecent: noArgs(reader_index_yours_recent),
      yoursViewAll: noArgs(reader_index_yours_view_all),
      yoursEmpty: noArgs(reader_index_yours_empty),
      ayahCount: (count) => reader_index_ayah_count({ count }, options),
      pageCount: (count) => reader_page_count({ count }, options),
      sajda: noArgs(reader_index_sajda),
      sajdaCount: (count) => reader_index_sajda_count({ count }, options),
      pageSajdaLegend: noArgs(reader_index_page_sajda_legend),
    },
    sources: {
      source: noArgs(reader_source),
      arabic: noArgs(reader_arabic),
      original: noArgs(reader_original),
      default: noArgs(reader_default),
      noTranslations: noArgs(reader_no_translations),
    },
  };
}

function buildReaderChromeAndOffline(
  options: { locale: UiLocale },
  noArgs: ReaderNoArgs,
): Pick<ReaderUiCopy, "verse" | "nav" | "footer" | "footerLinks" | "offline" | "update"> {
  return {
    verse: {
      bookmark: noArgs(reader_bookmark),
      removeBookmark: noArgs(reader_remove_bookmark),
      bookmarkVerse: noArgs(reader_bookmark_verse),
      bookmarkRange: noArgs(reader_bookmark_range),
      copy: noArgs(reader_copy),
      copied: noArgs(reader_copied),
      copyAyah: noArgs(reader_copy_ayah),
      share: noArgs(reader_share),
      shareFailed: noArgs(reader_share_failed),
      shareUnavailable: noArgs(reader_share_unavailable),
      shareVerse: noArgs(reader_share_verse),
      noteTafsir: noArgs(reader_note_tafsir),
      openNoteTafsir: noArgs(reader_open_note_tafsir),
      closeNoteTafsir: noArgs(reader_close_note_tafsir),
      tafsir: noArgs(reader_tafsir),
      yourNote: noArgs(reader_your_note),
      notePlaceholder: noArgs(reader_note_placeholder),
      noteSaved: noArgs(reader_note_saved),
    },
    nav: {
      primaryLabel: noArgs(reader_primary_nav),
      offlineLabel: noArgs(reader_offline),
      offlineTitle: noArgs(reader_offline_title),
      offlineDetail: noArgs(reader_offline_cached),
      searchQuran: noArgs(reader_search_quran),
      searchPage: noArgs(nav_search_page),
      account: noArgs(reader_account),
      signIn: noArgs(reader_sign_in),
      openPanel: noArgs(reader_open_panel),
      closePanel: noArgs(reader_close_panel),
      sitePanel: noArgs(reader_site_panel),
      appearance: noArgs(reader_appearance),
      toggleTheme: noArgs(reader_toggle_theme),
      theme: noArgs(reader_theme),
      settings: noArgs(nav_settings),
      bookmarks: noArgs(nav_bookmarks),
      themeNames: {
        dark: noArgs(reader_dark),
        light: noArgs(reader_light),
      },
      sidebarToggle: noArgs(reader_sidebar_toggle),
      sidebarTitle: noArgs(reader_sidebar_title),
      homeLabel: (siteName) => reader_home_label({ siteName }, options),
    },
    footer: {
      blurb: noArgs(footer_blurb),
      socialX: noArgs(footer_social_x),
      productHeading: noArgs(footer_product_heading),
      productLabel: noArgs(footer_product_label),
      companyHeading: noArgs(footer_company_heading),
      companyLabel: noArgs(footer_company_label),
      legalHeading: noArgs(footer_legal_heading),
      legalLabel: noArgs(footer_legal_label),
      builtBy: noArgs(footer_built_by),
      projectBy: noArgs(footer_project_by),
    },
    footerLinks: {
      readQuran: noArgs(footer_read_quran),
      bookmarks: noArgs(footer_bookmarks),
      whatsInside: noArgs(footer_whats_inside),
      about: noArgs(footer_about),
      faq: noArgs(footer_faq),
      contact: noArgs(footer_contact),
      changelog: noArgs(footer_changelog),
      privacy: noArgs(footer_privacy),
      terms: noArgs(footer_terms),
      dmca: noArgs(footer_dmca),
    },
    offline: {
      label: noArgs(reader_offline_label),
      packReady: noArgs(reader_offline_pack_ready),
      preparingPack: noArgs(reader_preparing_offline_pack),
      downloadingPack: noArgs(reader_downloading_offline_pack),
      stagingPack: noArgs(reader_staging_offline_pack),
      downloadFailed: noArgs(reader_offline_download_failed),
      download: noArgs(reader_offline_download),
      remove: noArgs(reader_remove_offline),
      working: noArgs(reader_offline_working),
      routes: (count) => reader_offline_routes({ count }, options),
      savedOn: (date) => reader_saved_on({ date }, options),
      storage: (usage, quota) => reader_storage({ usage, quota }, options),
      preparingQuran: noArgs(reader_downloading_quran),
    },
    update: {
      ready: noArgs(reader_new_version_ready),
      reloadDescription: noArgs(reader_reload_update),
      reloadOpenTabs: noArgs(reader_reload_open_tabs),
      dismiss: noArgs(reader_dismiss_update),
    },
  };
}

function sourceProvenanceLabel(provenance: TranslationProvenance, noArgs: ReaderNoArgs): string {
  switch (provenance) {
    case "qul":
      return noArgs(reader_source_qul);
    case "quranenc":
      return noArgs(reader_source_quranenc);
    case "tanzil":
      return noArgs(reader_source_tanzil);
    default: {
      const unreachable: never = provenance;
      throw new Error(`Unhandled provenance: ${String(unreachable)}`);
    }
  }
}

function buildReaderSeoAndTranslations(
  options: { locale: UiLocale },
  noArgs: ReaderNoArgs,
): Pick<ReaderUiCopy, "seo" | "stacked" | "translations"> {
  return {
    seo: {
      home: noArgs(reader_seo_home),
      quran: noArgs(reader_seo_quran),
      juzIndexTitle: noArgs(reader_seo_juz_index_title),
      juzIndexDescription: noArgs(reader_seo_juz_index_description),
      surahIndexTitle: noArgs(reader_seo_surah_index_title),
      surahIndexDescription: noArgs(reader_seo_surah_index_description),
      pagesIndexTitle: noArgs(reader_seo_pages_index_title),
      pagesIndexDescription: noArgs(reader_seo_pages_index_description),
      yoursTitle: noArgs(reader_seo_yours_title),
      yoursDescription: noArgs(reader_seo_yours_description),
      juzTitle: (index, first, last) => reader_seo_juz_title({ index, first, last }, options),
      juzDescription: (index, first, last) => reader_seo_juz_description({ index, first, last }, options),
      pageTitle: (index, first, last) => reader_seo_page_title({ index, first, last }, options),
      pageDescription: (index, first, last) => reader_seo_page_description({ index, first, last }, options),
      translationJuzDescription: (index, first, last) =>
        reader_seo_translation_juz_description({ index, first, last }, options),
      translationPageDescription: (index, first, last) =>
        reader_seo_translation_page_description({ index, first, last }, options),
      surahTitle: (surah, name) => reader_seo_surah_title({ surah, name }, options),
      hizbTitle: (index, first, last) => reader_seo_hizb_title({ index, first, last }, options),
      hizbDescription: (index, first, last) => reader_seo_hizb_description({ index, first, last }, options),
      translationHizbDescription: (index, first, last) =>
        reader_seo_translation_hizb_description({ index, first, last }, options),
      surahDescriptionUthmani: (name, arabic) => reader_seo_surah_description_uthmani({ name, arabic }, options),
      surahDescriptionTranslation: (name, arabic) =>
        reader_seo_surah_description_translation({ name, arabic }, options),
      breadcrumbSurah: (name) => reader_seo_breadcrumb_surah({ name }, options),
      quranBook: noArgs(reader_quran_book),
    },
    stacked: {
      title: noArgs(reader_stacked_title),
      searchPlaceholder: noArgs(reader_stacked_search_placeholder),
      selected: noArgs(reader_stacked_selected),
      show: noArgs(reader_stacked_show),
      on: noArgs(reader_stacked_on),
      off: noArgs(reader_stacked_off),
      clear: noArgs(reader_stacked_clear),
      count: (n, max) => reader_stacked_count({ n, max }, options),
      full: (max) => reader_stacked_full({ max }, options),
      moveUp: noArgs(reader_stacked_move_up),
      moveDown: noArgs(reader_stacked_move_down),
      remove: noArgs(reader_stacked_remove),
      open: noArgs(reader_stacked_open),
      loading: noArgs(reader_stacked_loading),
      error: noArgs(reader_stacked_error),
      noneSelected: noArgs(reader_stacked_none_selected),
      hiddenNote: noArgs(reader_stacked_hidden_note),
    },
    translations: {
      open: noArgs(reader_translations_open),
      back: noArgs(reader_translations_back),
      close: noArgs(reader_translations_close),
      description: noArgs(reader_translations_description),
      done: noArgs(reader_translations_done),
      languagesLabel: noArgs(reader_translations_languages_label),
      goTo: noArgs(reader_translations_go_to),
      noMatches: noArgs(reader_translations_no_matches),
      results: (count) =>
        count === 1 ? reader_translations_results_one(options) : reader_translations_results({ count }, options),
      capNote: (max) => reader_translations_cap_note({ max }, options),
      tooltipTranslator: noArgs(reader_tooltip_translator),
      tooltipLanguage: noArgs(reader_tooltip_language),
      tooltipSize: noArgs(reader_tooltip_size),
      tooltipDirection: noArgs(reader_tooltip_direction),
      sourceLabel: (provenance) => sourceProvenanceLabel(provenance, noArgs),
      dirLabel: (direction) => (direction === "ltr" ? noArgs(reader_dir_ltr) : noArgs(reader_dir_rtl)),
    },
  };
}

function createReaderUiCopy(locale: UiLocale): ReaderUiCopy {
  const options = { locale };
  const noArgs: ReaderNoArgs = (message) => message(undefined, options);
  return {
    locale,
    direction: uiDirection(locale),
    skipToContent: noArgs(skip_to_content),
    appearanceTrigger: noArgs(reader_customize_appearance),
    ...buildReaderShellAndNav(options, noArgs),
    ...buildReaderChromeAndOffline(options, noArgs),
    ...buildReaderSeoAndTranslations(options, noArgs),
  };
}

export function getReaderUiCopy(locale: UiLocale = getLocale()): ReaderUiCopy {
  return createReaderUiCopy(locale);
}
