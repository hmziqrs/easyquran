# native/AGENTS.md

EasyQuran native app on Native Shell (NSH 0.9.0 in the app crate, 0.10.1 in `ext/eq-native` and the CLI), Rust mode. One crate graph for macOS, iOS, Android (Linux/Windows from the same code). Counterpart of `web/` at 1:1 feature parity; the checklist is [PARITY.md](PARITY.md). The monorepo's root `AGENTS.md` hard rules bind here too.

## Before any work

Load skills `caveman`, `nsh`, `nsh-design-guides`, `nsh-native-ux` (where present). Read the nsh skill's `references/rust.md`, the "Rules for coding agents" section of `references/coding-guides.md`, and the design guide sections named by the design skill. Never invent an NSH API: look it up in the resolved crate source (`cargo metadata --format-version 1` gives the paths) before writing it.

## Hard rules

- Never edit `web/`, `docs/contracts/`, `docs/records/my-plan-raw.md`, `db/`, `rust/` or the repo-root files. Read them freely. A needed backend change is reported as a proposal, not made.
- Quran databases are immutable: opened read-only, identified by **id**, never hashed (no SHA-256 over Quran data anywhere), never modified, never versioned. Text goes verbatim from database to screen: no trimming, no normalising.
- Do not invent features `web/` lacks; do not drop ones it has. Mirror the web behaviour named in PARITY.md.
- No nested ternaries / no nested `if … else` expressions used as a ternary chain: use a named function with early returns or a `match`.
- No raw colours (`rgb(`, hex) outside `themes/` and `src/ui/tokens.rs`. Screens import controls from `src/ui` only, never `nsh_base` directly.
- User-facing strings come from the web catalogues through `eq_core::i18n` (`stores::locale::tr`). No hard-coded English in screens.
- Session value (`x-eq-session`), CSRF token and device key never appear in logs, traces, analytics or error reports.
- Subagents do not commit, branch, stash or reset. The lead commits.
- Other agents build on this Mac. Never `killall`, never kill a process you did not start, never erase simulators.

## Native UX rules

Each rule below shipped a bug once when it was broken. Follow them alongside the `nsh` and `nsh-design-guides` skills.

### Lists: virtualize by default

- Anything that can grow (surahs, juz, pages, bookmarks, history, notes, search results, recents, catalogue, sessions, cards) is a `list` (`nsh_core::prelude::list`), never `scroll()` + `each()`/`children` over a `Vec`.
- Page content above or below the list goes in the list's `.header(...)` / `.footer(...)`, not in an outer `scroll()` (one scroll owner per screen).
- Rows keep no state: no `signal`/`effect` created in a row. A row reads its data through `computed(move || data.with(|d| d.get(at.index())))`.
- Give `estimated_item_size` = the real row height (fixed-height rows), and make the row's content fit that height (padding + lines + gaps).
- `scroll()` + `each()` only for small, bounded content (a settings section, a 5-chip row).
- Why: Home and Pages built all 114/604 rows eagerly and scrolled with lag.

### Phones get platform controls, not drawn desktop ones

- Menus: `ui::popups::action_menu` / `action_icon_menu` with `Action`s (`.destructive()`, `.checked()`, `Action::submenu`). iPhone: native `UIMenu`; Android: system list dialog; desktop: drawn menu.
- Never use `dropdown_menu` / `icon_menu` / `select_field` on a phone: the drawn popover lands as a one-row strip under the tab bar.
- Confirmations and renames on phones: `nsh_base::alert_dialog()` (with `.input(...)` for a name), not a drawn dialog card.
- Why: the folder ⋯ menu shipped as a broken "Rename" strip on iPhone.

### Segmented controls switch state, never routes

- A segmented control (Surahs / Juz / Pages, Mushaf / Revelation) sets a local `signal` and swaps content in place under the same title.
- Routes are for what Back should undo. `nav::replace_top` at stack depth 0 pushes (falls back to `open`): never use it to emulate in-place swaps.
- Pattern: a parent component owns `signal(Tab)` and renders `dynamic(match tab.get() { ... })`; children reach it via context.
- Why: tapping "Pages" pushed a whole new "Pages" screen.

### Shortcuts must parse on every OS

- `mod` = Cmd on macOS and Ctrl everywhere else. Never combine `ctrl` with `mod` (Ctrl twice on Android/Windows/Linux). Pick per OS in a helper (`shell::chrome::sidebar_key()`).
- A rejected keystroke fails the whole root: the app shows a blank screen.
- Why: `ctrl+mod+s` blanked the Android app.

### Text fields: the keyboard must go away

- Every screen with a text field: its scroll sets `.keyboard_dismiss_mode(KeyboardDismissMode::Interactive)` and a tap on the page background calls `dismiss_keyboard()` (`.on_press(|| dismiss_keyboard())` on the scroll and the page body; controls take their own presses first). A drag on the list dismisses it too.
- Why: the Search keyboard could not be closed.

