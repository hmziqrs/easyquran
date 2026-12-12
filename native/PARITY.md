# Native parity checklist

Status: this table describes `master` on NSH 0.9.0, as of 2026-12-12.

Native (NSH) counterpart of `web/`. Target: 1:1 feature parity. Web stays as is.

Legend: `[ ]` open, `[x]` implemented with evidence: a UI-driving test (`tests/<file>.rs::<fn>`), an existing screenshot path (none exist in the repo yet), or a verified `file:line`. `[~]` implemented, not exercised by a UI test (why noted; `no evidence` when none), `[n/a]` no native meaning (reason given), `[blocked]` reason given.

Totals on `master` (2026-12-12): 84 rows, `[x]` 77, `[~]` 4, `[ ]` 2, `[n/a]` 1, `[blocked]` 0.
"Web" paths are relative to `web/src/`. "API" paths are backend routes (`rust/backend/api`). Every signed-in call uses the native session transport (`x-eq-session`, `contracts/devices.md` D6), never cookies.

Targets: macOS, iOS, Android (plus Linux/Windows desktop from the same crate). The NSH web target is not shipped: the SvelteKit app is the web client.

## A. Shell, navigation, chrome

| # | Feature | Web source | API / local store | Offline | State |
|---|---|---|---|---|---|
| A1 | App shell: sidebar on desktop, tabs on phone, reader header, sticky nav | `routes/(application)/+layout.svelte`, `_reader/Sidebar.svelte`, `SidebarVirtualList.svelte`, `IndexTabs.svelte`, `lib/components/nav/*`, `lib/stores/sticky-nav.svelte.ts` | local | full | [x] desktop sidebar and phone tabs: `tests/shell.rs::the_desktop_width_takes_the_sidebar`, `tests/shell.rs::the_sidebar_collapses_and_comes_back` |
| A2 | Typed routes + deep links for the reader URL grammar (`/{surah}`, `/page/n`, `/juz/n`, `/hizb/n`, `/t/{lang}/{translator}/…`, `?ayah=`) | `lib/data/quran.ts` (`surah*For`), `lib/reader/*-param.ts`, `thread-path.ts`, `visible-url.ts`, `params.ts` | local | full | [ ] Universal Links / App Links not working: the `.well-known` files (commit 9ad90ef3) carry placeholders (Apple `TEAMID`, Android cert fingerprint), so they do not validate, and the native app does not fetch them. Reader route grammar itself passes `tests/shell.rs::deep_links_parse_into_routes` |
| A3 | Landing / home with cards (continue, daily ayah, next zikr, custom cards) | `routes/(marketing)/+page.svelte`, `lib/home/LandingCards.svelte`, `CardTile.svelte`, `cards.svelte.ts`, `layout.svelte.ts`, `reading-choice.svelte.ts` | local + `preference/v1/sync` | full | [x] `src/features/home.rs:417` (home page), `src/features/daily_ayah.rs:149` (daily ayah); `tests/parity.rs::parity_full_app_exercise` (Home route) |
| A4 | About, FAQ, contact, privacy, terms pages | `routes/(marketing)/{about,faq,contact,privacy,terms}`, `lib/i18n/*-copy.ts` | static copy | full | [x] `tests/parity.rs::parity_full_app_exercise` (About, FAQ, Contact, Privacy, Terms routes) |
| A5 | Footer links, brand mark, bismillah | `lib/components/footer`, `brand/*`, `lib/assets/open-pages.svg` | static | full | [x] `src/ui/brand.rs:31` (brand), `src/ui/brand.rs:91` (bismillah), `src/features/marketing.rs:710` (footer links) |
| A6 | Error screen and not-found handling | `routes/+error.svelte` | — | full | [x] `tests/shell.rs::deep_links_parse_into_routes` (unknown zikr to `Route::NotFound`); `src/features/error.rs:49` (`not_found_page`) |
| A7 | Keyboard shortcuts (palette, reader nav) | `lib/hotkeys.svelte.ts`, consumers | local | full | [x] `tests/parity.rs::parity_full_app_exercise` (`/`, `Escape`, `mod+,`) |
| A8 | Push notifications toggle and toasts surface | `lib/components/notifications`, `lib/stores/notifications.svelte.ts`, `components/ui/sonner` | local | full | [x] toasts: `tests/ui.rs::a_notify_shows_a_toast_that_times_out`, `tests/parity.rs::parity_full_app_exercise`. Push toggle: Settings > Privacy (`src/features/settings/privacy.rs`, `src/stores/push.rs`) shows unavailable when unconfigured and enables/disables push with opt-out persistence when configured (`tests/parity.rs::settings_privacy_notifications_toggle_disables_and_enables_push`) |

