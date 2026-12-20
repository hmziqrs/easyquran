set dotenv-load := true

REGISTRY := env_var_or_default("REGISTRY", "ghcr.io/hmziqrs")
PLATFORM := "linux/arm64"
# why: .2.36 pins the glibc floor (Debian 12 / Ubuntu 22.04+) independently of the runtime base image.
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

# why: adapter-bun calls Bun.build during adapt(), so host needs bun >= 1.4 on PATH.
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
    cd web && bun scripts/measure-baselines.ts "{{label}}"

web-assert-quran-data:
    cd web && bun scripts/assert-quran-data-boundary.ts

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

quran-fetch mode="arabic":
    deploy/fetch-quran-db.sh {{mode}}

upload-sqlite *args='':
    @if [ -f ./.env ]; then set -a && . ./.env && set +a; fi; \
    bun run quran:upload -- {{args}}

abuse-report db="rust/data/easyquran.db":
    #!/usr/bin/env bash
    set -euo pipefail
    if [ ! -f "{{db}}" ]; then echo "no database at {{db}}" >&2; exit 1; fi
    tmp="$(mktemp -d)"
    trap 'rm -rf "$tmp"' EXIT
    sqlite3 -readonly "{{db}}" ".backup '$tmp/copy.db'"
    cd rust && cargo run -q -p ruxlog --bin abuse_report -- "$tmp/copy.db"

db-backup db="rust/data/easyquran.db" dir="rust/data/backups":
    #!/usr/bin/env bash
    set -euo pipefail
    if [ ! -f "{{db}}" ]; then echo "no database at {{db}}" >&2; exit 1; fi
    mkdir -p "{{dir}}"
    sqlite3 -readonly "{{db}}" "VACUUM INTO '{{dir}}/easyquran-$(date -u +%Y%m%d-%H%M%S).db'"

incident action ref:
    #!/usr/bin/env bash
    set -euo pipefail
    if [ "{{action}}" != "capture" ]; then echo "usage: just incident capture <report-id>" >&2; exit 2; fi
    cd rust && cargo run -q -p ruxlog --bin incident_capture -- "{{ref}}"

media-sweep *args:
    cd rust && cargo run -q -p ruxlog --bin media_sweep -- {{args}}

legal-hold *args:
    cd rust && cargo run -q -p ruxlog --bin legal_hold -- {{args}}

image-web version="dev":
    just web-build prod
    docker build --platform {{PLATFORM}} -f deploy/Dockerfile.web \
        --build-arg VERSION={{version}} \
        -t {{REGISTRY}}/easyquran-web:{{version}} \
        -t {{REGISTRY}}/easyquran-web:latest .

# why: webauthn-rs pulls openssl-sys unconditionally and pkg-config cannot find target libssl when cross-compiling.
image-api version="dev":
    cd rust && cargo zigbuild --release --locked -p ruxlog \
        --features vendored-openssl --target {{RUST_TARGET}}.2.36
    docker build --platform {{PLATFORM}} -f deploy/Dockerfile.api \
        --build-arg VERSION={{version}} \
        -t {{REGISTRY}}/easyquran-api:{{version}} \
        -t {{REGISTRY}}/easyquran-api:latest .

images version="dev": (image-web version) (image-api version)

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
        docker compose --env-file .env -f deploy/docker-compose.yml -f deploy/docker-compose.local.yml up; \
    else \
        docker compose --env-file .env -f deploy/docker-compose.yml up; \
    fi
