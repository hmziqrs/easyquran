set dotenv-load := true

# Image coordinates. Override per-invocation (`REGISTRY=... just images v1.2.0`) or in .env.
REGISTRY := env_var_or_default("REGISTRY", "ghcr.io/hmziqrs")
# Deploy target is an arm64 Ubuntu server; the build host is Apple Silicon. Same arch, so
# every image below builds natively — no qemu, no emulation.
PLATFORM := "linux/arm64"
# Cross-compile triple for the Rust binary. `.2.36` pins the glibc floor (Debian 12 /
# Ubuntu 22.04 and newer), independent of whatever glibc the runtime base image ships.
RUST_TARGET := "aarch64-unknown-linux-gnu"

default:
    @just --list

_env:
    @if [ ! -f .env ]; then \
        cp .env.example .env; \
        KEY=$(openssl rand -hex 32); \
        perl -pi -e "s/^COOKIE_KEY=.*/COOKIE_KEY=$KEY/" .env; \
        echo "Created .env (COOKIE_KEY generated). Single-service dev uses rust/.env + web/.env."; \
    fi
    @if [ ! -f rust/.env ]; then cp rust/.env.example rust/.env; echo "Created rust/.env."; fi
    @if [ ! -f web/.env ]; then cp web/.env.example web/.env; echo "Created web/.env."; fi

setup: _env
    bun install

web-install:
    bun install

web-dev environment="local":
    @case "{{environment}}" in local|prod) ;; *) echo "environment must be local or prod (received: {{environment}})" >&2; exit 2;; esac
    cd web && PUBLIC_ENV="{{environment}}" bun run dev

# SvelteKit build (host). adapter-bun runs Bun.build during adapt(), so the
# build script shells out to `bun run --bun vite build` — the host needs bun >= 1.4
# on PATH (the sqlite prerender also runs under bun; 1.4+ implements node:sqlite).
web-build environment="prod":
    @case "{{environment}}" in local|prod) ;; *) echo "environment must be local or prod (received: {{environment}})" >&2; exit 2;; esac
    cd web && PUBLIC_ENV="{{environment}}" bun run build

web-preview environment="prod":
    @case "{{environment}}" in local|prod) ;; *) echo "environment must be local or prod (received: {{environment}})" >&2; exit 2;; esac
    cd web && PUBLIC_ENV="{{environment}}" bun run build
    cd web && bun run preview

web-check:
    cd web && bun run check

web-baseline label="phase0":
    cd web && node scripts/measure-baselines.ts "{{label}}"

web-assert-quran-data:
    cd web && node scripts/assert-quran-data-boundary.ts

api-dev: _env
    cd rust && cargo run -p ruxlog

api-build:
    cd rust && cargo build -p ruxlog

api-release:
    cd rust && cargo build -p ruxlog --release

api-check:
    cd rust && cargo check --workspace

api-test:
    cd rust && cargo test --workspace -- --test-threads=1

# Long multi-device simulator run. More seeds, same assertions.
sync-soak seeds="2000":
    cd rust && SYNC_SOAK_SEEDS={{seeds}} cargo test -p ruxlog --test sync_sim -- --test-threads=1

api-migrate: _env
    cd rust && cargo run -p migration --bin migrate -- up

api-migrate-fresh db="data/easyquran.db": _env
    rm -f rust/{{db}}*
    cd rust && cargo run -p migration --bin migrate -- fresh

api-migrate-status: _env
    cd rust && cargo run -p migration --bin migrate -- status

api-lint:
    cd rust && cargo clippy --workspace --all-targets -- -D warnings
    cd rust && cargo fmt --all -- --check

api-fmt:
    cd rust && cargo fmt --all

# Provision immutable Quran DBs into db/ (gitignored). `mode=all` also pulls every
# translation sqlite — needed by api's bind mount, not by web build. Read-only
# public GETs, no credentials; publishing is `just upload-sqlite`.
quran-fetch mode="arabic":
    deploy/fetch-quran-db.sh {{mode}}

# Single publisher for Arabic, Tanzil translations, QuranEnc translations, metadata,
# and merged catalogue. `--dry-run` needs no R2 credentials.
upload-sqlite *args='':
    @if [ -f ./.env ]; then set -a && . ./.env && set +a; fi; \
    bun run quran:upload -- {{args}}

# Abuse measurement (A5): the ten numbers from a WAL-safe copy of the app DB. `sqlite3
# .backup` through a read-only handle copies a consistent snapshot; the live file is only
# read, never written. Production: copy the DB out of the api_data volume first and pass
# its path as `db`. Figures that need a running process print "not measurable".
abuse-report db="rust/data/easyquran.db":
    #!/usr/bin/env bash
    set -euo pipefail
    if [ ! -f "{{db}}" ]; then echo "no database at {{db}}" >&2; exit 1; fi
    tmp="$(mktemp -d)"
    trap 'rm -rf "$tmp"' EXIT
    sqlite3 -readonly "{{db}}" ".backup '$tmp/copy.db'"
    cd rust && cargo run -q -p ruxlog --bin abuse_report -- "$tmp/copy.db"