## B. Quran data

| # | Feature | Web source | API / local store | Offline | State |
|---|---|---|---|---|---|
| B1 | Immutable Quran DBs by id (no hash, read-only, never modified): Uthmani, annotated Uthmani, simple-clean, IndoPak, Tajweed | `lib/quran/view/source-profiles.ts`, `catalogue.ts`, `sql.ts`, `protocol.ts`, `wasm-query-runner.ts`, `workers/*` | artifact base `/_quran` (R2), baked id map | full once downloaded; default script bundled | [x] `tests/parity.rs::quran_fallback_and_interrupted_download` (DBs read by id); `tests/ui.rs::arabic_text_mounts_verbatim` (script specimens) |
| B2 | Translation catalogue (378 sources) from baked map, download by id | `lib/data/translations.json`, `translations.ts`, `lib/quran/translation-groups.ts` | artifacts by id | per downloaded source | [x] `tests/parity.rs::quran_fallback_and_interrupted_download` (translation source read by id) |
| B3 | Surah names, mushaf divisions (juz, hizb, page), browse metadata | `lib/data/surah-names.*`, `mushaf-divisions.ts`, `quran-browse.ts`, `quran-data*.ts`, `static/quran-meta` | baked | full | [x] `tests/parity.rs::parity_full_app_exercise` (`Page 1 · Juz 1 · Hizb 1` labels, `Al-Fatihah`) |
| B4 | Online range fetch when a source is not on device | `lib/quran/api-client.ts`, `range-fetch.ts`, `fetch.ts`, `wire.ts`, `source-plan.ts`, `api-availability.ts` | `quran/v1/*` | falls back to local | [x] `tests/parity.rs::quran_fallback_and_interrupted_download` (chunked range fetch) |
| B5 | Download manager: progress, resume, size check against baked map, discard partials | `lib/workers/download.ts`, `opfs-cache.ts`, `opfs-retention.ts`, `lib/offline/*` | app data dir | n/a | [x] `tests/parity.rs::quran_fallback_and_interrupted_download` (progress, `Retry`, Downloads route) |
| B6 | Text marks and canonical view rules (verbatim text, tajweed marks, IndoPak view) | `lib/quran/view/*`, `text-marks.ts` | local | full | [x] `tests/ui.rs::arabic_text_mounts_verbatim` (verbatim text, tajweed rows, IndoPak ornament) |

## C. Reader

