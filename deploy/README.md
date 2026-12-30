# EasyQuran — deploy

Two images — **web** (SvelteKit adapter-bun: Arabic SSG + translation SSR) + **api** (Rust/Axum) — that
sit behind your **external Traefik** reverse proxy. No Traefik config lives here;
the containers carry the labels your proxy auto-discovers.

Both containers have health checks. Web `/health/quran` reports readiness only;
API `/quran/health/ready` reports readiness, verse/surah counts, and auth
provider readiness booleans — pool and cache internals stay off the public body.

```
easyquran.fyi → [external Traefik] → web:8080   (Host)
                                  → api:8888    (Host + PathPrefix /api, stripped)
```

## Images are packaging-only — built in CI or on a dev machine, never in the deploy

Both Dockerfiles are **packaging-only**: they compile nothing and install no toolchain.
Everything is built outside the deploy and COPYed in. The API image also installs
`ca-certificates`, `curl` and `jq` from Debian.

**Primary publisher + deploy trigger: CI** (`.github/workflows/images.yml`). On every master push and `v*`
tag (PRs build without pushing) it builds both images natively on `ubuntu-26.04-arm`
runners — no zig, no qemu anywhere: web = `deploy/fetch-quran-db.sh` + `bun run --filter web
build` (PUBLIC_ENV=prod, bun 1.5), api = `cargo build --release --locked
-p ruxlog --features vendored-openssl --target aarch64-unknown-linux-gnu`. It pushes
`ghcr.io/hmziqrs/easyquran-{web,api}` tagged `latest` + short sha (plus `v*` on tags). After both images from a master push publish, CI calls Dokploy's
redeploy API; Dokploy pulls `:latest` during that redeploy (see `Deploying with
Dokploy` → step 3).

The `images.yml` jobs run on Ubuntu 26.04. Before publishing, CI loads the API image and runs
its runtime linker against `ruxlog` to verify compatibility with Debian trixie.

**Manual fallback: a dev machine** (Apple Silicon → arm64 Ubuntu server, so same arch, no
qemu), for when CI can't ship it:

```bash
just images v1.2.0     # host build + both images (tags: v1.2.0 and latest)
just push   v1.2.0     # push to $REGISTRY (default ghcr.io/hmziqrs)
```

Fallback needs `zig` + `cargo-zigbuild` (`brew install zig`, `cargo install
cargo-zigbuild`), `rustup target add aarch64-unknown-linux-gnu`, and a one-time
`docker login ghcr.io` with a PAT carrying `write:packages`.

Why: the old `Dockerfile.web` re-installed the JS toolchain, needed CA certs added
to `node:24-slim`, and re-ran the sqlite prerender inside the image on every build. That step
failed repeatedly and opaquely (a bare `Exit status 1` with no error text). It is gone.

What the fallback recipes do — the same steps CI runs on the runner:

| recipe           | host step (dev-machine fallback)                                                     | image step                                |
| ---------------- | ------------------------------------------------------------------------------------ | ----------------------------------------- |
| `just image-web` | `bun run --filter web build` (PUBLIC_ENV=prod)                                       | COPY `web/build` + `web/server.ts` (~10s) |
| `just image-api` | `cargo zigbuild --target aarch64-unknown-linux-gnu.2.36 --features vendored-openssl` | COPY the one binary                       |

`vendored-openssl` is required on **both** build paths: the runtime image
(`debian:trixie-slim`) installs no libssl, so the binary must not link one dynamically. On
the dev-machine cross-build it additionally works around pkg-config being unable to resolve
a target libssl (`webauthn-rs` pulls `openssl-sys` unconditionally). A plain host `cargo
build`/`cargo run` for local dev is unaffected. `.2.36` pins the glibc floor (Debian 12 /
Ubuntu 22.10+).

Registry coordinates are `${REGISTRY:-ghcr.io/hmziqrs}/easyquran-{web,api}:${VERSION:-latest}`,
as `docker-compose.yml` resolves them. The justfile reads `REGISTRY` the same way and takes the
version as an argument (default `dev`). If the packages are private,
the server needs `docker login ghcr.io` too (or a Dokploy registry entry) — otherwise `up`
fails on pull.

## Files

- `Dockerfile.web` / `Dockerfile.api` — the two images, each paired with its own
  `Dockerfile.<name>.dockerignore` so BuildKit ships only `web/build` / `rust/target/…`
  and runtime assets.
- `Dockerfile.web` runs the adapter-bun server **on the bun runtime**
  (`oven/bun:1.5.0-slim`). The SvelteKit build also runs under bun — on the host/CI now:
  adapter-bun calls `Bun.build` during `adapt()`, and bun 1.5+ implements `node:sqlite`,
  so the Arabic prerender reads the sqlite corpus under bun too. `web/server.ts` is a
  custom `Bun.serve` entry over the adapter's emitted hand-off (`build/adapter-bun.js`:
  the kit server + the build-time asset table) — see "Web delivery contract" below for
  why the stock `bun ./build` entry is not used. Its persistent `web_quran_cache` volume
  stores only translated-page HTML (7-day TTL, 256 MiB LRU budget).
- `docker-compose.yml` — web + api + Traefik labels, on the external proxy network.
  `env_file` reads `../.env` (repo root, local runs) or `.env` beside the compose file
  (where Dokploy writes its Environment tab); whichever exists is used.
