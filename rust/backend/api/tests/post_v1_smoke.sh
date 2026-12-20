#!/usr/bin/env bash
set -euo pipefail

BASE_URL="${BASE_URL:-http://127.0.0.1:8888}"
EMAIL="${EMAIL:-laurie40@yahoo.com}"
PASSWORD="${PASSWORD:-laurie40@yahoo.com}"
CSRF_TOKEN=""
COOKIES_FILE="${COOKIES_FILE:-$(dirname "$0")/cookies.txt}"
TMP_DIR="$(mktemp -d)"
RETRY_ATTEMPTS="${RETRY_ATTEMPTS:-20}"
RETRY_SLEEP_SECS="${RETRY_SLEEP_SECS:-1}"
SERVER_WAIT_TIMEOUT_SECS="${SERVER_WAIT_TIMEOUT_SECS:-180}"
trap 'rm -rf "$TMP_DIR"' EXIT

wait_for_server() {
  local deadline=$(( $(date +%s) + SERVER_WAIT_TIMEOUT_SECS ))
  local code=""
  echo "Waiting for $BASE_URL to be ready (timeout: ${SERVER_WAIT_TIMEOUT_SECS}s)..."
  while :; do
    set +e
    code=$(curl -sS -X GET \
      -H "csrf-token: $CSRF_TOKEN" \
      -o /dev/null \
      -w "%{http_code}" \
      "$BASE_URL/tag/v1/list")
    local curl_status=$?
    set -e
    if [[ $curl_status -eq 0 && "$code" != "000" ]]; then
      echo "Server ready (HTTP $code)"
      break
    fi
    if [[ $(date +%s) -ge $deadline ]]; then
      echo "Timeout waiting for server at $BASE_URL"
      exit 1
    fi
    sleep "$RETRY_SLEEP_SECS"
  done
}

require_cmd() {
  command -v "$1" >/dev/null 2>&1 || { echo "Missing required command: $1"; exit 1; }
}

bootstrap_csrf() {
  local out curl_status
  set +e
  out="$(curl -sS -X POST \
    -H "Content-Type: application/json" \
    -b "$COOKIES_FILE" -c "$COOKIES_FILE" \
    "$BASE_URL/csrf/v1/generate")"
  curl_status=$?
  set -e
  if [[ $curl_status -ne 0 ]]; then
    echo "ERROR: /csrf/v1/generate request failed (curl status $curl_status)" >&2
    exit 1
  fi
  CSRF_TOKEN="$(printf '%s' "$out" | jq -r '.token // empty')"
  if [[ -z "${CSRF_TOKEN:-}" ]]; then
    echo "ERROR: /csrf/v1/generate did not return a token; response: $out" >&2
    exit 1
  fi
}

post_json() {
  local path="$1"; shift
  local data="$1"; shift
  local expect="${1:-200}"; shift || true
  local quiet="${1:-}"; shift || true

  local out_file="$TMP_DIR/resp.$RANDOM.json"
  local code=""
  local attempt=1

  while (( attempt <= RETRY_ATTEMPTS )); do
    set +e
    code=$(curl -sS -X POST \
      -H "csrf-token: $CSRF_TOKEN" \
      -H "Content-Type: application/json" \
      -b "$COOKIES_FILE" -c "$COOKIES_FILE" \
      -d "$data" \
      -o "$out_file" \
      -w "%{http_code}" \
      "$BASE_URL$path")
    local curl_status=$?
    set -e

    if [[ -z "$quiet" ]]; then
      echo "POST $path (attempt $attempt/$RETRY_ATTEMPTS) -> ${code:-curl_status:$curl_status}" >&2
    fi

    if [[ $curl_status -eq 0 && "$code" != "000" ]]; then
      break
    fi

    sleep "$RETRY_SLEEP_SECS"
    attempt=$((attempt + 1))
  done

  if [[ -z "$quiet" ]]; then
    (cat "$out_file" | jq -C . || cat "$out_file") >&2
    echo >&2
  fi

  if [[ "$code" != "$expect" ]]; then
    echo "ERROR: Expected $expect, got $code for POST $path"
    exit 1
  fi

  echo "$out_file"
}