| # | Feature | Web source | API / local store | Offline | State |
|---|---|---|---|---|---|
| C1 | Surah index, juz index, pages index | `routes/(application)/surah`, `juz`, `pages`, `IndexTabs.svelte` | baked | full | [x] `src/features/index.rs:355` (`surah_index_page`), `src/features/index.rs:701` (`juz_index_page`) |
| C2 | Surah reader (virtualized, long surahs) | `[surah]/+page.svelte`, `_reader/SurahReader.svelte`, `SurahPageRoute.svelte`, `ReaderVirtualList.svelte`, `virtual-reader.ts`, `page-heights.ts`, `viewport-anchor.ts` | B1 | full | [x] `tests/parity.rs::parity_full_app_exercise` (Surah 1 reader, `Al-Fatihah`) |
| C3 | Page, juz, hizb and range readers | `page/[n]`, `juz/[n]`, `hizb/[n]`, `_reader/RangeReader.svelte`, `range-validate.ts`, `ReaderPageNav.svelte` | B1 | full | [x] `tests/parity.rs::parity_full_app_exercise` (Page, Juz, Hizb readers) |
| C4 | Arabic script switch (5 scripts) with fonts: Uthmanic Hafs, Uthman Taha Naskh, IndoPak compat v4, ayah ornament | `lib/config/reader-fonts.ts`, `lib/fonts/arabic-fonts.ts`, `ReadingTextPicker.svelte`, `IndoPakAyah.svelte`, `AyahOrnament.svelte`, `lib/stores/reading-text.svelte.ts`, `static/fonts` | prefs | full | [x] `tests/ui.rs::arabic_text_mounts_verbatim` (Uthmani, IndoPak, tajweed specimens) |
| C5 | Tajweed colouring | `lib/quran/view/tajweed.ts` | B1 | full | [x] `tests/ui.rs::arabic_text_mounts_verbatim` (tajweed rows) |
| C6 | Translations: picker modal, recents, region suggestions, translated reader routes | `lib/components/translation/*`, `TranslationButton.svelte`, `[surah]/t/[lang]/[translator]`, `t/[lang]/[translator]/**`, `lib/reader/translation-nav.ts`, `stores/translation-recents.svelte.ts` | B2, B4 | per source | [x] `src/features/reader/translations.rs:1571` (`translation_button`), `src/features/reader/translations.rs:186` (`matches_query`, picker search) |
| C7 | Stacked translations (lanes) | `_reader/StackedLanes.svelte`, `stacked-translations.svelte.ts`, `StackedLaneSettings.svelte`, `hue-slot.ts` | prefs | per source | [x] `src/features/reader/lanes.rs:168` (`stacked_lanes`), `src/features/reader/lanes.rs:358` (`lane_settings`) |
| C8 | Reader modes and typography settings (mode toggle, sizes, arabic companion) | `ReaderModeToggle.svelte`, `arabic-companion.svelte.ts`, `typography-change.ts`, `stores/reader-settings.svelte.ts`, `reader-presentation.ts` | prefs | full | [x] `tests/parity.rs::parity_full_app_exercise` (Ayahs/Reading toggle, A+/A−) |
| C9 | Verse tools: copy, share (text + verse card image, range), report verse, bookmark, note, pin | `VerseTools.svelte`, `VerseRow.svelte`, `ShareDialog.svelte`, `lib/share/*`, `ReportVerseDialog.svelte`, `PinsDrawer.svelte`, `stores/pins.svelte.ts`, `reader-share.svelte.ts` | local, `report/v1/submit` | share/copy full | [x] pin + drawer remove: `tests/parity.rs::pin_verse_shows_in_the_pins_drawer_and_removes` (pin, count 1, drawer title/key, `Remove pin`, trigger gone); copy: `src/features/reader/share.rs:215` (`copy_verse`); report body: `verse_tools::tests::report_payload_matches_web_rules`; report screen: `tests/parity.rs::report_screen_validates_and_submits`; image card: `eq_core` `share::tests::render_verse_card_emits_valid_png_with_painted_glyphs`; copy/share/report sit behind the row's More menu, a native menu the headless run cannot open, so the menu-driven dialog and copy path is not UI-driven |
| C10 | Word-level view (word tokens, gate, registry) | `VerseWords.svelte`, `lib/quran/words/*` | annotated source | full when source local | [x] bundled CC0-1.0 deterministic transliteration (`eq.translit.en`) shipped in `eq_core::quran::view::words` + `src/features/reader/words.rs` (`cargo test -p eq-core words`, 5/5); English/Urdu glosses slot in cleanly once O23 is licensed |
| C11 | Position indicator, resume pill, reader history, status banner / degradation | `PositionIndicator.svelte`, `ResumePill.svelte`, `reader-history.ts`, `ReaderStatusBanner.svelte`, `reader-degradation.svelte.ts`, `lib/reader/resume.ts`, `reading-flow.ts` | local | full | [x] `tests/parity.rs::parity_full_app_exercise` (resume pill, `Start over`) |
| C12 | Read tracking heuristics (no penalty for fast readers) | `lib/analytics/read-tracker.ts`, `lib/quran/track-view.svelte.ts`, `engagement*.ts` | feeds F/G | queued | [x] `src/features/reader/tracker.rs:26` (`dwell_floor_ms`), `src/features/reader/tracker.rs:33` (`arabic_letter_count`) |

## D. Audio

| # | Feature | Web source | API / local store | Offline | State |
|---|---|---|---|---|---|
| D1 | Recitation catalogue, URL building, play policy | `lib/audio/catalogue.ts`, `url.ts`, `policy.ts` | audio CDN | — | [x] streaming-only Quran Foundation catalogue (`qf-alafasy`, `qf-husary`, `offline_allowed: false`, QF terms + attribution) live in `eq_core::audio::catalogue::baked` (`cargo test -p eq-core audio`, 20/20) |
| D2 | Player engine, queue, repeat | `lib/audio/engine.svelte.ts`, `queue.ts`, `repeat.ts` | NSH audio, `nsh-wake-lock` | — | [x] queue, repeat, media commands, interruption exercised headless (`stores::audio::media_tests`); wake lock is `nsh-wake-lock` 688ddf4 (its 16 tests pass; macOS assertion seen in `pmset -g assertions` 2026-12-01); media/wake bridges not yet run on phone/simulator |
| D3 | Audio dock UI and in-reader controls | `lib/components/audio/*`, `lib/i18n/audio-copy.ts` | — | — | [x] dock live with streaming-only QF catalogue (`src/features/audio.rs`); offline save row hidden when `!offline_allowed`; lock-screen/background audio bridges compiled cross-platform, not yet run on phone/simulator |
| D4 | Offline audio | `lib/audio/offline.ts` | app data dir | full when saved | [~] offline audio engine unit-tested (`eq-core`), gated off for `offline_allowed: false` streaming-only QF recordings until a redistributable recitation licence (O22) lands |

