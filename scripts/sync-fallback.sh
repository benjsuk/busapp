#!/usr/bin/env bash
# Publish a local immutable snapshot before updating the primary Worker.
set -euo pipefail
cd "$(dirname "$0")/.."
base="$HOME/.local/share/busmap-fallback"
config="$HOME/.config/busmap-fallback/env.json"
if [[ ! -f "$config" ]]; then exit 0; fi
mkdir -p "$base"
exec 9>"$base/deploy.lock"
flock 9
previous="$(readlink "$base/current" || true)"
release="$base/releases/$(date +%s)-$$"
mkdir -p "$release/server"
cp worker.mjs assets.mjs "$release/"
cp server/fallback.mjs "$release/server/"
ln -s "$release" "$base/current.next"
mv -Tf "$base/current.next" "$base/current"
systemctl --user restart busmap-fallback.service
for attempt in {1..20}; do
  if BUSMAP_FALLBACK_CONFIG="$config" node --input-type=module -e '
    import fs from "node:fs";
    const config=JSON.parse(fs.readFileSync(process.env.BUSMAP_FALLBACK_CONFIG));
    const response=await fetch("http://127.0.0.1:18762/__health",{headers:{Authorization:`Bearer ${config.FALLBACK_TOKEN}`}});
    if(!response.ok)process.exit(1);
  ' 2>/dev/null; then exit 0; fi
  sleep 0.5
done
echo 'Carbon fallback did not become healthy; primary deployment stopped.' >&2
if [[ -n "$previous" ]]; then
  ln -s "$previous" "$base/current.previous"
  mv -Tf "$base/current.previous" "$base/current"
  systemctl --user restart busmap-fallback.service
fi
exit 1
