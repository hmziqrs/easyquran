import {
  offlinePackStatus,
  type OfflinePackCopy,
} from "#lib/components/status/offline-pack-copy.js";
import type { AppearanceMode, PaletteId } from "#lib/config/site.js";
import { QuranScript } from "#lib/data/quran-types.js";
import type { UiDirection, UiLocale } from "#lib/i18n/locales.js";
import { uiDirection } from "#lib/i18n/locales.js";
import {
  reader_analytics,
  reader_mode,
  reader_notifications,
  reader_notifications_blocked,
  reader_notifications_browser_unsupported,
  reader_notifications_checking,
  reader_notifications_error,
  reader_notifications_off,
  reader_notifications_off_updates,
  reader_notifications_on,
  reader_notifications_unavailable,
  reader_off,
  reader_on,
} from "#lib/i18n/m/reader-settings.js";
import {
  reader_arabic_text_size,
  reader_ayah_by_ayah,
  reader_reading,
} from "#lib/i18n/m/reader.js";
import {
  settings_account_device_note,
  settings_account_intro,
  settings_account_open,
  settings_account_sign_in,
  settings_account_signed_in_as,
  settings_account_signed_in_heading,
  settings_account_signed_out_note,
  settings_app_check_updates,
  settings_app_install,
  settings_app_install_browser_note,
  settings_app_install_standalone_note,
  settings_app_installed,
  settings_app_intro,
  settings_app_latest,
  settings_app_reload_update,
  settings_app_status_checking,
  settings_app_status_unknown,
  settings_app_status_update_ready,
  settings_app_status_up_to_date,
  settings_app_version_not_controlling,
  settings_appearance_floater,
  settings_appearance_floater_note,
  settings_appearance_intro,
  settings_language,
  settings_palette,
  settings_palette_ink_label,
  settings_palette_ink_note,
  settings_palette_sacred_label,
  settings_palette_sacred_note,
  settings_palette_sapphire_label,
  settings_palette_sapphire_note,
  settings_palette_sepia_label,
  settings_palette_sepia_note,
  settings_privacy_intro,
  settings_privacy_analytics_status,
  settings_privacy_analytics_note,
  settings_privacy_reminders,
  settings_privacy_reminders_error,
  settings_privacy_reminders_intro,
  settings_privacy_reminders_invalid,
  settings_privacy_reminders_load_error,
  settings_privacy_reminders_needs_push,
  settings_privacy_reminders_quiet,
  settings_privacy_reminders_quiet_from,
  settings_privacy_reminders_quiet_until,
  settings_privacy_reminders_signed_out,
  settings_privacy_reminders_time,
  settings_privacy_reminders_zone,
  settings_privacy_sign_out,
  settings_privacy_sign_out_error,
  settings_privacy_sync_note,
  settings_reading_arabic_font,
  settings_reading_script,
  settings_reading_script_uthmani,
  settings_reading_script_uthmani_annotated,
  settings_reading_script_simple_clean,
  settings_reading_script_indopak,
  settings_reading_script_tajweed,
  settings_reading_script_disabled_note,
  settings_reading_font_amiri,
  settings_reading_font_hafs,
  settings_reading_font_taha_v1,
  settings_reading_font_taha_v1_bold,
  settings_reading_font_digitalkhatt_indopak,
  settings_reading_font_noto,
  settings_reading_font_sans,
  settings_reading_font_scheherazade,
  settings_reading_font_serif,
  settings_reading_intro,
  settings_reading_preview,
  settings_reading_sample,
  settings_reading_sample_alt,
  settings_reading_resume,
  settings_reading_resume_note,
  settings_reading_translation_font,
  settings_reading_translation_size,
  settings_section_account,
  settings_section_app,
  settings_section_appearance,
  settings_section_audio,
  settings_section_privacy,
  settings_section_reading,
  settings_section_storage,
  settings_sections_label,
  settings_storage_arabic_error,
  settings_storage_busy_error,
  settings_storage_cap_note,
  settings_storage_clear_pages,
  settings_storage_clear_pages_done,
  settings_storage_clear_pages_unavailable,
  settings_storage_downloads_heading,
  settings_storage_downloads_link,
  settings_storage_empty,
  settings_storage_error,
  settings_storage_estimate_note,
  settings_storage_freed,
  settings_storage_in_use,
  settings_storage_intro,
  settings_storage_layer_arabic,
  settings_storage_layer_data,
  settings_storage_layer_other,
  settings_storage_layer_pack,
  settings_storage_layer_pages,
  settings_storage_layer_translations,
  settings_storage_last_used,
  settings_storage_loading,
  settings_storage_never_used,
  settings_storage_offline_pack_note,
  settings_storage_pack_bar_preparing,
  settings_storage_pack_bar_ready,
  settings_storage_pack_busy,
  settings_storage_pack_heading,
  settings_storage_pack_retry,
  settings_storage_pack_routes,
  settings_storage_pack_saved,
  settings_storage_pack_status_active,
  settings_storage_pack_status_downloading,
  settings_storage_pack_status_error,
  settings_storage_pack_status_unavailable,
  settings_storage_pack_status_off,
  settings_storage_pack_status_on,
  settings_storage_pack_status_staging,
  settings_storage_pack_toggle_off,
  settings_storage_pack_toggle_on,
  settings_storage_pack_usage,
  settings_storage_opfs_absent,
  settings_storage_persist_declined,
  settings_storage_persist_denied,
  settings_storage_persist_granted,
  settings_storage_persist_heading,
  settings_storage_persist_request,
  settings_storage_persist_unavailable,
  settings_storage_quota_note,
  settings_storage_quota_warning,
  settings_storage_remove,
  settings_storage_remove_all,
  settings_storage_remove_all_confirm,
  settings_storage_remove_cancel,
  settings_storage_remove_confirm_action,
  settings_storage_remove_confirm_title,
  settings_storage_removed,
  settings_storage_removed_all,
  settings_storage_required_group,
  settings_storage_required_note,
  settings_storage_retention_note,
  settings_storage_script_indopak,
  settings_storage_script_simple_clean,
  settings_storage_script_tajweed,
  settings_storage_script_translation,
  settings_storage_script_uthmani,
  settings_storage_script_uthmani_annotated,
  settings_storage_retry,
  settings_storage_store_idb,
  settings_storage_store_memory,
  settings_storage_store_opfs,
  settings_storage_usage,
  settings_storage_used_of,
  settings_data_error_future,
  settings_data_error_malformed,
  settings_data_error_not_export,
  settings_data_error_read,
  settings_data_export,
  settings_data_export_note,
  settings_data_import,
  settings_data_import_done,
  settings_data_import_invalid,
  settings_data_import_note,
  settings_data_intro,
  settings_section_data,
  settings_title,
} from "#lib/i18n/m/settings.js";
import { theme_dark, theme_light, theme_system } from "#lib/i18n/m/theme.js";
import type { SurfaceResolvedCopy } from "#lib/i18n/marketing-copy.js";
import { getReaderSettingsCopy, type ReaderSettingsCopy } from "#lib/i18n/reader-settings-copy.js";
import { getLocale } from "#lib/paraglide/runtime.js";

