# Changelog

Every release of EasyQuran, newest first. The changelog page renders this file with `changelogPage` from `@hmziqrs/brand-core/changelog`.

It follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and [Semantic Versioning](https://semver.org/). Collect upcoming changes under `## [Unreleased]`. The native app has its own file, `native/CHANGELOG.md`.

## [Unreleased]

## [1.2.8] - 2026-12-30

_A lighter home page_

### Changed

- The home page preloads less JavaScript. Your saved cards load only when you have some, and the appearance panel loads when you first open it.

## [1.2.7] - 2026-12-30

_Private pages stay out of search engines_

### Changed

- Every page uses `@hmziqrs/brand-*` 0.7.1.
- Search engines no longer index the search, settings, bookmarks, downloads and Yours pages.

### Fixed

- Pages that do not exist no longer point to a Markdown version.

## [1.2.6] - 2026-12-30

_Labels for the card editor_

### Changed

- The home page background picture loads before other images.

### Fixed

- The icon buttons in the card and schedule editors show their name on hover and focus.
- Screen readers find one main area on reader pages instead of two.
- The Markdown version of the home page leaves out the background's button labels.

## [1.2.5] - 2026-12-30

_Stricter verse references_

### Fixed

- A saved pin with an impossible surah or verse number is ignored.

## [1.2.4] - 2026-12-30

_Arabic pages and faster icons_

### Changed

- Search engines no longer index the sign-in, sign-up and account pages.
- Browsers keep the site icons for a day instead of checking them on every visit.

### Fixed

- On Arabic surah pages, the line under the surah name and the "Skip to content" link are in Arabic.
- Arabic addresses for pages that exist only in English, such as `/ar/about`, return a "Not found" error.
- On phones, the "Page not found" heading no longer touches the header.

## [1.2.3] - 2026-12-30

_Sign-up and Arabic fixes_

### Changed

- Every page uses `@hmziqrs/brand-*` 0.7.0.

### Fixed

- The verification box on the sign-up page loads when you open that page directly.
- On the Arabic home page, the English translations read from left to right.
- The home page no longer shows a "Static preset preview" label in browsers that cannot draw the live background.

## [1.2.2] - 2026-12-25

_A steadier header_

### Changed

- The name in the header and footer sparkles when you point at it, and the large footer name fills with blue caustic glass too.

### Fixed

- The header and its blurred background stay in place together when you scroll past the top or bottom of a page.
- Pointing at the large footer name no longer shows a text cursor.
- Screen readers say the name in the footer once.

## [1.2.1] - 2026-12-25

_A better search panel_

### Changed

- The search panel is wider, sits in the middle of the screen and shows more results at once, on frosted glass.
- Voice search is a microphone button next to the search field.
- Search, Settings and the site pages are one list in the search panel, each with its own icon.
- The name in the header and footer fills with blue caustic glass when you point at it.

### Fixed

- The voice button and close button in the search panel can be reached with the keyboard.
- Results no longer jump down while the Quran text is being searched.
- In Arabic, the search field has an Arabic hint and surah numbers sit on the correct side.

## [1.2.0] - 2026-12-25

_Translation notes and a better translation picker_

### Added

- Translator footnotes for 139 translations. Tap the small number in a verse to read the note.
- A "With notes" filter in the translation picker and on the search page.
- A credit for the transliteration on the About page.

### Changed

- On phones, the translation picker shows each selected translation on its own row, with larger buttons and Back and Done at the bottom.
- App updates follow the version in this changelog.
- New search, account and menu icons in the header.
- The word popover no longer lists the source and licence.
- The sitemap is now a sitemap index.

### Fixed

- Raw tags no longer show inside translations, copied verses or search results.
- The reader keeps your place when you change translations or the text size.
- Labels in the word popover sit on the correct side in English.
- Arrows in the translation picker and azkar pages point the right way in Arabic.

## [1.1.1] - 2026-12-24

_Sidebar fix_

### Fixed

- The reader sidebar opens over the page with its full list again on tablets and desktops. It was opening empty, behind the header.

## [1.1.0] - 2026-12-24

_A new home page, more azkar, and safer sync_

### Added

- A full-screen home page with dark blue caustic glass, in light and dark mode.
- A Sunnah azkar section with search, filters by time and category, and counters that remember where you stopped.
- A DMCA page that explains how to request the removal of a source.
- A share image for every main page and all 114 surahs.
- This changelog, linked from the footer with the current version.

### Changed

- Redesigned azkar and FAQ pages.
- The translation picker marks recent translations with a tag instead of listing them twice.
- One consistent look for the reader, settings, bookmarks, Yours and downloads pages, on `@hmziqrs/brand-*` 0.5.3.
- Images are built in CI and pulled by Dokploy from `deploy/docker-compose.yml`.

### Removed

- The reader position indicator.

### Fixed

- Sync keeps deleted bookmarks and notes deleted, and no longer treats a newer edit as an old one.
- Preferences sync only to the account that is signed in.
- Arabic pages and the surah, juz and page lists work offline.
- Data exports include account data.
- Account emails keep arriving while a newsletter is being sent.
- Links between Arabic azkar pages.

### Security

- Password reset codes allow a limited number of guesses.
- Updated `ammonia`, `maxminddb`, `es-toolkit` and `semver` to versions without known vulnerabilities.

## [1.0.0] - 2026-12-13

_First tagged release_

### Added

- Read the Quran by surah, juz, hizb or page, in several Arabic scripts, with translations.
- Search across surahs, verses and translations.
- Bookmarks, notes and reading history, kept on your device or synced to an account.
- Offline reading, with downloads for scripts and translations.
- Recitation audio, and word-by-word transliteration.
- English and Arabic interfaces.