### Layout on phones

- Primary segmented controls span the content width (equal segments). Counts and secondary labels go in a section header, not floating beside the control.
- One header row: back, title (+ small subtitle), trailing actions. No second toolbar row stacked under the nav bar. Status notices are compact and dismissible, not full-width banners above content.

### Async work outlives the view that starts it

- `spawn`, `set_timeout` and store jobs belong to `Owner::current()`; disposing that owner cancels them before their first poll. A press that hides its own subtree (a toast's Undo, a pill, a menu row, a sheet, a `nav::pop`) and then starts async work silently loses it.
- `SyncStore::run/write` already run jobs under the app root; only `then` follows the caller (skipped once it is disposed or re-ran). Callbacks that must still run (Undo offers, global loading flags, timers, alerts) go under `Owner::detached().run(..)` and touch only globals or `try_set`.
- Hide the UI inside the callback, not before the call.
- Why: "Start over" and Undo did nothing; bulk remove and history clear dropped their writes.

### Done means seen on the devices

- `cargo check` is not verification. After a UI change, tap through the changed screen in every state on: the iOS simulator (`nsh package --target ios-simulator` + install), the Android phone (wireless adb, currently `192.168.100.130:5555`; never the emulator; CI APK from the `latest` release), and macOS.
- Also run `cargo check --target aarch64-apple-ios-sim` (iOS-only code paths sit behind `cfg(target_os = "ios")`).

## Layout

```
native/
  Cargo.toml            workspace: app crate (root) + crates/eq-core
  nsh.json              app manifest, capabilities
  nsh.lock              the nshm `nsh.json` `dependencies` pins (nsh-extra)
  themes/theme.json     semantic tokens (palettes, light/dark)
  assets/               fonts, icons
  crates/eq-core/       pure Rust domain logic. No nsh-* dependency. cargo-testable without an engine
    src/i18n/           catalogue baked at build time from web/messages/**
    src/quran/          catalogue (baked from web data), read-only SQLite, divisions, names, view rules, words, search
    src/routes.rs       reader URL grammar (deep links, share links)
    src/net.rs          Transport trait, request/response types (lead-owned)
    src/kv.rs           KeyValue + SecretStore traits, MemoryKv (lead-owned)
    src/clock.rs        Clock trait, SystemClock, ManualClock (lead-owned)
    src/api/            session transport (x-eq-session), CSRF, endpoints, wire types
    src/device/         install id, P-256 device key, register
    src/sync/           ids (UUID v7), clock, registers on eq-sync-core, outbox, engine
    src/store/          local app database (rusqlite): rows per register, kv
    src/audio/ src/search/ src/reading/ src/home/ src/settings/   feature logic with no UI
  src/                  the NSH app crate
    lib.rs main.rs      root, native module (lead-owned)
    app/                providers: stores made once, context
    shell/              routes, nav stack, sidebar/tabs, palette host, shortcuts
    ui/                 app-styled wrappers over nsh_base, tokens.rs token accessors, Arabic text
    services/           NSH-backed impls of eq-core traits: fetch transport, storage, files, audio, notifications; http/auth/analytics/monitoring seams
    stores/             Copy stores of signals over eq-core state
    features/<area>.rs  screens, one module per area (a big area becomes a directory); page fn signatures are the shell's mounting contract
    foundation/ state/ platform/   starter foundation: errors, config, logging, capabilities, event bus, tasks, diagnostics, locale
  tests/                headless UI tests (nsh-testing)
```

Domain logic goes in `crates/eq-core` (plain types, injected transport and storage, `cargo test -p eq-core`). The app crate holds signals, screens and NSH service impls only.

## Gates

`cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p eq-core`, `cargo test` for headless UI tests touched, `nsh check` and `nsh test` (CLI 0.10.1, as CI runs them). On battery (`pmset -g batt`): fmt + debug check only. Tests follow the root policy: write them where a bug is costly (sync merge, session transport, device keys, Quran text guards, route grammar), not for copy or layout.

## Facts that bite

- A component body runs once; pass closures/signals to setters for anything that changes.
- The desktop app shows only what is inside `window()` (`src/lib.rs`), and `nsh.json` must grant `"windows"`; a window's handle is `current_window()`, read while rendering, and the app ends with `quit()`.
- `Signal::update` needs `T: Clone` and always notifies.
- `blocking`/`background` closures cannot capture signals: return a value, write it in `spawn`.
- SQLite and file I/O are blocking: run through `blocking(..)`, never on the engine thread.
- Device registration: the backend's `client` is a closed enum (`web | react_native | gpui | nsh`), and this app sends `nsh` on every platform (`eq_core::device::client_label`; see PARITY.md "Proposed backend changes").
