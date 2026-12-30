# EasyQuran

Quran reading, translation, tafsir, and multi-device sync across web, API, and native clients. Free and without ads at [easyquran.fyi](https://easyquran.fyi).

## Layout

- `web/`: SvelteKit frontend, run and built on Bun
- `rust/backend/api/`: Rust API server (`ruxlog`), migrations, and sync engine
- `native/`: Native client app (`nsh` + `eq-core`)
- `contracts/`: Wire and merge contracts
- `scripts/`: Quran data and font tooling
- `deploy/`: Dockerfiles, compose files, and provisioning/smoke scripts
- `docs/`: Contracts, operations, plans and records

Quran SQLite databases are immutable and live in R2 (`easyquran`). They are provisioned into the gitignored `db/` directory out of band.

## Prerequisites

- [Bun](https://bun.sh) 1.5 or newer
- Rust toolchain (for `rust/` and `native/crates/`)
- [just](https://just.systems), for the task recipes in `justfile`

## Quick start

```sh
bun install
just quran-fetch
just web-dev local
```

`just quran-fetch` downloads the Arabic databases into `db/`; `just quran-fetch all` adds every translation. The site runs at `http://localhost:5173`. Run `just api-dev` for the API.

## Common commands

```sh
bun run lint
bun run fmt:check
bun run brand:check
bun run check
bun run test
bun run build
```

Root scripts delegate web checks to `web/`. See `web/README.md`, `rust/backend/api/README.md`, `native/README.md`, and `deploy/README.md` for area-specific commands.

## License

The API in `rust/backend/api/` is under the [MIT License](rust/backend/api/LICENSE). The rest of the repository has no license yet. Quran data and fonts keep their own licenses.