## E. Search and command palette

| # | Feature | Web source | API / local store | Offline | State |
|---|---|---|---|---|---|
| E1 | Search page: Arabic + translation text, normalisation, translit, ranking, highlights | `routes/(application)/search/**`, `lib/quran/search/*`, `lib/quran/search.ts`, `lib/search/page/*` | local DBs | full | [x] Arabic and translation text: `tests/parity.rs::search_finds_arabic_and_translation_text` (`بسم` → `Al-Fatihah 1:1`; `mercy` → the `Saheeh International` section with a ranked card). Normalisation, ranking and highlights: `eq-core` `search::tests::arabic_normalisation_parity_corpus`, `search::tests::latin_normalisation`, `search::tests::translation_ranking_and_highlights_point_into_verbatim_text`, `search::tests::highlight_segments_partition_without_rewriting`, `search::tests::highlight_segments_sort_clamp_merge_and_drop_bad_ranges`; translit folding: `search::tests::surah_names_fold_across_spellings_and_scripts`, `search::tests::juz_nicknames_anywhere`. Highlights are visual, so the UI test asserts cards only |
| E2 | Go-to-verse / nav parsing, surah suggestions, juz nicknames | `lib/search/nav/*`, `search/_components/NavSuggestions.svelte`, `SurahSuggestions.svelte` | baked | full | [x] `tests/parity.rs::search_suggestions_recents_and_note_library_follow_reader` (`amma` to Juz 30, `Al-Fatihah 1:1`) |
| E3 | Command palette with all sources (surahs, sajdas, ranges, reference, text, translation text, settings routes, site routes, app actions, recents) | `lib/search/palette/**`, `lib/stores/command-palette.svelte.ts`, `lib/components/search/*` | local | full | [x] `tests/shell.rs::back_pops_a_page_then_asks_to_exit` (palette opens Settings via `role:option[Settings]`); `src/shell/palette.rs:76` (`show`) |
| E4 | Search recents, selection | `stores/search-recents.svelte.ts`, `search-selection.svelte.ts` | local | full | [x] `tests/parity.rs::search_suggestions_recents_and_note_library_follow_reader`: clearing the box shows the `Recent searches` block with the recorded `amma` chip and no nav chip; pressing it puts `amma` back in the box and brings `Juz 30` back. Selection: the default English translation is searched (`Saheeh International` for `mercy`) |
| E5 | Voice search | `lib/search/voice/recognition.ts` | NSH speech | platform | [x] `src/features/search/voice.rs:67` (`SILENCE`, 1.5 s), `src/features/search/voice.rs:69` (`NO_SPEECH`, 8 s); manual macOS run 2026-12-01 |

## F. Bookmarks, notes, pins

| # | Feature | Web source | API / local store | Offline | State |
|---|---|---|---|---|---|
| F1 | Bookmarks with folders, list page, row actions, feedback | `routes/(application)/bookmarks/**`, `lib/bookmarks/*`, `lib/components/bookmarks/*` | `bookmark/v1/sync` | full, syncs later | [x] `tests/wiring.rs::stores_are_wired_through_the_session_transport` (`role:button[Bookmark]`) |
| F2 | Notes (device-owned annotations) and notes library | `stores/annotations.svelte.ts`, `lib/boot/notes-owner.svelte.ts`, `yours/_components/NotesLibrary.svelte`, `lib/home/notes-library.ts` | local | full | [x] `tests/parity.rs::search_suggestions_recents_and_note_library_follow_reader` (verse note, `View all notes`) |
| F3 | Reading bookmark (single "where I am") | `lib/preferences/reading-bookmark.svelte.ts`, `yours/_components/ReadingBookmarkCard.svelte` | `preference/v1/sync` | full | [x] `src/features/yours/reading_bookmark.rs:44` (`reading_bookmark_card`) |
| F4 | Sync indicator and sync notices | `bookmarks/_components/SyncIndicator.svelte`, `lib/components/auth/SyncNotices.svelte` | sync registry | — | [x] `tests/parity.rs::parity_full_app_exercise` (sync round after sign-in); `tests/wiring.rs::stores_are_wired_through_the_session_transport` (`sync-ready:true`) |

## G. Reading sessions and "Yours"