get_json() {
  local path="$1"; shift
  local expect="${1:-200}"; shift || true
  local quiet="${1:-}"; shift || true

  local out_file="$TMP_DIR/resp.$RANDOM.json"
  local code=""
  local attempt=1

  while (( attempt <= RETRY_ATTEMPTS )); do
    set +e
    code=$(curl -sS -X GET \
      -H "csrf-token: $CSRF_TOKEN" \
      -b "$COOKIES_FILE" -c "$COOKIES_FILE" \
      -o "$out_file" \
      -w "%{http_code}" \
      "$BASE_URL$path")
    local curl_status=$?
    set -e

    if [[ -z "$quiet" ]]; then
      echo "GET  $path (attempt $attempt/$RETRY_ATTEMPTS) -> ${code:-curl_status:$curl_status}" >&2
    fi

    if [[ $curl_status -eq 0 && "$code" != "000" ]]; then
      break
    fi

    sleep "$RETRY_SLEEP_SECS"
    attempt=$((attempt + 1))
  done

  if [[ -z "$quiet" ]]; then
    (cat "$out_file" | jq -C . || cat "$out_file") >&2
    echo >&2
  fi

  if [[ "$code" != "$expect" ]]; then
    echo "ERROR: Expected $expect, got $code for GET $path"
    exit 1
  fi

  echo "$out_file"
}

now_rfc3339() {
  date -u +"%Y-%m-%dT%H:%M:%S+00:00"
}

future_rfc3339() {
  date -u -v+10M +"%Y-%m-%dT%H:%M:%S+00:00" 2>/dev/null || \
  date -u -d "+10 minutes" +"%Y-%m-%dT%H:%M:%S+00:00"
}

require_cmd curl
require_cmd jq
require_cmd base64
touch "$COOKIES_FILE"

echo "==== API SMOKE TEST START ===="
echo "BASE_URL: $BASE_URL"
echo
echo "==> Waiting for server readiness (cargo watch -x run may be rebuilding)..."
wait_for_server
echo

bootstrap_csrf

echo "==> Log in"
login_payload="$(jq -nc --arg e "$EMAIL" --arg p "$PASSWORD" '{email:$e, password:$p}')"
login_out="$TMP_DIR/login.json"
sleep 2
attempt=1
login_code=""
while (( attempt <= RETRY_ATTEMPTS )); do
  set +e
  wait_for_server
  login_code=$(curl -sS -X POST \
    -H "csrf-token: $CSRF_TOKEN" \
    -H "Content-Type: application/json" \
    -c "$COOKIES_FILE" \
    -d "$login_payload" \
    -o "$login_out" \
    -w "%{http_code}" \
    "$BASE_URL/auth/v1/log_in")
  curl_status=$?
  set -e
  echo "POST /auth/v1/log_in (attempt $attempt/$RETRY_ATTEMPTS) -> ${login_code:-curl_status:$curl_status}"
  if [[ $curl_status -eq 0 && "$login_code" == "200" ]]; then
    break
  fi
  sleep "$RETRY_SLEEP_SECS"
  attempt=$((attempt + 1))
done
if [[ -s "$login_out" ]]; then
  (cat "$login_out" | jq -C . || cat "$login_out")
fi
echo
if [[ "$login_code" != "200" ]]; then
  echo "ERROR: login failed"
  exit 1
fi
bootstrap_csrf

echo "==> Ensure baseline data (categories/tags)"
cats_probe_path="$(get_json "/category/v1/list" 200 --quiet)"
have_categories="$(jq -r 'length > 0' "$cats_probe_path" 2>/dev/null || echo false)"
if [[ "${have_categories}" != "true" ]]; then
  echo "No categories found. Seeding categories..."
  post_json "/admin/seed/v1/seed_categories" "{}" 200
fi
tags_probe_path="$(get_json "/tag/v1/list" 200 --quiet)"
have_tags="$(jq -r 'length > 0' "$tags_probe_path" 2>/dev/null || echo false)"
if [[ "${have_tags}" != "true" ]]; then
  echo "No tags found. Seeding tags..."
  post_json "/admin/seed/v1/seed_tags" "{}" 200
fi

echo "==> Get categories"
cats_path="$(get_json "/category/v1/list" 200)"
category_id="$(jq -r '.[0].id // empty' "$cats_path")"
if [[ -z "${category_id:-}" ]]; then
  echo "ERROR: No categories found"
  exit 1
fi
echo "Selected category_id: $category_id"
echo

echo "==> Get tags"
tags_path="$(get_json "/tag/v1/list" 200)"
tag_ids="$(jq -c '[.[0].id, .[1].id] | map(select(. != null))' "$tags_path" 2>/dev/null || echo '[]')"
echo "Selected tag_ids: $tag_ids"
echo

echo "==> Create post"
slug="smoke-$(date +%s)"
title="Smoke Test $(date -u +%Y-%m-%dT%H:%M:%S)"