export type { ReaderSettingsCopy };

/** Palette + appearance option copy (documentation/design-system.md §25/§59). */
export interface AppearancePanelCopy {
  readonly appearanceLabel: string;
  readonly paletteLabel: string;
  readonly appearanceNames: Readonly<Record<AppearanceMode, string>>;
  readonly palettes: Readonly<Record<PaletteId, SurfaceResolvedCopy>>;
}

export interface SettingsCopy {
  readonly locale: UiLocale;
  readonly direction: UiDirection;
  readonly title: string;
  readonly sectionsLabel: string;
  readonly nav: {
    readonly storage: string;
    readonly appearance: string;
    readonly reading: string;
    readonly audio: string;
    readonly app: string;
    readonly privacy: string;
    readonly account: string;
    readonly data: string;
  };
  readonly data: {
    readonly intro: string;
    readonly exportLabel: string;
    readonly exportNote: string;
    readonly importLabel: string;
    readonly importNote: string;
    readonly imported: (added: number, skipped: number) => string;
    readonly invalid: (count: number) => string;
    readonly errors: {
      readonly malformed: string;
      readonly notExport: string;
      readonly future: string;
      readonly read: string;
    };
  };
  readonly storage: {
    readonly intro: string;
    readonly usage: string;
    readonly usedOf: (used: string) => string;
    readonly quotaNote: (quota: string) => string;
    readonly layers: {
      readonly arabic: string;
      readonly translations: string;
      readonly pack: string;
      readonly pages: string;
      readonly data: string;
      readonly other: string;
    };
    readonly quotaWarning: string;
    readonly capNote: string;
    readonly retentionNote: string;
    readonly downloadsHeading: string;
    /** Link to the /downloads progress screen. */
    readonly downloadsLink: string;
    readonly lastUsed: (when: string) => string;
    readonly neverUsed: string;
    readonly inUse: string;
    readonly requiredGroup: string;
    readonly requiredNote: string;
    readonly scripts: Readonly<Record<QuranScript, string>>;
    /** Annotated Uthmani shares QuranScript.Uthmani with the Tanzil edition, so storage rows resolve it separately. */
    readonly annotatedUthmani: string;
    readonly stores: {
      readonly opfs: string;
      readonly idb: string;
      readonly memory: string;
    };
    readonly remove: string;
    readonly removeConfirmTitle: (name: string) => string;
    readonly removeConfirmAction: string;
    readonly removeCancel: string;
    readonly busyError: string;
    readonly arabicError: string;
    readonly removeAll: string;
    readonly removeAllConfirm: string;
    readonly freed: (size: string) => string;
    readonly removed: (name: string) => string;
    readonly removedAll: string;
    readonly clearPages: string;
    readonly clearPagesDone: string;
    readonly clearPagesUnavailable: string;
    readonly persistHeading: string;
    readonly persistGranted: string;
    readonly persistDenied: string;
    readonly persistDeclined: string;
    readonly persistRequest: string;
    readonly persistUnavailable: string;
    readonly empty: string;
    readonly opfsAbsent: string;
    readonly loading: string;
    readonly error: string;
    readonly retry: string;
    readonly estimateNote: string;
    readonly offlinePackNote: string;
    readonly offlinePack: OfflinePackCopy;
  };
  /**
   * §25 architecture: Palette (sacred/ink/sepia/sapphire) and Appearance (light/dark/system) are
   * separate settings on top of the reader panel copy (custom seeds, copy-CSS, reset).
   */
  readonly appearance: {
    readonly intro: string;
    /** Interface language. The switcher lives here only — never in the header. */
    readonly language: string;
    readonly floater: string;
    readonly floaterNote: string;
    readonly panel: ReaderSettingsCopy & AppearancePanelCopy;
  };
  readonly reading: {
    readonly intro: string;
    readonly arabicScript: string;
    readonly scriptNames: {
      readonly uthmani: string;
      readonly annotatedUthmani: string;
      readonly simpleClean: string;
      readonly indopak: string;
      readonly tajweed: string;
    };
    /** Shown under the script group when any pill is disabled by production gating. */
    readonly scriptDisabledNote: string;
    readonly arabicFont: string;
    readonly fontNames: {
      readonly amiri: string;
      readonly scheherazade: string;
      readonly notoNaskh: string;
      readonly hafs: string;
      readonly tahaV1: string;
      readonly tahaV1Bold: string;
      readonly digitalkhattIndopak: string;
    };
    readonly translationFont: string;
    readonly fontFamilies: {
      readonly sans: string;
      readonly serif: string;
    };
    readonly arabicSize: string;
    readonly translationSize: string;
    readonly preview: string;
    readonly sample: string;
    readonly sampleAlt: string;
    readonly mode: string;
    readonly modeNames: {
      readonly verse: string;
      readonly reading: string;
    };
    /** Feature 5.9 — "Resume instantly" toggle (prefs.instantResume). */
    readonly resume: string;
    readonly resumeNote: string;
    readonly on: string;
    readonly off: string;
  };
  readonly app: {
    readonly intro: string;
    readonly installed: string;
    readonly latest: string;
    readonly statusUpToDate: string;
    readonly statusUpdateReady: string;
    readonly statusChecking: string;
    readonly statusUnknown: string;
    readonly checkUpdates: string;
    readonly reloadUpdate: string;
    readonly install: string;
    readonly installStandaloneNote: string;
    readonly installBrowserNote: string;
    readonly versionNotControlling: string;
  };
  readonly privacy: {
    readonly intro: string;
    readonly analytics: string;
    readonly analyticsStatus: string;
    readonly analyticsNote: string;
    readonly on: string;
    readonly off: string;
    readonly notifications: string;
    readonly notificationsStatus: {
      readonly unavailable: string;
      readonly checking: string;
      readonly browserUnsupported: string;
      readonly blocked: string;
      readonly error: string;
      readonly on: string;
      readonly offUpdates: string;
      readonly off: string;
    };
    readonly syncNote: string;
    readonly signOut: string;
    readonly signOutError: string;
    readonly reminders: {
      readonly heading: string;
      readonly intro: string;
      readonly time: string;
      readonly quiet: string;
      readonly quietFrom: string;
      readonly quietUntil: string;
      readonly zone: (zone: string) => string;
      readonly signedOut: string;
      readonly needsPush: string;
      readonly invalid: string;
      readonly error: string;
      readonly loadError: string;
    };
  };
  readonly account: {
    readonly intro: string;
    readonly signedInHeading: string;
    readonly signedInAs: (name: string) => string;
    readonly signedOutNote: string;
    readonly signIn: string;
    readonly open: string;
    readonly deviceNote: string;
  };
}