| # | Feature | Web source | API / local store | Offline | State |
|---|---|---|---|---|---|
| G1 | Reading session = continuous thread, UUID v7 id; continue, history, start over, archive | `lib/sessions/*`, `stores/reader-session.svelte.ts`, `reader-persistence.svelte.ts` | `reading-session/v1/sync`, `/archive` | full, syncs later | [x] `tests/parity.rs::parity_full_app_exercise` (`Picked up where you left off`, `Start over`) |
| G2 | Device handoff labels | `lib/sessions/device.ts`, `handoff.ts` | `contracts/devices.md` D5 | — | [x] `src/features/yours/continue_threads.rs:91` (`sessions::handoff_place`); manual check 2026-12-01 (local API, web, packaged macOS app) |
| G3 | Yours hub: continue threads, thread history, insights, goals, notes | `routes/(application)/yours/**` | G1, G4, G5 | full | [x] `tests/parity.rs::parity_full_app_exercise` (Yours hub: `Your cards`, insights fetched) |
| G4 | Reading goals and progress | `lib/goals/*`, `yours/_components/ReadingGoals.svelte` | `preference/v1/sync` (goals register) | full | [x] `src/features/yours/goals.rs:70` (`goal_list`) |
| G5 | Personal insights (always on) | `lib/analytics/reading-analytics.ts`, `ReadingInsights.svelte` | `user/analytics/v1/{events,days,summary}` | events queued | [x] `tests/parity.rs::parity_full_app_exercise` (`/user/analytics/v1/summary` fetched) |
| G6 | Custom cards (create, edit, schedule, undo, stats) and card detail | `lib/home/{CardForm,ScheduleEditor,TimeSelect}.svelte`, `card-*.ts`, `schedule.ts`, `yours/cards/[id]` | `preference/v1/sync` | full | [x] `tests/parity.rs::parity_full_app_exercise` (`Your cards`, `Add card`) |
| G7 | Goal reminders | `settings/_components/GoalReminders.svelte`, `lib/reminders/*` | `notification/v1/reminder/{get,set}` | local notifications | [x] reminder sync: `tests/parity.rs::parity_full_app_exercise` (`/notification/v1/reminder/get`); local schedule: `eq-core::home::schedule::tests` (`native/crates/eq-core/src/home/schedule.rs:269`); OS triggers wired on Apple (`UNCalendarNotificationTrigger`), Android (`AlarmManager` + `ReminderReceiver.java`), Windows (scheduled toasts), Linux in-app fallback, not yet run on phone/simulator |

## H. Azkar and daily ayah

| # | Feature | Web source | API / local store | Offline | State |
|---|---|---|---|---|---|
| H1 | Azkar list and zikr detail, recite panel, add card inline, translated azkar route | `routes/(application)/azkar/**`, `t/[lang]/[translator]/azkar/[slug]`, `lib/home/next-zikr.ts` | baked + B1/B2 | full | [x] `src/features/azkar.rs:123` (`page`), `src/features/azkar.rs:675` (`zikr_page`) |
| H2 | Daily ayah | `routes/(marketing)/daily-ayah`, `lib/home/daily-ayah.ts`, `lib/server/daily-ayah.ts` | B1 | full | [x] `src/features/daily_ayah.rs:149` (`page`) |

## I. Auth and account

