# EasyQuran web

SvelteKit 3 + Svelte 5 (runes). TS strict. Tailwind v4. `@hmziqrs/brand-*` 0.7.1. Firebase. Vite + Vitest + `bun fmt` + `bun lint` + `bun check`. `adapter-bun`: Arabic reader routes stay prerendered; translation routes render on demand and use bounded 7-day disk-TTL HTML caching (see `docs/contracts/quran-system.md`). Build and serve both run on Bun: `bun run build` shells out to `bun run --bun vite build` (adapter-bun's `adapt()` calls `Bun.build`) and `bun start` is `bun server.ts`, so builds need bun ≥ 1.5 on PATH even from Node shells.

## Run

Fresh clone: provision the Quran DBs first with `just quran-fetch` (public R2 base; `just quran-fetch all`
also pulls every translation sqlite); `db/` is gitignored and starts empty.

Repo root (`just` picks DB source):

    just web-dev local     # dev, SQLite served at /_quran from the gitignored db/quran/
    just web-dev prod      # dev, same-origin gateway to R2
    just web-build prod    # SvelteKit 3 build under bun (adapter-bun) + Arabic prerender output
    just docker-up local   # Bun web + Axum API, localhost:8080 / :8888

`PUBLIC_ENV` = `local|prod`. Selects DB origin only. It comes from the shell or `web/.env`; without either, `bun run dev` uses local and `bun run build` uses prod. Docker always uses prod.
Local development serves SQLite from the gitignored `db/quran/` at `/_quran`; production uses the same URL
space as an allowlisted streaming gateway to R2, so OPFS downloads never depend on cross-origin bucket CORS.

In `web/`:

    bun run dev | build | preview
    bun start       # bun server.ts: production build + static/dynamic header policy
    bun run check   # svelte-check + worker tsconfig
    bun run lint | fmt:check | test   # bun lint | bun fmt | vitest
    bun run brand:check               # hmziq-brand design system & comment checks
    bun run icons:generate            # regenerate favicon, app, Apple, pinned-tab, badge and logo exports

Deps from repo root (bun workspace, `bun.lock`).

Brand artwork lives in `src/lib/assets/open-pages.svg`. `bun run icons:generate` renders
committed exports under `static/` from this master.
Maskable app icons keep artwork inside the safe circle; Apple icons have an opaque square
background for the OS to mask. Notification badges use white artwork on transparency.
OAuth upload PNGs live under `static/icons/oauth/`: GitHub (512px), Google (120px),
and Discord (1024px), with opaque cobalt backgrounds and padding for circular crops.

## Layout

    src/
    ├─ app.html              # data-theme/accent + no-FOUC inline script
    ├─ service-worker.ts     # root SW: cache + FCM push
    ├─ routes/
    │  ├─ layout.css         # design system: @theme + token values
    │  ├─ +layout.svelte     # global: css, JSON-LD, prefs, analytics boot
    │  ├─ (marketing)/       # public, indexable, prerendered
    │  ├─ (application)/     # product UI, noindex; Arabic prerendered (surah, page, juz, hizb; scheme A: unprefixed en, /ar ar), translated routes SSR + disk-TTL (see `docs/contracts/quran-system.md` Part 5, divergence #1)
    │  ├─ sitemap-index.xml/ sitemap-0.xml/ sitemap.xml/ llms.txt/ llms-full.txt/
    │  ├─ [slug=marketingText].md/ [slug].txt/  # marketing text variants (matcher-split from the reader twins)
    │  └─ (application)/[surah=surahSlug].md/   # reader text variants (114 baked slugs)
    └─ lib/
       ├─ config/site.ts     # site identity, themes, QURAN config
       ├─ quran/             # canonical view, offline engine, worker client, search
       ├─ firebase/ boot/ stores/
       └─ components/        # @hmziqrs/brand-svelte + layout/text/nav/footer/seo/status

## Rules

- `lib/config/site-structure.ts` drives nav/sitemap/llms/Seo. Add page -> `MARKETING_ROUTES` + `MARKETING_PAGES` there, `MARKETING_PUBLICATIONS` in `lib/i18n/marketing.ts`, copy in `lib/i18n/base-english-copy.ts`.
- tokens live in `@hmziqrs/brand-*` + `layout.css`; check components with `bunx hmziq-brand find "<need>"` and `bunx hmziq-brand show <Name>`.
- no FOUC: `app.html` inline script applies theme pre-paint.
- Firebase config hardcoded `lib/firebase/index.ts` (public by design). Push native in SW, no gstatic `importScripts`.
- Image CI (`.github/workflows/images.yml`): builds both images on arm64;
  master publication triggers Dokploy redeployment. PRs cannot publish images.
  The `gate-web-*` and `gate-rust` jobs run check, lint, tests and dependency audits, and publish
  needs all of them.
- Sidebar lists virtualized (`@tanstack/svelte-virtual`); only visible rows render.
