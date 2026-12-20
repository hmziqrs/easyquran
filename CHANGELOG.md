# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Changed

- Added `@hmziqrs/brand-core/og` per-page prerendered OG images (`/og.png` and `/og/[...slug].png` across marketing, index, and all 114 surah routes) and removed stale `web/static/og.png`.
- Aligned root repository files (`AGENTS.md`, `CLAUDE.md`, `bunfig.toml`, `README.md`, `CHANGELOG.md`) with the `~/brand` standard.
- Moved `docker-compose.yml` and `docker-compose.local.yml` into `deploy/` and removed root `.dockerignore` and `.nvmrc`.
- Switched root `quran:*` scripts from `tsx` to `bun` and added delegating `lint`, `fmt`, `fmt:check`, `brand:check`, `doctor`, and `check` scripts.
- Moved `nsh-native-ux` to `.agents/skills/nsh-native-ux` and symlinked `.claude/skills/nsh-native-ux` to it.
- Moved `web/scripts/visual/contrast.ts` to `web/src/routes/__tests__/contrast.ts` and `web/src/routes/design/qurancom/compare.ts` to `scripts/quran/qurancom-compare.ts`.
- Merged `documentation/` and `deploy/*.md` SOPs into a unified `docs/` tree (`contracts/`, `ops/`, `plans/`, `research/`, `records/`) and retargeted the pre-commit owner guard to `docs/contracts/` and `docs/records/my-plan-raw.md`.
- Migrated Rust dependency security checks to `cargo-deny` (`rust/deny.toml`) and updated owner step O36.

### Removed

- Removed `experiments/`, `web/src/routes/design/`, `web/static/qurancom/`, `web/scripts/visual/`, `web/scripts/sync-anti-slop.ts`, `.claude/workflows/`, `.zcodeignore`, `skills-lock.json`, and obsolete starter/deploy leftovers.
- Removed stale skills (`guide`, `recommend`, `install-anti-slop`) and finished/obsolete plans in `docs/plans/`.
- Removed dead scripts, unused fonts, `documentation/README.md`, and `documentation/ux-audit-playbook.md`.