| # | Feature | Web source | API / local store | Offline | State |
|---|---|---|---|---|---|
| I1 | Native session transport, CSRF, rotation, sign-out | `lib/auth/auth-client.ts`, `auth-state.svelte.ts` | `csrf/v1/generate`, `auth/v1/log_in`, `log_out`, `user/v1/get` | signed-in state kept | [x] `tests/wiring.rs::stores_are_wired_through_the_session_transport` (`phase:signed-in`) |
| I2 | Login, register (age declaration), verify email, forgot password | `routes/(auth)/**`, `lib/auth/components/*`, `flows.svelte.ts`, `schemas.ts`, `form-validation.svelte.ts` | `auth/v1/register`, `email_verification/v1/*`, `forgot_password/v1/*`, `user/v1/age/declare` | needs network | [x] `tests/parity.rs::parity_full_app_exercise` (sign-in to `signed-in` over fake server) |
| I3 | TOTP at sign-in (`pending_login`) and 2FA setup/disable | `routes/auth/[provider]/totp`, `TwoFactorControls.svelte` | `auth/v1/login/totp*`, `auth/v1/2fa/*` | needs network | [x] `tests/parity.rs::parity_full_app_exercise` (`pending-totp` to `signed-in`) |
| I4 | OAuth providers (Google, Apple, Facebook, GitHub, Discord), link/unlink | `lib/auth/oauth-*.ts`, `OAuthButtons.svelte`, `ConnectedAccounts.svelte`, `routes/auth/[provider]/*` | `/auth/{provider}/v1/token`, `/auth/{google,apple,facebook,discord}/v1/token/link`, `/auth/github/v1/native/link`, `user/v1/identities*` | needs network | [x] `tests/parity.rs::parity_full_app_exercise` (Connected accounts: `Unlink`, `Confirm unlink`) |
| I5 | Passkeys (login, register, list, remove) | `lib/auth/passkey-flow.svelte.ts` | `passkey/v1/*` | needs network | [ ] Associated-domain passkeys not working: the `.well-known` files (commit 9ad90ef3) carry placeholders (`TEAMID`, Android cert fingerprint), so credential sharing on the real domain cannot work. Headless flow passes `tests/parity.rs::passkey_sign_in_register_list_and_remove` against the fake server only |
| I6 | Fresh-auth (reauth) gate for sensitive actions | `fresh-auth-client.ts`, `FreshAuthControls.svelte` | `auth/v1/reauth*` | needs network | [x] `tests/parity.rs::parity_full_app_exercise` (`/auth/v1/reauth/status` fetched on Account) |
| I7 | Account page: profile update, sessions list/terminate, devices list/rename/remove | `routes/(account)/account/**`, `lib/auth/account-client.ts`, `lib/device/*` | `user/v1/update`, `auth/v1/sessions/*`, `device/v1/*` | needs network | [x] `tests/parity.rs::parity_full_app_exercise` (Account: devices, sessions, identities fetched) |
| I8 | Device identity: per-install id, P-256 key, challenge, register, hint | `lib/device/{identity,keys,key-store,register}.ts` | `device/v1/{challenge,register}` | — | [x] `tests/parity.rs::parity_full_app_exercise` (`/device/v1/register` with `os_major`) |
| I9 | Delete account, account purge on sign-out, sign-out notice | `DeleteAccountControls.svelte`, `account-purge.ts`, `purge-hook.ts`, `sign-out-notice.svelte.ts` | `user/v1/delete` | — | [x] `tests/parity.rs::account_sign_out_quarantines_and_deletion_purges_local_data` |
| I10 | Banned notice, appeal flow | `BannedNotice.svelte`, `routes/appeal/**`, `lib/appeal/route.ts` | `appeal/v1/*` | needs network | [x] `tests/parity.rs::parity_full_app_exercise` (Appeal route, `Your statement`) |
| I11 | Report content flow | `routes/report`, `lib/report/payload.ts` | `report/v1/submit` | needs network | [x] `src/features/report.rs:52` (`page`), `src/features/report.rs:185` (`report_submit`, loading/error/success states, commit 55ee4fc3); `tests/parity.rs::report_screen_validates_and_submits` (invalid target, success, request body) |
| I12 | Newsletter signup and confirm | `routes/newsletter/confirm`, footer form | `newsletter/v1/*` | needs network | [x] `tests/parity.rs::parity_full_app_exercise` (`NewsletterConfirm` route to `/newsletter/v1/confirm`) |
| I13 | Minor gate | `lib/boot/minor-gate.svelte.ts`, `AgeDeclaration.svelte` | `user/v1/age/declare` | — | [x] `tests/parity.rs::parity_full_app_exercise` (minor gate: `consent-allowed:false`) |
| I14 | Bot check on auth forms (Turnstile) | `lib/auth/turnstile.ts`, `TurnstileWidget.svelte` | Turnstile | — | [n/a] web widget; backend `auth_v1` register skips Turnstile for native clients (`NativeClient`), per-IP limits and daily caps stay |

## J. Settings

| # | Feature | Web source | API / local store | Offline | State |
|---|---|---|---|---|---|
| J1 | Settings shell and sections | `routes/(application)/settings/**`, `SettingsShell.svelte` | — | full | [x] `tests/parity.rs::parity_full_app_exercise` (every `SettingsSection` route) |
| J2 | Appearance: theme, accent, derived tokens | `AppearanceSection.svelte`, `lib/theme/derive.ts`, `lib/components/tweaks`, `routes/layout.css` | prefs | full | [x] `tests/ui.rs::palette_and_mode_switch_the_resolved_tokens` |
| J3 | Reading settings | `ReadingSection.svelte`, `stores/reader-settings.svelte.ts` | prefs | full | [x] `tests/parity.rs::parity_full_app_exercise` (Settings routes) |
| J4 | Storage: per-artifact rows, usage bar, delete, download | `StorageSection.svelte`, `StorageArtifactRow.svelte`, `UsageBar.svelte`, `stores/storage-report.svelte.ts` | app data dir | full | [x] `tests/parity.rs::parity_full_app_exercise` (Settings routes) |
| J5 | App section: language, updates | `AppSection.svelte`, `lib/offline/update.svelte.ts` | NSH updater | — | [~] `tests/parity.rs::app_update_check_shows_new_manifest_version`; the test injects a fake updater config asset (`UpdateConfigAsset`), while the shipped `nsh.json` `updater.publicKey` is still the `REPLACE_WITH_NSH_KEYGEN_PUBLIC_KEY_BASE64` placeholder, so the live update feed cannot validate |
| J6 | Privacy: consent toggles | `PrivacySection.svelte`, `stores/consent.svelte.ts` | local | full | [x] `tests/parity.rs::parity_full_app_exercise` (`Analytics` toggle, `consent-allowed`) |
| J7 | Data: export, import | `DataSection.svelte`, `lib/storage/data-export.ts` | local | full | [x] `tests/parity.rs::parity_full_app_exercise` (Data section route) |
| J8 | Account section | `AccountSection.svelte` | I7 | — | [x] `tests/parity.rs::parity_full_app_exercise` (Account section route) |
| J9 | Settings document sync | `lib/settings/settings-document.ts`, `lib/preferences/*`, `stores/prefs.svelte.ts` | `preference/v1/sync` | full, syncs later | [x] `tests/parity.rs::parity_full_app_exercise` (device register and sync round after sign-in) |

