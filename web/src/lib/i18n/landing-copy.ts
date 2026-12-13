import {
  landing_bismillah,
  landing_bismillah_meaning,
  landing_card_azkar_desc,
  landing_card_azkar_title,
  landing_card_bookmarks_desc,
  landing_card_bookmarks_title,
  landing_card_juz_desc,
  landing_card_pages_desc,
  landing_card_surahs_desc,
  landing_card_yours_desc,
  landing_hero_title_full,
  landing_index_juz,
  landing_index_label,
  landing_index_pages,
  landing_index_surahs,
  landing_index_yours,
  landing_iqra,
  landing_iqra_meaning,
  landing_often_opened,
  landing_search_label,
  landing_search_placeholder,
  landing_surah_ayahs,
  seo_home_description,
  seo_home_image_alt,
  seo_home_title,
} from "#lib/i18n/m/landing.js";
import type {
  LandingResolvedCopy,
  MarketingLocale,
  MarketingSeoCopy,
} from "#lib/i18n/marketing-copy.js";

export function resolveLandingCopy(locale: MarketingLocale): LandingResolvedCopy {
  const options = { locale } as const;
  return {
    heroTitleFull: landing_hero_title_full(undefined, options),
    bismillah: landing_bismillah(undefined, options),
    bismillahMeaning: landing_bismillah_meaning(undefined, options),
    iqra: landing_iqra(undefined, options),
    iqraMeaning: landing_iqra_meaning(undefined, options),
    searchLabel: landing_search_label(undefined, options),
    searchPlaceholder: landing_search_placeholder(undefined, options),
    oftenOpened: landing_often_opened(undefined, options),
    indexLabel: landing_index_label(undefined, options),
    indexSurahs: landing_index_surahs(undefined, options),
    indexJuz: landing_index_juz(undefined, options),
    indexPages: landing_index_pages(undefined, options),
    indexYours: landing_index_yours(undefined, options),
    cardSurahsDesc: landing_card_surahs_desc(undefined, options),
    cardJuzDesc: landing_card_juz_desc(undefined, options),
    cardPagesDesc: landing_card_pages_desc(undefined, options),
    cardAzkarTitle: landing_card_azkar_title(undefined, options),
    cardAzkarDesc: landing_card_azkar_desc(undefined, options),
    cardBookmarksTitle: landing_card_bookmarks_title(undefined, options),
    cardBookmarksDesc: landing_card_bookmarks_desc(undefined, options),
    cardYoursDesc: landing_card_yours_desc(undefined, options),
    ayahCount: (count) => landing_surah_ayahs({ count }, options),
  };
}

export function resolveLandingSeoCopy(locale: MarketingLocale): MarketingSeoCopy {
  return {
    title: seo_home_title(undefined, { locale }),
    description: seo_home_description(undefined, { locale }),
    imageAlt: seo_home_image_alt(undefined, { locale }),
  };
}
