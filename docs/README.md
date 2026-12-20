# Docs index

Single documentation tree for EasyQuran, organized into four layers:

- `contracts/` — owner-guarded shipped system contracts (`DOCS_OVERRIDE=1` required to edit)
- `ops/` — public operational specs (`bulk-data.md`)
- `plans/` — remaining product features waiting on licensed sources (`product.md`)
- `records/` — original owner intent (`my-plan-raw.md` is owner-guarded)

Cross-client wire and merge specifications live at repo root in `contracts/`.
Native app (NSH) rules and parity live in `native/AGENTS.md` and `native/PARITY.md`.

## Contracts (`contracts/`)

| Doc | Covers |
| --- | --- |
| [quran-system.md](contracts/quran-system.md) | Quran data identity, delivery, SSR/SSG split, copy ownership, divergences from `my-plan-raw.md` |

## Operations (`ops/`)

| Doc | Covers |
| --- | --- |
| [bulk-data.md](ops/bulk-data.md) | Offline pack paths, per-address limits, integrity rule |

## Plans (`plans/`)

| Plan | Covers |
| --- | --- |
| [product.md](plans/product.md) | Dark product features waiting on licensed sources (`F19`–`F22`) |

## Records (`records/`)

| Doc | Covers |
| --- | --- |
| [my-plan-raw.md](records/my-plan-raw.md) | Original owner intent (owner-guarded, read-only) |