- `fetch-quran-db.sh` (`just quran-fetch [arabic|catalogue|all]`) — the dev/CI provisioner:
  fills gitignored `db/` from the public R2 base with read-only HTTPS GETs, no credentials,
  keys taken from the baked maps. `arabic` is what the web build's prerender needs; `all`
  adds every translation sqlite (what `cargo test` reads); `catalogue` is offline and writes
  only the generated runtime catalogue (the web sha-guard test's input). Publishing uses the
  single tracked root publisher, `scripts/quran/upload.ts`, through `just upload-sqlite`.
  The local runtime catalogue is generated from the tracked map, never downloaded as mutable
  authority.
- `provision-quran.sh` — the server-side counterpart, baked into the api image and run by
  the compose `quran-init` one-shot service: fills the `quran_data` volume from the public
  R2 base. File list comes from the baked `web/src/lib/data/translations.json` manifest
  (read with jq — the deploy host has no node/python3/checkout); the same manifest generates
  the runtime catalogue. All four Arabic source databases are provisioned, plus the annotated Uthmani one when it is published. Idempotent per file
  (present + non-empty is skipped), so every redeploy re-runs it in seconds and picks up
  newly published translations only.
- `../web/scripts/assert-headers.sh` — asserts the HTTP delivery contract
  against a running origin; run it before shipping (see checklist).
- `../.env.example` — config (copy to `../.env`).

## First deploy (on the VPS)

```bash
git clone <repo> /opt/easyquran && cd /opt/easyquran
cp .env.example .env
$EDITOR .env                 # DOMAIN, COOKIE_KEY, FIELD_ENC_KEY, INTERNAL_QURAN_API_TOKEN, INGRESS_EDGE_MARKER, ALLOWED_ORIGINS
# Proxy topology defaults to stock Dokploy (PROXY_NETWORK/HTTPS_ENTRYPOINT/ACME_RESOLVER
# in docker-compose.yml) — override in .env only if your Traefik is non-stock.
docker login ghcr.io          # only if the packages are private
docker compose --env-file .env -f deploy/docker-compose.yml up -d
```

The server builds nothing — it pulls the images CI pushed (`pull_policy: always`). The Quran
corpus self-provisions on first boot: the one-shot `quran-init` service fills the
`quran_data` volume (~130 MB, credential-free GETs from the public R2 base); every later
redeploy re-runs it in seconds and fetches only newly published files. Verify the public
Quran route: `curl https://easyquran.fyi/api/quran/health/ready` → `{"ready":true,…}`.
`/healthz` is deliberately **not** on the public router — reach it from the
Docker network (`curl http://api:8888/healthz`) or the in-container healthcheck.

## Deploying with Dokploy

Dokploy never builds: the Compose application only **pulls** the registry images
(`pull_policy: always`) that CI (`.github/workflows/images.yml`) pushes on every
master push/tag — `ghcr.io/hmziqrs/easyquran-{web,api}`. One-time setup:

### 0. Prerequisites

- A Dokploy instance with its stock Traefik — the compose defaults already match
  (`PROXY_NETWORK=dokploy-network`, `HTTPS_ENTRYPOINT=websecure`,
  `ACME_RESOLVER=letsencrypt`). Override in the env tab only if you customized
  Traefik. The common Dokploy 404 gotcha is containers not on `dokploy-network`;
  the compose attaches them, so you're covered.
- ghcr packages readable from the server: either make both packages **public**
  (GitHub → package → settings), or add a Dokploy registry entry (Settings →
  Registries, ghcr.io, a PAT with `read:packages`).

### 1. Nothing to provision on the host

The Quran corpus self-provisions: on first deploy the one-shot `quran-init` service
(same api image, `user: 0:0`, entrypoint `/app/provision-quran.sh`) fills the named
`quran_data` volume from the public R2 base — Arabic corpus + every translation sqlite,
~130 MB, credential-free GETs, idempotent per file. The api
`depends_on: service_completed_successfully`, so it never boots on an empty corpus, and
every redeploy re-runs quran-init in seconds to pick up newly published translations.

`QURAN_DB_DIR` is an optional escape hatch: leave it unset to use the volume; set it to
an **absolute host path** to bind-mount a host directory instead (quran-init then fills
that path — a relative or name-like value is read as a volume name, not a path).

### 2. Create the Compose application

1. Dokploy → project → new **Docker Compose** app pointing at this repo,
   branch `master` (private repo: connect Dokploy's GitHub provider first).
2. Compose path: `deploy/docker-compose.yml`. Keep **Create Env File** on: Dokploy
   writes the Environment tab to `deploy/.env`, beside the compose file.
3. Environment tab: the 6 required vars from `.env.example` (`DOMAIN`,
   `COOKIE_KEY`, `FIELD_ENC_KEY`, `INTERNAL_QURAN_API_TOKEN`, `INGRESS_EDGE_MARKER`,
   `ALLOWED_ORIGINS` — literal CSV, no `${DOMAIN}` expansion).
   Web-auth URL variables all derive from `DOMAIN` — compose sets
   `FRONTEND_URL=https://${DOMAIN}` and the API derives OAuth callback URIs,
   allowed redirect origins and the WebAuthn RP id/origin from it. Only the
   provider client id/secret pairs + mail transport vars need adding.
4. **Don't** set a domain in the Dokploy UI — the `traefik.*` labels already
   define the routing (Host + `/api` PathPrefix + stripPrefix). Prefer the UI
   anyway? Delete the labels and configure domains there: web → `easyquran.fyi`,
   api → `easyquran.fyi` with path `/api`.

### 3. Wire auto-redeploy (push-based from GitHub Actions)

No Dokploy Schedule Job. A successful master run builds both images, publishes
both `:latest` tags, then calls `POST /api/compose.deploy`. Dokploy's
`pull_policy: always` fetches those tags during redeploy.

1. Settings → Profile → API/CLI → **Generate Token**.
2. Get Compose ID from app URL (`/service/compose/<id>`).
3. GitHub → Settings → Environments → create **production** (recommended:
   required reviewers), then add secrets:

   | secret               | value                                                              |
   | -------------------- | ------------------------------------------------------------------ |
   | `DOKPLOY_API_URL`    | reachable Dokploy API base, e.g. `https://dokploy.example.com/api` |
   | `DOKPLOY_API_KEY`    | token from step 1                                                  |
   | `DOKPLOY_COMPOSE_ID` | Compose ID from step 2                                             |

   GitHub-hosted runner needs network access to this URL. If Dokploy is
   private-only, use a tightly restricted proxy/VPN gateway or self-hosted
   runner with private-network access.

4. Push harmless master commit. **deploy** runs only after **publish** succeeds;
   approve production if environment protection requires it.

Deployment failure remains visible in Actions; retry deploy after fixing
connectivity or Dokploy. VPS performs no image polling.

### 4. First deploy + verify

Before deploying the authentication hardening:

- Set `TURNSTILE_SECRET_KEY` and matching `PUBLIC_TURNSTILE_SITE_KEY`; allow the
  production hostname in Cloudflare Turnstile. Missing API secret makes production
  password registration return 503. OAuth login remains available.
- Keep `COOKIE_SECURE=true` and configure `TRUSTED_PROXY_CIDRS` for actual ingress
  peers. Production rejects insecure cookies or an empty trusted-proxy list. Compose
  supplies private-network defaults; narrow them to the actual proxy network where
  possible. Restrict origin ingress so clients cannot impersonate trusted forwarding
  headers; confirm effective Cloudflare quotas and WAF rules in the console.
- Apply application migration `m000011_device_token_ownership` through the normal
  API migration path. It revokes tokens formerly shared between accounts, consolidates
  same-account duplicates and enforces unique token ownership. Affected browsers must
  enable notifications again. Existing Quran databases remain untouched.
- `PASSWORD_WORK_CONCURRENCY` defaults to 2 and accepts 1–32. Set it against container
  CPU/memory capacity; password and backup-code operations return 429 when full.
- Deploy web and API together. OAuth linking now uses CSRF-protected POST; device
  registration includes an expected account ID. Older clients fail closed. Security
  changes require one five-minute, single-use authentication confirmation. Sessions
  carrying in-memory proof must reach the same API process; a restart safely requires
  confirmation again.

Use an owned test account to verify password/OAuth/passkey login, enrolled MFA,
email change, factor/provider/passkey changes, logout/account switch and recovery
retry after 429. Check secure session cookies, CSP, private cache responses and
origin restrictions on the deployed service. Cloudflare 403 responses during the
audit prevented verification of those live controls.

Deploy from the Dokploy UI, wait for both services to report healthy, then:

```bash
curl https://easyquran.fyi/api/quran/health/ready   # → {"ready":true,…}
```

Ongoing: every master push → CI builds both images (`:latest` + `:sha`), pushes
them, then triggers Dokploy. Tag pushes ship `v*` tags but do not redeploy the
`:latest` stack. Pin `VERSION=v1.0.0` in the env tab to freeze on a release.

**Trust model.** A merged master push is a deploy: after CI publishes both
`latest` images it tells Dokploy to redeploy. Everything under `deploy/` is
production configuration — review changes with prod eyes. The write side is deliberately narrow: CI's registry writes
happen only in a `publish` job that never runs for `pull_request` events, so a
PR can build and validate but can never move `latest` (a same-repo collaborator
PR included — it executes its own copy of the workflow); fork PRs skip
the image jobs and run only the gate jobs.

The web image runs the adapter-bun server on bun. `hooks.server.ts` owns
translated-page disk caching and dynamic response headers; `server.ts` applies
the same `Cache-Control`/`X-Robots-Tag`/CSP-script-hash contract to the static
layer. Traefik's compression middleware handles dynamic SSR while the static
layer serves precompressed Arabic output and immutable assets.

### Web delivery contract under adapter-bun (divergences from the stock adapter)

adapter-bun registers client assets and prerendered pages as **native
`Bun.serve` routes** with no interception point, so the §6.1 per-response header
contract (boot-scanned CSP script hashes on prerendered HTML, the security set,
Cache-Control tiers, `.md` Accept negotiation, Vary rules) cannot ride on the
stock `bun ./build` entry. `web/server.ts` is therefore a custom `Bun.serve`
entry that imports the adapter's emitted hand-off (`build/adapter-bun.js`) and:

- serves the same build-time asset table itself from the fetch layer — the
  ETag / `If-None-Match` / brotli-gzip negotiation semantics are a port of
  `@sveltejs/adapter-bun`'s `routes-util.js` (blake2b256 build-time hashes,
  304s, per-variant ETags, immutable headers for `/_app/immutable/`);
- adds a bounded on-disk fallback under `build/client` for artifacts written
  after the adapter froze its table (the offline pack + manifest, `postbuild`)
  — same freshness/encoding semantics, path-contained, dotfiles excluded;
- serves `GET/HEAD /_app/env.js` itself, before the static table — kit 3
  compiles `import { env } from "/_app/env.js"` into the built service worker
  when dynamic public vars are declared, and that module is a runtime value,
  never a build artifact. The body is built per request from `process.env`
  (unset reads as `""`) for exactly the five dynamic public vars declared in
  `web/src/env.ts` (`PUBLIC_API_BASE_URL`, `PUBLIC_QURAN_API_BASE`,
  `PUBLIC_ENV`, `PUBLIC_FCM_VAPID_KEY`, `PUBLIC_TURNSTILE_SITE_KEY` — mirrored as
  `DYNAMIC_PUBLIC_ENV_VARS` in `web/server.ts`, machine-enforced by
  `server-headers.test.ts`), answered `application/javascript` +
  `cache-control: no-cache` so no cache can pin a previous deploy's env.
  kit's own handler does answer this URL too (from the `env` passed to
  `Server.init`) but ships only an etag with no cache-control — the custom
  entry pre-empts it to own the caching. The service worker imports the
  module: if the URL ever 404s, SW registration dies;
