#!/usr/bin/env bash
# Publish the existing Worker bundle without changing its bindings or routes.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${CLOUDFLARE_ACCOUNT_ID:?Set the Cloudflare account ID}"
: "${CLOUDFLARE_API_TOKEN:?Set a Workers Scripts write API token}"
cargo build --locked --lib --release --target wasm32-unknown-unknown
node pack.mjs
curl --fail-with-body --silent --show-error \
  -X PUT "https://api.cloudflare.com/client/v4/accounts/${CLOUDFLARE_ACCOUNT_ID}/workers/scripts/benjsuk-busapp/content" \
  -H "Authorization: Bearer ${CLOUDFLARE_API_TOKEN}" \
  -F 'metadata={"main_module":"worker.mjs"};type=application/json' \
  -F 'worker.mjs=@worker.mjs;type=application/javascript+module' \
  -F 'assets.mjs=@assets.mjs;type=application/javascript+module'
