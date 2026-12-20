# Docs index

Single documentation tree for EasyQuran, organized into five layers:

- `contracts/` — owner-guarded shipped system contracts (`DOCS_OVERRIDE=1` required to edit)
- `ops/` — operational runbooks, moderation SOP, bulk-data limits, legal debt ledger
- `plans/` — active build plan sub-plans and human-only owner steps
- `research/` — reference research (`abuse-prevention/`, `mushaf-rendering-research.md`)
- `records/` — historical records and original owner intent (`my-plan-raw.md` is owner-guarded)

Cross-client wire and merge specifications live at repo root in `contracts/`.

## Contracts (`contracts/`)

| Doc | Covers |
| --- | --- |
| [quran-system.md](contracts/quran-system.md) | Quran data identity, delivery, SSR/SSG split, copy ownership, divergences from `my-plan-raw.md` |
| [search-system.md](contracts/search-system.md) | Search architecture, indexing, query semantics |
| [settings-system.md](contracts/settings-system.md) | Reader settings schema, persistence, defaults |
| [qurancom-mirror.md](contracts/qurancom-mirror.md) | Reference mirror contract and asset restrictions |
| [indopak.md](contracts/indopak.md) | IndoPak script rules and KFGQPC asset policy |

## Operations (`ops/`)

| Doc | Covers |
| --- | --- |
| [bulk-data.md](ops/bulk-data.md) | Offline pack paths, per-address limits, integrity rule |
| [incident-response.md](ops/incident-response.md) | Abuse reports, P0 alerts, CSAM triage, appeals, drill log |
| [legal-debt.md](ops/legal-debt.md) | Open legal/compliance triggers, erasure procedure, policy sentence ledger |
| [moderation-sop.md](ops/moderation-sop.md) | Account ban ladder, 7-step multi-account checklist, statement of reasons, appeal handling |

## Active plans (`plans/`)

| Plan | Covers |
| --- | --- |
| [rules.md](plans/rules.md) | Standing rules, closed decisions, what already shipped |
| [product.md](plans/product.md) | Remaining product features (blocked on licensed sources) |
| [native-shared.md](plans/native-shared.md) | Shared native app foundations (`native/` NSH 0.9.0 replaced separate Expo/GPUI plans) |
| [edge-cases.md](plans/edge-cases.md) | Edge-case ledger |
| [owner.md](plans/owner.md) | Human-only steps |

## Research (`research/`)

| Doc | Covers |
| --- | --- |
| [mushaf-rendering-research.md](research/mushaf-rendering-research.md) | Mushaf rendering research notes |
| `research/abuse-prevention/` | Abuse-prevention design and legal research cited by plans and SOPs |

## Records (`records/`)

| Doc | Covers |
| --- | --- |
| [design-system-v2.md](records/design-system-v2.md) | Prior design system record (superseded by `@hmziqrs/brand-*`) |
| [history.md](records/history.md) | Historical landed-control record |
| [my-plan-raw.md](records/my-plan-raw.md) | Original owner intent (owner-guarded, read-only) |

## How to work on `plans/`

1. Take the first item in **Build order** below whose `Blocked by` items are all gone from this index. Read it in full in its sub-plan. Skip blocked items and come back to them.
2. Build it and its tests. Follow `AGENTS.md`, [the rules](plans/rules.md), and the area docs it names.
3. Gates: `bun run check` and `bun run lint` from `web/` always. Tests only where `AGENTS.md`'s test policy asks (costly bugs); full suites (`bun run test`, `cargo test`, `cargo clippy`) run on mains power when asked, never on battery. `cargo fmt` for Rust changes.
4. Delete the finished item from its sub-plan and its row from this index in the same commit. One commit per item, on the current branch. Never push.
5. An item is done only when every [edge-case ledger](plans/edge-cases.md) row naming it has a test (costly-bug rows, per `AGENTS.md` test policy), or is marked manual and listed in O32. Copy those rows into the contract file the row names. Delete a row once all its items are finished.
6. Repeat until only blocked items remain.

`Blocked by` stops an item. `Owner` names a human step for real-world rollout: build anyway, keep the feature behind config or off until that step is done, and never wait for it. Owner steps live in [owner.md](plans/owner.md); the owner deletes each one when done. A `Blocked by` naming an `O<n>` clears the same way.

If reality differs from an item, trust the code, adjust, and note it in the commit message. New work found while building goes in as a new item at the right position, in its sub-plan and this index. Stop and ask only if an item would break a rule in `AGENTS.md`.

## Build order

### Product

| Item | Title | Blocked by |
| --- | --- | --- |
| [F19](plans/product.md#f19-recitation-audio-and-player) | Recitation audio and player | O22 |
| [F20](plans/product.md#f20-memorization-repeat-engine) | Memorization repeat engine | F19 |
| [F21](plans/product.md#f21-word-by-word) | Word-by-word | O23 |
| [F22](plans/product.md#f22-more-tafsir-sources) | More tafsir sources | O24 |

### Native foundations

| Item | Title | Blocked by |
| --- | --- | --- |
| [N1](plans/native-shared.md#n1-repo-layout-and-shared-client-core) | Repo layout and shared client core | S9 |
| [N2](plans/native-shared.md#n2-feature-scope-per-client) | Feature scope per client | - |
| [N3](plans/native-shared.md#n3-quran-data-on-native) | Quran data on native | N1 |
| [N4](plans/native-shared.md#n4-deep-links-and-association-files) | Deep links and association files | N2 |
| [N5](plans/native-shared.md#n5-analytics-crash-reporting-and-privacy-on-native) | Analytics, crash reporting and privacy on native | N2 |
