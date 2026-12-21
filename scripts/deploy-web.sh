#!/usr/bin/env bash
# Build and publish the existing Worker with its configured custom domain.
set -euo pipefail
cd "$(dirname "$0")/.."
case "${1:-}" in
  --bump) python3 scripts/bump-version.py ;;
  --bump-minor) python3 scripts/bump-version.py --minor ;;
  --bump-major) python3 scripts/bump-version.py --major ;;
esac
if ! command -v cc >/dev/null && [[ -x .linker ]]; then
  export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER="$PWD/.linker"
fi
cargo build --locked --lib --release --target wasm32-unknown-unknown
node pack.mjs
scripts/sync-fallback.sh
if [[ -n "${CLOUDFLARE_API_TOKEN:-}" ]]; then
  # CI can update just the Worker content, retaining all remote bindings.
  curl --fail-with-body --silent --show-error \
    -X PUT "https://api.cloudflare.com/client/v4/accounts/1de437cf93d760af0c451c7067cce688/workers/scripts/benjsuk-busapp/content" \
    -H "Authorization: Bearer ${CLOUDFLARE_API_TOKEN}" \
    -F 'metadata={"main_module":"worker.mjs"};type=application/json' \
    -F 'worker.mjs=@worker.mjs;type=application/javascript+module' \
    -F 'assets.mjs=@assets.mjs;type=application/javascript+module'
else
  wrangler deploy
fi
