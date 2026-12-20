# EasyQuran

Quran reading, translation, tafsir, and multi-device sync across web, API, and native clients.

## Layout

- `web/` — SvelteKit frontend on Bun + Vite + Oxlint + Oxfmt + `@hmziqrs/brand-svelte`
- `rust/backend/api/` — Rust API server (`ruxlog`), migrations, and sync engine
- `native/` — Native client app (`nsh` + `eq-core`)
- `contracts/` — Shared client contracts
- `scripts/` — Quran data and font tooling
- `deploy/` — Dockerfiles, compose files, and Quran DB fetch script
- `docs/` — Active build plan index and remaining sub-plans
- `documentation/` — Human-owned permanent records (read-only for agents)

Quran SQLite databases are immutable and live in R2 (`easyquran`). They are provisioned into the gitignored `db/` directory out of band.

## Prerequisites

- [Bun](https://bun.sh) (`>= 1.4.0`)
- Rust toolchain (for `rust/` and `native/crates/`)
- `just` (optional, for the task recipes in `justfile`)

## Common commands

```sh
bun install
bun run lint
bun run fmt:check
bun run brand:check
bun run check
bun run doctor
```

Root scripts delegate web checks to `web/`. See `web/README.md`, `rust/backend/api/README.md`, `native/README.md`, and `deploy/README.md` for area-specific commands.