- derives the public origin from `PROTOCOL_HEADER`/`HOST_HEADER`/`PORT_HEADER`
  (replacing adapter-node's `ORIGIN` env — compose sets `x-forwarded-proto`
  and relies on Traefik preserving Host), and supports `ADDRESS_HEADER` +
  `XFF_DEPTH` for `getClientAddress()`;
- keeps the graceful-shutdown drain + `sveltekit:shutdown` emit.

Deliberate divergences from the stock entry: static assets are served from the
fetch layer rather than native routes (the price of the header contract — same
table, same semantics, one JS hop more), and HEAD static responses carry the
full header set with an empty body.

## Release

Dokploy no longer builds anything. Images ship either from CI
(`.github/workflows/images.yml`) or by hand from a dev machine:

```bash
just push v1.0.0                  # host build → both images → registry
git tag v1.0.0 && git push origin v1.0.0
```

then redeploy in Dokploy (or, on the box, `docker compose --env-file .env -f deploy/docker-compose.yml pull`, then the
same command with `up -d`). Set
`VERSION=v1.0.0` in the environment to pin a release.

### Header checklist (before each release)

Run against the running web origin to confirm the delivery contract holds:

```bash
just docker-up local          # builds both images on the host, then `compose up`
web/scripts/assert-headers.sh http://localhost:8080
# same thing via the wired script: cd web && bun run assert:headers http://localhost:8080
```