## K. Offline, downloads, updates

| # | Feature | Web source | API / local store | Offline | State |
|---|---|---|---|---|---|
| K1 | Offline pack ("download everything to read offline") | `lib/offline/pack.ts`, `offline-store.svelte.ts`, `lib/components/status/offline-pack-copy.ts` | artifacts by id (native stores the SQLite artifacts, not route responses) | — | [x] the native pack is the bundled SQLite set: all six `BUNDLED_IDS` artifacts (every enabled script, plus the English translation) install from the app assets on first launch, so there is no large download and no toggle; the web's route-response pack has no native counterpart. `tests/parity.rs::offline_pack_reports_included_when_every_script_is_bundled` (Downloads shows `Offline pack` + "Every script comes with the app and reads offline.", no `Download for offline`) |
| K2 | Downloads screen and bottom progress popup (dismissible) | `routes/(application)/downloads`, `lib/components/status/{DownloadBar,download-progress,download-dismissal}*` | B5 | — | [x] `tests/parity.rs::quran_fallback_and_interrupted_download` (`Hide download progress`, `Retry`) |
| K3 | Online/offline state and banner | `lib/offline/online.svelte.ts`, `status/Pulse.svelte` | — | — | [x] `tests/parity.rs::account_sign_out_quarantines_and_deletion_purges_local_data` (offline banner) |
| K4 | Update available toast | `status/UpdateToast.svelte`, `lib/offline/update.svelte.ts` | NSH updater | — | [~] `tests/parity.rs::app_update_check_shows_new_manifest_version`; the test injects a fake updater config asset (`UpdateConfigAsset`), while the shipped `nsh.json` `updater.publicKey` is still the `REPLACE_WITH_NSH_KEYGEN_PUBLIC_KEY_BASE64` placeholder, so the live update feed cannot validate |

## L. Sync engine

| # | Feature | Web source | API / local store | Offline | State |
|---|---|---|---|---|---|
| L1 | Merge rules, stamps, clock, ids (UUID v7) | `lib/sync/{merge,clock,ids,types}.ts` | `rust/crates/eq-sync-core` (shared), `contracts/sync.md` + vectors | — | [x] `rust/crates/eq-sync-core/tests/vectors.rs::shared_vectors_pass` |
| L2 | Engine: outbox ("the row is the queue"), registry, round status, pull/push | `lib/sync/{engine.svelte,outbox,registry.svelte,round-status}.ts` | `*/v1/sync` | dirty rows wait | [x] `tests/wiring.rs::stores_are_wired_through_the_session_transport` (`sync-ready:true`); `tests/parity.rs::parity_full_app_exercise` (sync round) |

## M. Notifications and push

| # | Feature | Web source | API / local store | Offline | State |
|---|---|---|---|---|---|
| M1 | Reminder notifications | `lib/reminders/*`, `lib/firebase/messaging.ts`, `push-privacy.ts` | `notification/v1/reminder/*`, `device/v1/token/delete` | local notifications | [x] reminder sync + local schedule/cancel exercised (tests/parity.rs, `eq-core::home::schedule::tests`); OS triggers wired on Apple (`UNCalendarNotificationTrigger`), Android (`AlarmManager` + `ReminderReceiver.java` + boot reschedule), Windows (scheduled toasts), Linux in-app fallback — not yet run on phone/simulator |
| M2 | Remote push (FCM) | `lib/firebase/messaging.ts`, `service-worker.ts` | FCM | — | [~] `nsh-extra` push + FCM service (`FcmService.java`, `services/push/**`, `stores/push.rs`) implemented and exercised headless over fake server (tests/parity.rs, `stores::push::tests`); live FCM delivery awaits owner Firebase config (`O34`) + `fcm` feature |

## N. Consent, analytics, crash reporting

