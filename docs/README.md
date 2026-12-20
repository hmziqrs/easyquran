# Build plan

The master index. It holds the build order; the detail for each item lives in its sub-plan. One agent implements it top to bottom, one item at a time.

## Sub-plans

| Plan | Covers |
| --- | --- |
| [rules.md](plans/rules.md) | Standing rules, closed decisions, what already shipped. Applies to every item |
| [product.md](plans/product.md) | Product features and copy |
| [native-shared.md](plans/native-shared.md) | Shared app foundations: repo, feature matrix, Quran data, deep links, privacy |
| [edge-cases.md](plans/edge-cases.md) | Every known scenario and its required behaviour |
| [owner.md](plans/owner.md) | Human-only steps |

Research that items cite stays in `research/abuse-prevention/`.

## Scope

Web items come first, then the native app (`native/`). `contracts/` holds what all clients must obey and outlives the items that create it.

## How to work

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