A second argument, the API origin, adds the client identity checks. They need an API that runs with
`IP_SOURCE=CfConnectingIp`; the local compose file uses `ConnectInfo`, so leave it out there.

It verifies: `/_app/immutable/*` and allowlisted `/_quran/*` artifacts are `immutable`; `_app/version.json`, HTML
pages, and `__data.json` are `no-cache`; `*.md`/`*.txt` carry `X-Robots-Tag`;
brotli/gzip is offered; translated SSR goes cold → warm through the disk cache;
an unknown URL returns the branded 404; and
the offline pack + manifest are served correctly. Exits non-zero on any hard failure.

## API URL resolution

All four used to be env vars. With web+api co-located on one Docker network they
collapse: the internal base is a hardcoded invariant, the public bases derive
from `DOMAIN`, and the unused `INTERNAL_API_BASE_URL` is deleted.

| Surface       | Where set                            | Value                                                                                                               |
| ------------- | ------------------------------------ | ------------------------------------------------------------------------------------------------------------------- |
| Browser       | `PUBLIC_API_BASE_URL` in compose     | `https://${DOMAIN}/api` (runtime `$env/dynamic/public`, derived from `DOMAIN`)                                      |
| Browser Quran | `PUBLIC_QURAN_API_BASE` in compose   | `https://${DOMAIN}/api/quran` (runtime, derived)                                                                    |
| Browser FCM   | `PUBLIC_FCM_VAPID_KEY` in compose    | Firebase console → Cloud Messaging → WebPush certificate key (runtime; empty = notifications show "not configured") |
| SSR Quran     | `INTERNAL_QURAN_API_BASE` in compose | `http://api:8888/quran` (co-located invariant, literal)                                                             |

`PUBLIC_*` are read at runtime via `$env/dynamic/public` (not build-baked), so
they live in the web container's `environment:`, not in build args.

## Ingress identity contract (W2)

External rate limiting keys on the **verified Cloudflare client identity**, not
on the proxy's TCP address. Three isolated, non-escalating identities:

| Identity                   | How resolved                                                                                                                  | Bucket                           | Limiter                                                                |
| -------------------------- | ----------------------------------------------------------------------------------------------------------------------------- | -------------------------------- | ---------------------------------------------------------------------- |
| External client            | `CF-Connecting-IP` header (parsed `IpAddr`)                                                                                   | `ratelimit:{ip}:…`               | content ceiling (600/min) — the only one that can enter W3a escalation |
| Trusted internal SSR (Bun) | server-only `X-EasyQuran-Internal-Token`, constant-time match                                                                 | `ratelimit:internal-webssr:…`    | `QURAN_INTERNAL_REQUESTS_PER_MINUTE` (default 600)                     |
| Public readiness           | TCP peer address (`ConnectInfo`)                                                                                              | `ratelimit:{peer}:quran-health`  | `QURAN_HEALTH_REQUESTS_PER_MINUTE` (default 120)                       |
| Docker health (`/healthz`) | exempt from identity, route blocker, and all limiters; **not on the public host router** (Docker-network / in-container only) | —                                | —                                                                      |