create_payload="$(jq -nc \
  --arg title "$title" \
  --arg slug "$slug" \
  --argjson tag_ids "$tag_ids" \
  --argjson category_id "$category_id" \
  '{
    title: $title,
    slug: $slug,
    is_published: false,
    excerpt: "Smoke test excerpt",
    featured_image_id: null,
    category_id: $category_id,
    tag_ids: $tag_ids,
    content: {
      time: 1715689200,
      version: "2.30.7",
      blocks: [
        { type: "header", data: { text: "Smoke Test Header", level: 2 } },
        { type: "paragraph", data: { text: "This is a smoke test post created by the API test suite." } }
      ]
    }
  }')"

post_file="$(post_json "/post/v1/create" "$create_payload" 201)"
post_id="$(jq -r '.id' "$post_file")"
echo "Created post_id: $post_id, slug: $slug"
echo

echo "==> Autosave"
autosave_payload="$(jq -nc \
  --argjson post_id "$post_id" \
  --arg updated_at "$(now_rfc3339)" \
  '{
    post_id: $post_id,
    updated_at: $updated_at,
    content: {
      time: 1715689201,
      version: "2.30.7",
      blocks: [
        { type: "paragraph", data: { text: "Autosave updated content." } }
      ]
    }
  }')"

auto_file="$(post_json "/post/v1/autosave" "$autosave_payload" 200)"
revision_id_created="$(jq -r '.id' "$auto_file")"
echo "Autosave created revision_id: $revision_id_created"
echo

echo "==> Revisions list"
rev_list_file="$(post_json "/post/v1/revisions/$post_id/list" "{}" 200)"
first_rev_id="$(jq -r '.data[0].id // empty' "$rev_list_file")"
echo "First revision id (if any): ${first_rev_id:-<none>}"
echo

if [[ -n "${first_rev_id:-}" ]]; then
  echo "==> Restore revision $first_rev_id"
  post_json "/post/v1/revisions/$post_id/restore/$first_rev_id" "{}" 200
else
  echo "No revision to restore, skipping"
fi
echo

echo "==> Schedule post"
schedule_payload="$(jq -nc \
  --argjson post_id "$post_id" \
  --arg publish_at "$(future_rfc3339)" \
  '{ post_id:$post_id, publish_at:$publish_at }')"

post_json "/post/v1/schedule" "$schedule_payload" 200
echo

echo "==> Series create"
series_slug="series-$(date +%s)"
series_payload="$(jq -nc --arg name "My Series" --arg slug "$series_slug" --arg desc "Series created by smoke test" '{name:$name, slug:$slug, description:$desc}')"
series_file="$(post_json "/post/v1/series/create" "$series_payload" 201)"
series_id="$(jq -r '.id' "$series_file")"
echo "Series created with id: $series_id"
echo

echo "==> Series update"
series_update_payload="$(jq -nc --arg name "My Series Updated" --arg desc "Updated description" '{name:$name, description:$desc}')"
post_json "/post/v1/series/update/$series_id" "$series_update_payload" 200
echo

echo "==> Series list"
post_json "/post/v1/series/list" "$(jq -nc '{page:1, search:"Series"}')" 200
echo

echo "==> Series add (map post to series)"
post_json "/post/v1/series/add/$post_id/$series_id" "{}" 201
echo

echo "==> Series remove (unmap post from series)"
post_json "/post/v1/series/remove/$post_id/$series_id" "{}" 200
echo

echo "==> Series delete"
post_json "/post/v1/series/delete/$series_id" "{}" 200
echo

echo "==> Post query (author-protected)"
post_json "/post/v1/query" "$(jq -nc --arg title "$title" '{page:1, title:$title}')" 200
echo

echo "==> View by slug"
post_json "/post/v1/view/$slug" "{}" 200
echo

echo "==> List published posts"
post_json "/post/v1/list/published" "$(jq -nc '{page:1}')" 200
echo

echo "==> Sitemap"
post_json "/post/v1/sitemap" "{}" 200
echo

echo "==> Track view"
post_json "/post/v1/track_view/$post_id" "{}" 200
echo

echo "==> Update post"
update_payload="$(jq -nc --arg title "$title (Updated)" '{title:$title}')"
post_json "/post/v1/update/$post_id" "$update_payload" 200
echo

echo "==> Delete post"
post_json "/post/v1/delete/$post_id" "{}" 200
echo

echo "==== API SMOKE TEST COMPLETED SUCCESSFULLY ===="