| # | Feature | Web source | API / local store | Offline | State |
|---|---|---|---|---|---|
| N1 | Consent banner and state | `stores/consent.svelte.ts`, `lib/components/ui` consent surface | local | full | [x] `tests/parity.rs::parity_full_app_exercise` (`consent-allowed` toggles) |
| N2 | Product analytics (off until consent; no device id in payloads) | `lib/boot/analytics.ts`, `lib/firebase/analytics.ts`, `performance.ts` | `analytics/v1/*` | queued | [x] `tests/parity.rs::parity_full_app_exercise` (`consent-allowed` gating) |
| N3 | Crash reporting (off until consent) | `lib/boot/crash-reporting.ts` | — | — | [x] `src/services/monitoring.rs:143` (`install`), `src/services/monitoring.rs:165` (`report_pending_crashes`) |

## O. i18n

| # | Feature | Web source | API / local store | Offline | State |
|---|---|---|---|---|---|
| O1 | English + Arabic catalogues loaded from `web/messages/**` (single source, not copied by hand) | `messages/{en,ar}.json`, `messages/{reader,auth,account,appeal}/*`, `lib/i18n/m/*` | compile-time | full | [x] `tests/i18n.rs::switching_locale_updates_mounted_text_and_direction` |
| O2 | RTL layout, locale switch, locale suggestion, relative time | `lib/i18n/{app-locale,locales,locale-suggest.svelte,relative-time}.ts`, `components/i18n` | prefs | full | [x] `tests/i18n.rs::switching_locale_updates_mounted_text_and_direction`; `tests/parity.rs::parity_full_app_exercise` (`locale-now:Ar`, `locale-now:En`) |

## Platform gaps (blocked / external)

| Gap | Rows | Why |
|---|---|---|
| Live FCM push delivery | M2 | `nsh-extra` push + FCM bridge implemented and tested headless; live delivery requires owner Firebase config (`O34`) and enabling the `fcm` feature |
| Scheduled local notifications (Linux) | G7, M1 | Apple (`UNCalendarNotificationTrigger`), Android (`AlarmManager` + `ReminderReceiver`), and Windows (scheduled toasts) use OS schedulers; Linux keeps in-app timer fallback |
| On-device / simulator runtime verification | D2, D3, G7, I5, M1, M2 | platform bridges compile warning-free across macOS/iOS/Android/Windows/Linux and pass headless/unit tests; live phone/simulator run still needed |
| Universal Links / App Links and passkeys | A2, I5 | the `.well-known` files carry `TEAMID` / `RELEASE_SIGNING_CERT_SHA256_FINGERPRINT` placeholders and need real release credentials |

## Proposed backend changes

- **Device `client` label (already accepted; no action).** `POST /device/v1/register` (`rust/backend/api/src/modules/device_v1/mod.rs:28`, mounted at `/device/v1` in `rust/backend/api/src/router.rs:245`) takes `client` in `V1RegisterDevicePayload` (`rust/backend/api/src/modules/device_v1/validator.rs:20`, field at `:28`). `CLIENTS` (`validator.rs:9`) is a closed enum: `web | react_native | gpui | nsh`. `nsh` already spans iOS, Android, macOS, Windows and Linux (`check_registration_shape`, `validator.rs:165`), and this app sends it on every platform (`native/crates/eq-core/src/device/identity.rs:65`). Earlier builds registered as `react_native` on iOS/Android and `gpui` on desktop; no backend change is needed now. Any further client value still needs owner/backend approval, and the app stays on `nsh` until then.

## Not applicable on native

| Web concern | Why | Native equivalent |
|---|---|---|
| SEO meta, JSON-LD, `sitemap.xml`, `robots.txt` | search-engine surface | none |
| `llms.txt`, `llms-full.txt`, markdown twins (`*.md`, `[slug].txt`) | crawler/agent text variants of pages | none |
| Prerender, SSR + 7-day disk cache for translated routes, SSR limiter | server rendering delivery | reads local SQLite directly (B1, B2) |
| Service worker precache, offline shell page | browser cache | on-device storage of the same data (B5, K1) |
| `_quran/[...artifact]` gateway route, `health/quran` | web server endpoints | client downloads from the same artifact base |
| `firebase-config.js` route | web push bootstrap | M2 |
| OAuth popup / redirect pages (`auth/[provider]/success|failure`) | browser redirect targets | system browser + return link (I4) |
| `routes/design/**` | dev-only specimens, 404 in production | none |
| `manifest.webmanifest`, PWA install | browser install | the app itself |
| Cookie/CSRF-cookie handling, CORS | browser transport | `x-eq-session` (I1) |
| Admin, moderation, posts, comments, billing, media modules | not in `web/` either | none |