`IP_SOURCE` is hardcoded to `CfConnectingIp` in `docker-compose.yml` (exact PascalCase; `connect-info`
and `cf-connecting-ip` are invalid). The api refuses to boot in production with
`IP_SOURCE=ConnectInfo` — behind Cloudflare→Traefik that would collapse every
caller into one proxy-IP bucket. Production boot also fails closed on a missing
`INTERNAL_QURAN_API_TOKEN` or a non-positive internal/health limit.

### Edge marker and peer gate

A forged `CF-Connecting-IP` must never choose a rate-limit bucket, so production
requires proof that a request crossed the edge, in this order:

1. `x-eq-ingress-marker` must equal `INGRESS_EDGE_MARKER` (constant-time). Missing
   or wrong: 400.
2. The TCP peer must sit inside `TRUSTED_PROXY_CIDRS`. Outside: 400. The internal
   SSR token passes this same peer gate, and SSR needs no marker because it stays
   on the Docker network.
3. Duplicate `CF-Connecting-IP` headers: 400.
4. The verified value overwrites `CF-Connecting-IP`; `X-Forwarded-For`, `X-Real-IP`,
   `True-Client-IP`, `Forwarded` and the marker are removed before any handler runs.

Boot refuses unless `INGRESS_TRUST_MODE` is `cloudflare_tunnel` or
`authenticated_origin_pull`, the marker is at least 32 bytes, not a placeholder and
shared with no other secret, `IP_SOURCE` is exactly `CfConnectingIp`, and
`TRUSTED_PROXY_CIDRS` holds no `0.0.0.0/0` or `::/0`.

Path: Cloudflare, then `cloudflared` tunnel (or per-zone Authenticated Origin Pulls),
then Traefik, then the api. Add a Cloudflare Transform Rule that sets
`x-eq-ingress-marker` to the marker value on every origin request, and verify the
origin answers nothing except through the edge. Web-tier limiters must read the
marker-gated `CF-Connecting-IP`; never set `ADDRESS_HEADER=x-forwarded-for`.

`ingress_marker_missing_total`, `ingress_marker_mismatch_total` and
`untrusted_proxy_peer_total` should stay at zero. Any other value means traffic is
reaching the origin around the edge.

### Generate the internal token

```bash
# Per deployment. Server-only — NEVER under a PUBLIC_ var, never in a response or log.
openssl rand -hex 32   # → INTERNAL_QURAN_API_TOKEN in .env
```

Compose interpolates it into both containers: the api compares it
constant-time in its identity gate; the web (Bun) container reads it from private
runtime env and sends it only to `INTERNAL_QURAN_API_BASE` on
`X-EasyQuran-Internal-Token` (`web/src/lib/server/quran-translation-page.ts`).

### Restrict origin ingress to Cloudflare ranges (required before production)

`CfConnectingIp` **trusts** the header. The api cannot tell a forged
`CF-Connecting-IP` from Cloudflare's own — only the network path can. Before
this configuration reaches production, Traefik (or the host firewall) MUST deny
public origin ingress from anywhere except current Cloudflare ranges, so a
public caller can never choose the header value.

Range-update procedure (owner-run; the ranges are not part of this repo):

1. Fetch the current Cloudflare IPv4/IPv6 lists:
   `https://www.cloudflare.com/ips-v4` and `https://www.cloudflare.com/ips-v6`.
2. Configure your external Traefik (the one on `PROXY_NETWORK`) to permit origin
   traffic (the `api` and `web` upstreams) only from those CIDRs; deny direct
   origin access from any other source.
3. Re-run on a schedule — Cloudflare publishes range changes a few times a year.

### Direct-origin negative test (owner-run after restricting ranges)

From a host that is **not** behind Cloudflare (e.g. a direct curl from your laptop
to the origin IP, bypassing Traefik), confirm the contract holds:

```bash
export INTERNAL_QURAN_API_TOKEN="$(grep ^INTERNAL_QURAN_API_TOKEN= .env | cut -d= -f2-)"
web/scripts/assert-headers.sh https://easyquran.fyi https://easyquran.fyi/api
```

It proves: an external request without `CF-Connecting-IP` is rejected at origin
(400), a forged internal token gets no privilege, the Docker health route and
public readiness stay exempt from the identity gate, and a valid internal token
enters the service bucket. The live CF-range negative test (a non-CF origin
cannot set `CF-Connecting-IP`) is the owner's sign-off; this script is the
scaffolding.

## Ban inspection & export (`/admin/bans`)

The API owns IP-ban enforcement in-process (L1) with SQLite durability (L2).
Three operator routes, all behind the edge `/api` strip and the session/CSRF/origin
stack of the private router:

- `GET /api/admin/bans` — list active bans (admin session ACL; `Cache-Control: no-store`; paginated `?page=&perPage=`).
- `DELETE /api/admin/bans` — lift a ban (admin session ACL; JSON body `{"banUnit":"203.0.113.5/32"}`). Deletes the exact L2 `quran-ban:{unit}` + `ratelimit:{unit}:quran-v1` rows in one transaction, then clears the matching L1 buckets and suspicious history. A DB failure returns failure **without** clearing L1, so the ban stays enforced and the delete is safe to retry.
- `GET /api/admin/bans/export` — neutral JSON feed for a deployment-owned proxy adapter. Human access uses the admin session ACL; machine access uses `Authorization: Bearer $BAN_EXPORT_TOKEN` (compared constant-time; set via `BAN_EXPORT_TOKEN`, generate with `openssl rand -hex 32`). The token is **never** accepted by the list/delete routes.