/**
 * Settings page copy. Loaded only by the settings route, never eagerly: the `settings` namespace
 * is a lazy chunk, and the appearance section reuses the reader-settings resolver so its messages
 * are not duplicated under new keys. See documentation/quran-system.md (Part 2, Message chunking).
 */
// SAFETY: paraglide is compiled for exactly the UI locales (en/ar in messages/), so getLocale() only ever returns a UiLocale at runtime.
export function getSettingsCopy(locale: UiLocale = getLocale() as UiLocale): SettingsCopy {
  const options = { locale } as const;
  const noArgs = (
    message: (inputs?: undefined, options?: { locale?: UiLocale }) => string,
  ): string => message(undefined, options);
  return {
    locale,
    direction: uiDirection(locale),
    title: noArgs(settings_title),
    sectionsLabel: noArgs(settings_sections_label),
    nav: {
      storage: noArgs(settings_section_storage),
      appearance: noArgs(settings_section_appearance),
      reading: noArgs(settings_section_reading),
      audio: noArgs(settings_section_audio),
      app: noArgs(settings_section_app),
      privacy: noArgs(settings_section_privacy),
      account: noArgs(settings_section_account),
      data: noArgs(settings_section_data),
    },
    data: {
      intro: noArgs(settings_data_intro),
      exportLabel: noArgs(settings_data_export),
      exportNote: noArgs(settings_data_export_note),
      importLabel: noArgs(settings_data_import),
      importNote: noArgs(settings_data_import_note),
      imported: (added, skipped) => settings_data_import_done({ added, skipped }, options),
      invalid: (count) => settings_data_import_invalid({ count }, options),
      errors: {
        malformed: noArgs(settings_data_error_malformed),
        notExport: noArgs(settings_data_error_not_export),
        future: noArgs(settings_data_error_future),
        read: noArgs(settings_data_error_read),
      },
    },
    storage: {
      intro: noArgs(settings_storage_intro),
      usage: noArgs(settings_storage_usage),
      usedOf: (used: string) => settings_storage_used_of({ used }, options),
      quotaNote: (quota: string) => settings_storage_quota_note({ quota }, options),
      layers: {
        arabic: noArgs(settings_storage_layer_arabic),
        translations: noArgs(settings_storage_layer_translations),
        pack: noArgs(settings_storage_layer_pack),
        pages: noArgs(settings_storage_layer_pages),
        data: noArgs(settings_storage_layer_data),
        other: noArgs(settings_storage_layer_other),
      },
      quotaWarning: noArgs(settings_storage_quota_warning),
      capNote: noArgs(settings_storage_cap_note),
      retentionNote: noArgs(settings_storage_retention_note),
      downloadsHeading: noArgs(settings_storage_downloads_heading),
      downloadsLink: noArgs(settings_storage_downloads_link),
      lastUsed: (when) => settings_storage_last_used({ when }, options),
      neverUsed: noArgs(settings_storage_never_used),
      inUse: noArgs(settings_storage_in_use),
      requiredGroup: noArgs(settings_storage_required_group),
      requiredNote: noArgs(settings_storage_required_note),
      scripts: {
        [QuranScript.Uthmani]: noArgs(settings_storage_script_uthmani),
        [QuranScript.SimpleClean]: noArgs(settings_storage_script_simple_clean),
        [QuranScript.IndoPak]: noArgs(settings_storage_script_indopak),
        [QuranScript.Tajweed]: noArgs(settings_storage_script_tajweed),
        [QuranScript.Translation]: noArgs(settings_storage_script_translation),
      },
      annotatedUthmani: noArgs(settings_storage_script_uthmani_annotated),
      stores: {
        opfs: noArgs(settings_storage_store_opfs),
        idb: noArgs(settings_storage_store_idb),
        memory: noArgs(settings_storage_store_memory),
      },
      remove: noArgs(settings_storage_remove),
      removeConfirmTitle: (name) => settings_storage_remove_confirm_title({ name }, options),
      removeConfirmAction: noArgs(settings_storage_remove_confirm_action),
      removeCancel: noArgs(settings_storage_remove_cancel),
      busyError: noArgs(settings_storage_busy_error),
      arabicError: noArgs(settings_storage_arabic_error),
      removeAll: noArgs(settings_storage_remove_all),
      removeAllConfirm: noArgs(settings_storage_remove_all_confirm),
      freed: (size) => settings_storage_freed({ size }, options),
      removed: (name) => settings_storage_removed({ name }, options),
      removedAll: noArgs(settings_storage_removed_all),
      clearPages: noArgs(settings_storage_clear_pages),
      clearPagesDone: noArgs(settings_storage_clear_pages_done),
      clearPagesUnavailable: noArgs(settings_storage_clear_pages_unavailable),
      persistHeading: noArgs(settings_storage_persist_heading),
      persistGranted: noArgs(settings_storage_persist_granted),
      persistDenied: noArgs(settings_storage_persist_denied),
      persistDeclined: noArgs(settings_storage_persist_declined),
      persistRequest: noArgs(settings_storage_persist_request),
      persistUnavailable: noArgs(settings_storage_persist_unavailable),
      empty: noArgs(settings_storage_empty),
      opfsAbsent: noArgs(settings_storage_opfs_absent),
      loading: noArgs(settings_storage_loading),
      error: noArgs(settings_storage_error),
      retry: noArgs(settings_storage_retry),
      estimateNote: noArgs(settings_storage_estimate_note),
      offlinePackNote: noArgs(settings_storage_offline_pack_note),
      offlinePack: {
        heading: noArgs(settings_storage_pack_heading),
        status: offlinePackStatus({
          active: (entries) => settings_storage_pack_status_active({ entries }, options),
          on: noArgs(settings_storage_pack_status_on),
          downloading: noArgs(settings_storage_pack_status_downloading),
          staging: noArgs(settings_storage_pack_status_staging),
          error: noArgs(settings_storage_pack_status_error),
          unavailable: noArgs(settings_storage_pack_status_unavailable),
          off: noArgs(settings_storage_pack_status_off),
        }),
        routes: (entries: number, size: string) =>
          settings_storage_pack_routes({ entries, size }, options),
        saved: (when: Date) =>
          settings_storage_pack_saved({ when: when.toLocaleDateString(locale) }, options),
        usage: (used: string) => settings_storage_pack_usage({ used }, options),
        toggleOn: noArgs(settings_storage_pack_toggle_on),
        toggleOff: noArgs(settings_storage_pack_toggle_off),
        busy: noArgs(settings_storage_pack_busy),
        retry: noArgs(settings_storage_pack_retry),
        barPreparing: noArgs(settings_storage_pack_bar_preparing),
        barReady: noArgs(settings_storage_pack_bar_ready),
      },
    },
    appearance: {
      intro: noArgs(settings_appearance_intro),
      language: noArgs(settings_language),
      floater: noArgs(settings_appearance_floater),
      floaterNote: noArgs(settings_appearance_floater_note),
      panel: {
        ...getReaderSettingsCopy(locale),
        appearanceLabel: noArgs(settings_section_appearance),
        paletteLabel: noArgs(settings_palette),
        appearanceNames: {
          light: noArgs(theme_light),
          dark: noArgs(theme_dark),
          system: noArgs(theme_system),
        },
        palettes: {
          sacred: {
            label: noArgs(settings_palette_sacred_label),
            note: noArgs(settings_palette_sacred_note),
          },
          ink: {
            label: noArgs(settings_palette_ink_label),
            note: noArgs(settings_palette_ink_note),
          },
          sepia: {
            label: noArgs(settings_palette_sepia_label),
            note: noArgs(settings_palette_sepia_note),
          },
          sapphire: {
            label: noArgs(settings_palette_sapphire_label),
            note: noArgs(settings_palette_sapphire_note),
          },
        },
      },
    },
    reading: {
      intro: noArgs(settings_reading_intro),
      arabicScript: noArgs(settings_reading_script),
      scriptNames: {
        uthmani: noArgs(settings_reading_script_uthmani),
        annotatedUthmani: noArgs(settings_reading_script_uthmani_annotated),
        simpleClean: noArgs(settings_reading_script_simple_clean),
        indopak: noArgs(settings_reading_script_indopak),
        tajweed: noArgs(settings_reading_script_tajweed),
      },
      scriptDisabledNote: noArgs(settings_reading_script_disabled_note),
      arabicFont: noArgs(settings_reading_arabic_font),
      fontNames: {
        amiri: noArgs(settings_reading_font_amiri),
        scheherazade: noArgs(settings_reading_font_scheherazade),
        notoNaskh: noArgs(settings_reading_font_noto),
        hafs: noArgs(settings_reading_font_hafs),
        tahaV1: noArgs(settings_reading_font_taha_v1),
        tahaV1Bold: noArgs(settings_reading_font_taha_v1_bold),
        digitalkhattIndopak: noArgs(settings_reading_font_digitalkhatt_indopak),
      },
      translationFont: noArgs(settings_reading_translation_font),
      fontFamilies: {
        sans: noArgs(settings_reading_font_sans),
        serif: noArgs(settings_reading_font_serif),
      },
      arabicSize: noArgs(reader_arabic_text_size),
      translationSize: noArgs(settings_reading_translation_size),
      preview: noArgs(settings_reading_preview),
      sample: noArgs(settings_reading_sample),
      sampleAlt: noArgs(settings_reading_sample_alt),
      mode: noArgs(reader_mode),
      modeNames: {
        verse: noArgs(reader_ayah_by_ayah),
        reading: noArgs(reader_reading),
      },
      resume: noArgs(settings_reading_resume),
      resumeNote: noArgs(settings_reading_resume_note),
      on: noArgs(reader_on),
      off: noArgs(reader_off),
    },
    app: {
      intro: noArgs(settings_app_intro),
      installed: noArgs(settings_app_installed),
      latest: noArgs(settings_app_latest),
      statusUpToDate: noArgs(settings_app_status_up_to_date),
      statusUpdateReady: noArgs(settings_app_status_update_ready),
      statusChecking: noArgs(settings_app_status_checking),
      statusUnknown: noArgs(settings_app_status_unknown),
      checkUpdates: noArgs(settings_app_check_updates),
      reloadUpdate: noArgs(settings_app_reload_update),
      install: noArgs(settings_app_install),
      installStandaloneNote: noArgs(settings_app_install_standalone_note),
      installBrowserNote: noArgs(settings_app_install_browser_note),
      versionNotControlling: noArgs(settings_app_version_not_controlling),
    },
    privacy: {
      intro: noArgs(settings_privacy_intro),
      analytics: noArgs(reader_analytics),
      analyticsStatus: noArgs(settings_privacy_analytics_status),
      analyticsNote: noArgs(settings_privacy_analytics_note),
      on: noArgs(reader_on),
      off: noArgs(reader_off),
      notifications: noArgs(reader_notifications),
      notificationsStatus: {
        unavailable: noArgs(reader_notifications_unavailable),
        checking: noArgs(reader_notifications_checking),
        browserUnsupported: noArgs(reader_notifications_browser_unsupported),
        blocked: noArgs(reader_notifications_blocked),
        error: noArgs(reader_notifications_error),
        on: noArgs(reader_notifications_on),
        offUpdates: noArgs(reader_notifications_off_updates),
        off: noArgs(reader_notifications_off),
      },
      syncNote: noArgs(settings_privacy_sync_note),
      signOut: noArgs(settings_privacy_sign_out),
      signOutError: noArgs(settings_privacy_sign_out_error),
      reminders: {
        heading: noArgs(settings_privacy_reminders),
        intro: noArgs(settings_privacy_reminders_intro),
        time: noArgs(settings_privacy_reminders_time),
        quiet: noArgs(settings_privacy_reminders_quiet),
        quietFrom: noArgs(settings_privacy_reminders_quiet_from),
        quietUntil: noArgs(settings_privacy_reminders_quiet_until),
        zone: (zone) => settings_privacy_reminders_zone({ zone }, options),
        signedOut: noArgs(settings_privacy_reminders_signed_out),
        needsPush: noArgs(settings_privacy_reminders_needs_push),
        invalid: noArgs(settings_privacy_reminders_invalid),
        error: noArgs(settings_privacy_reminders_error),
        loadError: noArgs(settings_privacy_reminders_load_error),
      },
    },
    account: {
      intro: noArgs(settings_account_intro),
      signedInHeading: noArgs(settings_account_signed_in_heading),
      signedInAs: (name) => settings_account_signed_in_as({ name }, options),
      signedOutNote: noArgs(settings_account_signed_out_note),
      signIn: noArgs(settings_account_sign_in),
      open: noArgs(settings_account_open),
      deviceNote: noArgs(settings_account_device_note),
    },
  };
}
