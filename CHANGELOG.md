# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Changed

- Aligned root repository files (`AGENTS.md`, `CLAUDE.md`, `bunfig.toml`, `README.md`, `CHANGELOG.md`) with the `~/brand` standard.
- Moved `docker-compose.yml` and `docker-compose.local.yml` into `deploy/` and removed root `.dockerignore` and `.nvmrc`.
- Switched root `quran:*` scripts from `tsx` to `bun` and added delegating `lint`, `fmt`, `fmt:check`, `brand:check`, `doctor`, and `check` scripts.
- Moved `nsh-native-ux` to `.agents/skills/nsh-native-ux` and symlinked `.claude/skills/nsh-native-ux` to it.
- Moved `web/scripts/visual/contrast.ts` to `web/src/routes/__tests__/contrast.ts` and `web/src/routes/design/qurancom/compare.ts` to `scripts/quran/qurancom-compare.ts`.

### Removed

- Removed `experiments/`, `web/src/routes/design/`, `web/static/qurancom/`, `web/scripts/visual/`, `web/scripts/sync-anti-slop.ts`, `.claude/workflows/`, `.zcodeignore`, `skills-lock.json`, and obsolete starter/deploy leftovers.
- Removed stale skills (`guide`, `recommend`, `install-anti-slop`) and finished/obsolete plans in `docs/plans/`.