A ban unit is one canonical value: an IPv4 address → `a.b.c.d/32`, an IPv6 address → its `/64` network (host bits truncated). Export emits **only** active `quran-ban:` rows whose suffix parses as a valid `/32` or `/64` unit — email, user-id, totp, and fixed-rate keys are never exported. Export shape:

```json
{ "bans": [{ "banUnit": "203.0.113.5/32", "scope": "Long", "expiresAt": 1735689600 }] }
```

`expiresAt` is a UNIX timestamp (seconds); `scope` is `"Temp"` or `"Long"`.

**Proxy adapter contract (outside this repo).** A Traefik/Cloudflare middleware
that consumes this export is a deployment-owned component — none lives in this
repository, and an existing export row is **not** proof that an edge block is in
place. Any adapter MUST preserve both the expiry timestamp and the un-ban
semantics: lift the edge block no later than `expiresAt`, and re-poll export
after an operator `DELETE /admin/bans` so a lifted ban is not kept at the edge.
The export never contains PII (no email, user-id, or raw path) — only canonical
CIDR units.

## Auth env migration (per-provider mapping → one knob)

`FRONTEND_URL` is the single site-URL knob; OAuth callback URIs
(`{origin}/api/auth/{provider}/v1/callback`), `OAUTH_ALLOWED_REDIRECT_ORIGINS`
and the WebAuthn RP id/origin/name derive from it. Compose defaults it from
`DOMAIN`, so a deployed stack needs no new variables. Every legacy variable is
still honored as an explicit override.

Rollout order (an image built before this change still requires the explicit
vars at boot):

1. Deploy the new images with the environment unchanged — both old and new
   configs boot, because the legacy vars are still read as overrides.
2. Confirm healthy (`/healthz`, one login). Then optionally delete the now
   redundant vars from the Dokploy environment: `<PROVIDER>_REDIRECT_URI`,
   `OAUTH_ALLOWED_REDIRECT_ORIGINS`, `WEBAUTHN_RP_ID`, `WEBAUTHN_RP_ORIGIN`,
   `WEBAUTHN_RP_NAME`. Keep: `DOMAIN`, `COOKIE_KEY`, `WEB_AUTH_ENABLED`,
   `WEB_OAUTH_PROVIDERS`, each provider's client id/secret, mail transport vars.
3. Rollback caveat: rolling back to an image built before this change re-adds
   the old boot gate — re-add the deleted vars first, or keep a copy of the
   pre-cleanup environment.
4. Nothing else changes: no DB migration, and `COOKIE_KEY`/`DOMAIN` stay put, so
   sessions and passkeys remain valid (the derived WebAuthn RP values match the
   previous explicit ones whenever they pointed at the same origin).

## Mail delivery smoke test (before enabling WEB_AUTH_ENABLED)

Production boot fails closed when `WEB_AUTH_ENABLED=true` unless `MAIL_PROVIDER`
is a real transport with credentials and a non-empty `MAIL_FROM_ADDRESS` /
`MAIL_FROM_NAME` (see `WebAuthSettings::from_env`). That gate proves credentials
are _present_ — it cannot prove mail is _delivered_. A misconfigured SPF/DKIM
record, a relay that silently drops, or a `MAIL_FROM_ADDRESS` the receiving MTA
rejects all pass boot and then break verification + recovery for real users.

Run this controlled-inbox smoke **before** you flip `WEB_AUTH_ENABLED=true` on
production. The controlled inbox is an address **you own** (e.g. a personal
mailbox or a throwaway you can read), never a real user.

### Procedure

1. **Keep production off.** On the production env class, leave `WEB_AUTH_ENABLED`
   unset/false. The boot gate below runs only under `APP_ENV=production` +
   `WEB_AUTH_ENABLED=true`, so this smoke runs without touching it.

2. **Stand up the mail stack on a non-production instance.** Point a staging
   container (or a local `cargo run --bin ruxlog` with `APP_ENV=development`)
   at the _same_ mail config production will use:
   - `MAIL_PROVIDER=smtp` (or `cloudflare`) + the real credentials
     (`SMTP_HOST`/`SMTP_USERNAME`/`SMTP_PASSWORD`, or
     `CLOUDFLARE_ACCOUNT_ID`/`CLOUDFLARE_EMAIL_API_TOKEN`).
   - The real `MAIL_FROM_ADDRESS` + `MAIL_FROM_NAME`.
   - `WEB_AUTH_ENABLED=true` — under a non-production env class the prod boot
     gate is skipped, so the auth router mounts and the MailRouter runs the
     genuine code path (same templates, same from-address, same provider).

3. **Send a verification email to the controlled inbox.** Register/authenticate
   the controlled address through the web auth flow so the verification-code
   email fires, or hit the verification-send endpoint directly. This exercises
   the real `send_email_verification_code` → `MailRouter` → provider path.

4. **Confirm delivery at the controlled inbox:**
   - The message arrives within a reasonable window (a few minutes).
   - `From:` matches `MAIL_FROM_ADDRESS` / `MAIL_FROM_NAME`.
   - Authentication-Results show **SPF pass + DKIM pass** for your sending
     domain.
   - It is in the inbox, not the spam/junk folder.

5. **Only after delivery is confirmed**, set `WEB_AUTH_ENABLED=true` on the
   production env class and redeploy.

### Fast transport-only pre-check (optional)