# Manual backup (A33): one dated VACUUM INTO copy through a read-only handle, the same
# shape as the nightly job. Production: run on the api host against the live DB file.
# Off-host copy is a separate, owner-run step (see deploy/README.md).
db-backup db="rust/data/easyquran.db" dir="rust/data/backups":
    #!/usr/bin/env bash
    set -euo pipefail
    if [ ! -f "{{db}}" ]; then echo "no database at {{db}}" >&2; exit 1; fi
    mkdir -p "{{dir}}"
    sqlite3 -readonly "{{db}}" "VACUUM INTO '{{dir}}/easyquran-$(date -u +%Y%m%d-%H%M%S).db'"

# Incident capture (A25):`just incident capture <report-id>` copies the comment behind an
# intake report (comment reports only) into case_evidence, plus one audit row. Writes the
# live database, so run it on the api host with the same DATABASE_URL the api uses.
incident action ref:
    #!/usr/bin/env bash
    set -euo pipefail
    if [ "{{action}}" != "capture" ]; then echo "usage: just incident capture <report-id>" >&2; exit 2; fi
    cd rust && cargo run -q -p ruxlog --bin incident_capture -- "{{ref}}"

# Media sweep (A30): lists stored media objects no row references. Dry run by default;
# `just media-sweep --apply` deletes orphans older than 24 h and writes one audit row.
media-sweep *args:
    cd rust && cargo run -q -p ruxlog --bin media_sweep -- {{args}}

# Legal holds (A25): list | place --rule <class> --authority <t> --reason <t> --owner <t>
# [--case-ref <t>] --subject <kind:id>... | renew --id <n>. Each write is audited.
legal-hold *args:
    cd rust && cargo run -q -p ruxlog --bin legal_hold -- {{args}}

# --- Images -------------------------------------------------------------------------------
# Both images are packaging-only: everything is compiled outside Docker, and the
# Dockerfiles just COPY the artifacts in. Nothing installs a toolchain or hits the network
# inside Docker anymore, which is what kept breaking. Dokploy no longer builds — it pulls the
# tags CI (.github/workflows/images.yml) pushes on every master push; `just push` remains
# the by-hand path.

# SvelteKit build (host) -> web image. ~10s of Docker on top of the normal bun build.
image-web version="dev":
    just web-build prod
    docker build --platform {{PLATFORM}} -f deploy/Dockerfile.web \
        --build-arg VERSION={{version}} \
        -t {{REGISTRY}}/easyquran-web:{{version}} \
        -t {{REGISTRY}}/easyquran-web:latest .

# Cross-compiled ruxlog (host, cargo-zigbuild) -> api image. Needs `zig` + `cargo-zigbuild`
# (brew install zig; cargo install cargo-zigbuild) and `rustup target add {{RUST_TARGET}}`.
# `vendored-openssl` builds OpenSSL from source: webauthn-rs needs it and pkg-config cannot
# find a target libssl when cross-compiling. First build is slow, then it caches.
image-api version="dev":
    cd rust && cargo zigbuild --release --locked -p ruxlog \
        --features vendored-openssl --target {{RUST_TARGET}}.2.36
    docker build --platform {{PLATFORM}} -f deploy/Dockerfile.api \
        --build-arg VERSION={{version}} \
        -t {{REGISTRY}}/easyquran-api:{{version}} \
        -t {{REGISTRY}}/easyquran-api:latest .

images version="dev": (image-web version) (image-api version)

# Push both tags. Requires `docker login ghcr.io` once (PAT with write:packages).
push version="dev": (images version)
    docker push {{REGISTRY}}/easyquran-web:{{version}}
    docker push {{REGISTRY}}/easyquran-web:latest
    docker push {{REGISTRY}}/easyquran-api:{{version}}
    docker push {{REGISTRY}}/easyquran-api:latest

docker-up environment="local":
    @case "{{environment}}" in local|prod) ;; *) echo "environment must be local or prod (received: {{environment}})" >&2; exit 2;; esac
    just images latest
    @if [ "{{environment}}" = "local" ]; then \
        docker network inspect easyquran-local >/dev/null 2>&1 || docker network create easyquran-local; \
        PROJECT=easyquran PROXY_NETWORK=easyquran-local DOMAIN=localhost \
        docker compose -f docker-compose.yml -f docker-compose.local.yml up; \
    else \
        docker compose -f docker-compose.yml up; \
    fi
