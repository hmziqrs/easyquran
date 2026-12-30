# Product and copy

[Back to index](../README.md)

Product features, then the copy truth pass.

## Product

#### F19. Recitation audio and player

Build: Engine, queue, mini and full player, speed, media session, retry, offline limits and reader entry points are built and dark (`web/src/lib/audio/`). Left: add the licensed source to `web/src/lib/audio/catalogue.ts`, its CSP entries (listed in that file), and attribution text.
Files: `web/src/lib/audio/catalogue.ts`, CSP config
Done when: continuous surah playback survives navigation and backgrounding; failures recover.
Blocked by: a recitation licence and source from the owner

#### F20. Memorization repeat engine

Build: Built and dark (`web/src/lib/audio/repeat.ts`). Turns on with F19. Left: run it against a real recording.
Files: none expected
Done when: a 3-verse range repeats the set count with the delay and stops cleanly.
Blocked by: F19

#### F21. Word-by-word

Build: Quran.com word-by-word in 8 languages works in development and is off in production (`productionEnabled: false` in `web/src/lib/quran/words/meaning-sources.ts`). Left: clear the licence, put the built `db/quran/words/*.sqlite` where the production build reads them (not on R2 before the licence is cleared), then turn a source on. Meanings are not precached for offline use. Hindi, Turkish and Tamil are incomplete at the source.
Files: `web/src/lib/quran/words/`, `web/vite-plugin-words.ts`, `scripts/quran/mirror-words.ts`, `scripts/quran/build-words.ts`
Done when: the licence is recorded and an enabled source ships in a production build.
Blocked by: a licensed word and token source from the owner

#### F22. More tafsir sources

Build: Source switching, credit, missing-verse note and offline rules already work. Left: add each licensed tafsir as a new immutable database id in the baked map and the tafsir allow-list. Footnotes and citation links need a data field the sources must supply.
Files: `web/src/lib/data/translations.json`, tafsir allow-list
Done when: each new source is credited and missing verses show a clear state.
Blocked by: licensed tafsir sources from the owner