Before the full smoke above, a quick relay check with `swaks` confirms the SMTP
transport + credentials + from-address are accepted end-to-end (it does **not**
exercise the api's MailRouter or templates, so it cannot replace step 3):

```bash
swaks --auth \
  --server "$(grep ^SMTP_HOST= .env | cut -d= -f2-):587" \
  --to controlled-inbox@example.com \
  --from "$(grep ^MAIL_FROM_ADDRESS= .env | cut -d= -f2-)" \
  --auth-user "$(grep ^SMTP_USERNAME= .env | cut -d= -f2-)" \
  --auth-password "$(grep ^SMTP_PASSWORD= .env | cut -d= -f2-)" \
  --header "Subject: EasyQuran mail smoke"
```

### If delivery fails

Do **not** enable `WEB_AUTH_ENABLED=true` on production. Check, in order: SMTP
credentials + host/port, the sending domain's SPF/DKIM/DMARC records, that
`MAIL_FROM_ADDRESS` is on a domain you control, and (for `MAIL_PROVIDER=cloudflare`)
that the recipient is in `CLOUDFLARE_EMAIL_ALLOWED_ADDRESSES` if you set that
allowlist. Re-run the smoke from step 2 until the controlled inbox receives the
mail with SPF+DKIM pass.

## Retention sweeper (A32): modes and ship gates

`RETENTION_SWEEP_MODE` (compose default `off`). Unknown values are off.

1. `off`: the task does not start.
2. `dry_run`: counts eligible rows per table, logs them, writes a `job_runs` row
   (`mode=dry_run eligible=...`). Deletes nothing.
3. `enforce`: deletes, but only after a `dry_run` row exists. Otherwise the run
   falls back to dry-run and raises `enforce_blocked`.

Ship order: set `dry_run`, read the logged counts, then set `enforce`. Alerts
(`target: retention_alert` in logs): `zero_delete`, `canary_survived`,
`enforce_blocked`. Deletes never touch rows under a live legal hold or a live
ban. Retention does not erase physical bytes: `DELETE` leaves freelist and WAL
data on this build, so do not claim physical erasure (A33).

## Erasure, WAL checkpoint, backups (A33)

What runs, all in the api process:

- `secure_delete=ON` on every pooled SQLite connection (set at connect).
- `PRAGMA wal_checkpoint(TRUNCATE)` every 6 h, one `job_runs` row each (`wal_checkpoint`).
- Nightly `VACUUM INTO` copy to `BACKUP_DIR` (default `./data/backups`) as
  `easyquran-YYYYMMDD-HHMMSS.db`, through a read-only handle. Writes continue. One
  `job_runs` row each (`db_backup`, `bytes=... pruned=...`). Files older than 30 days
  are deleted; other files in the directory are left alone.
- Boot replay: before serving, rows that erased subjects have again (from a restore)
  are deleted, unless a live legal hold covers them. Replay failure stops boot.

What is not built: off-host encrypted copy (needs the O2 destination), the physical
`VACUUM INTO` swap, and the published "removed from backups within 30 days" wording
(O15). Until the swap ships, deleted content can remain in the live file's free pages
and in backups for up to 30 days. Do not claim more than that.

Restore (owner-run). Rehearse on copies; never write over the live volume during a
rehearsal. A backup is older than the live file, so booting it alone would bring
erased accounts back and drop legal holds placed since. Carry that state over
before the first boot.

1. Stop the api. Copy the current database, with its `-wal` and `-shm`, to
   `current.db` (`current.db-wal`, `current.db-shm`). Keep it until the restore is
   signed off.
2. Copy the backup to `restored.db`. No `-wal` or `-shm` beside it.
3. Bring the copy to the current schema without booting:
   `DATABASE_URL=sqlite:restored.db ruxlog migrate`.
4. Carry the erasure state over: `sqlite3 -bail restored.db < carry.sql`, run in the
   directory that holds both files, with `carry.sql` containing:

<!-- restore-carry-sql -->

```sql
ATTACH 'current.db' AS live;
PRAGMA foreign_keys = ON;
BEGIN IMMEDIATE;
DELETE FROM legal_hold_subjects;
DELETE FROM legal_holds;
INSERT INTO legal_holds SELECT * FROM live.legal_holds;
INSERT INTO legal_hold_subjects SELECT * FROM live.legal_hold_subjects;
DELETE FROM erasure_receipts;
INSERT INTO erasure_receipts SELECT * FROM live.erasure_receipts;
DELETE FROM data_requests;
INSERT INTO data_requests SELECT * FROM live.data_requests;
DELETE FROM media_deletions;
INSERT INTO media_deletions SELECT * FROM live.media_deletions;
DELETE FROM media WHERE id IN (SELECT media_id FROM media_deletions);
UPDATE sqlite_sequence SET seq = MAX(seq, IFNULL(
  (SELECT l.seq FROM live.sqlite_sequence AS l WHERE l.name = sqlite_sequence.name), 0));
INSERT INTO sqlite_sequence (name, seq) SELECT name, seq FROM live.sqlite_sequence
  WHERE name NOT IN (SELECT name FROM main.sqlite_sequence);
COMMIT;
DETACH live;
```

5. `DATABASE_URL=sqlite:restored.db ruxlog bump-sync-epoch`. Signed-in clients then
   drop their sync cursors and sync again from scratch.
6. Boot on `restored.db` (for a real restore, move it into place first, with no old
   `-wal` or `-shm`). Check the log for `erasure replay removed rows` (or none) and
   that `erasure_receipts` and `data_requests` match the expected erasures.
7. Record the date and result here.

If the current database is unreadable, use the newest backup as `current.db`.
Erasures and holds after it are lost from the database: redo them by hand from the
request mailbox and case records before the api goes public.

Manual backup: `just db-backup` (default paths, or pass `db` and `dir`).

## Registration admission (A9): caps, Turnstile, smoke test

### Caps (`AdmissionSettings`, `rust/backend/api/src/config/settings.rs`)

All three values are **not measured** defaults. The owner sets real values after
the A5 measurement (O20), at >= 4x measured peak, never below it.

| Env var | Default (not measured) | Meaning |
| --- | --- | --- |
| `REGISTRATIONS_PER_IP_DAILY` | `20` | Accounts per client IP per UTC day. The password door and all five OAuth doors share this one counter. |
| `REGISTRATIONS_GLOBAL_DAILY` | `5000` | Accounts per UTC day across all doors and addresses. |
| `ANONYMOUS_SESSIONS_PER_IP_DAILY` | `500` | New anonymous CSRF sessions per IP per UTC day. Only a request that creates a session is charged. |

A refusal is HTTP 429 with `Retry-After` to the next UTC midnight. Nothing here
bans or feeds escalation. A shared carrier-NAT address reaches the anonymous
session cap first; raise `ANONYMOUS_SESSIONS_PER_IP_DAILY` after measurement if
real users behind one address are refused.

### Turnstile

- Required on password registration only. Login never calls Turnstile.
- Set `TURNSTILE_SECRET_KEY` on the API and the site key on the web together.
  A secret without a site key leaves the widget unrendered, so registration
  cannot complete. A site key without a secret is a misconfiguration.
- Production with no secret: `/auth/v1/register` answers 503 (fails closed).
- **Fallback: none is built.** Where `challenges.cloudflare.com` is blocked, a
  reader cannot register with a password. That is documented as unavailable in
  that region. OAuth sign-up has no Turnstile, so it stays available there,
  subject to the same per-IP caps.

### Fresh accounts (first 24 h after `created_at`)

- One comment in total.
- No links in comment content, on create or update. Links are detected by URL
  scheme, `www.`, or a bare dotted host with an alphabetic TLD.
- Media upload already requires the author role, which new accounts do not hold.

### Disposable domains

`rust/backend/api/src/services/disposable_domains.txt` is a seed list compiled
into the binary. It is not fetched at runtime and is not exhaustive. It applies
to password registration only; OAuth e-mail addresses come from the provider.
Extend it by a normal code change.

### Smoke test (before promoting a release)

1. Automated gate. Exit code 0 is required:

   ```bash
   deploy/smoke-register.sh https://easyquran.fyi/api
   ```

   The script bootstraps CSRF, then posts a register request with an empty
   Turnstile token. Turnstile runs before any database write, so the probe
   creates no account. Expected: `400 Captcha verification required`. A 503
   means the secret is missing or siteverify is unreachable. A 2xx means the gate
   is off. Any of these aborts the release.

2. Manual end-to-end, owner only, with production keys. Register one test
   account through the web UI with a mailbox you control. Complete the Turnstile
   widget, confirm that the verification e-mail arrives, then delete the test
   account. Do not automate this step with production keys. If it fails, do not
   promote the release.

## Notes

- `/api` is stripped at the edge (`easyquran.fyi/api/quran/health/ready` → `/quran/health/ready`). The public api router excludes `/api/healthz` (`!PathPrefix(`/api/healthz`)`), so `/healthz` is reachable only on the Docker network / in-container healthcheck — never via the public host router.
- API reads Quran sources from the `quran_data` volume mounted read-only into `/app/quran`
  (compose `volumes:`), filled by the `quran-init` one-shot before the api boots. Immutability is enforced both by the
  `:ro` mount (FS-level read-only for current and future inodes — strictly stronger than the
  old `chmod -R a-w`) and by `read_only(true).immutable(true)` in the loader. `QURAN_DB_DIR`
  is the optional escape hatch: an absolute host path swaps the volume for a bind mount. The
  provision script + manifest COPY in `Dockerfile.api` and the `quran-init` service are a
  coupled pair — ship and revert together.
- The web runtime reads `quran-data.json` from the build's `client/quran-meta/` output
  (adapter-bun copies `static/` → `build/client/`).
- `web_quran_cache` is disposable derived HTML; removing it causes cold SSR only.
- The api binary is still named `ruxlog` (a ported backend) — cosmetic.
- Nothing builds on the VPS in the CI + Dokploy flow — it only pulls. The ≥2 GB RAM
  requirement (add swap on smaller boxes) applies only if you build images on the box itself.
- Env normalization: the production `.env` is intentionally minimal (required
  vars — see `.env.example`). Everything else is a co-location invariant
  hardcoded in `docker-compose.yml` (`APP_ENV`, `IP_SOURCE`,
  `INTERNAL_QURAN_API_BASE`), an interpolated compose default overridable via
  `.env` (the `S3_*` dummies, `MAIL_*`, proxy topology, all `QURAN_*` tuning), or
  a code default. `S3_*` / `MAIL_PROVIDER` set in the Dokploy env tab override
  the compose dummies when media/auth are wired — no compose edit needed.
- `just docker-up prod` (root `.env`, no local override) boots the api with
  `APP_ENV=production` and so fails closed unless the root `.env` carries real
  `COOKIE_KEY` / `FIELD_ENC_KEY` / `INTERNAL_QURAN_API_TOKEN` / `ALLOWED_ORIGINS`.
  Use the Dokploy flow for production; use `just docker-up local` for local dev.
