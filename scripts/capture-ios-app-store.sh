#!/usr/bin/env bash
# Run on an Apple-silicon Mac. Captures the actual release UI, without demo data.
set -euo pipefail
cd "$(dirname "$0")/.."
[[ "$(uname -s)" == Darwin && "$(uname -m)" == arm64 ]] || { echo 'Run this on your Apple-silicon Mac.' >&2; exit 1; }
command -v xcodegen >/dev/null
version="$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml","rb"))["package"]["version"])')"
rustup target add aarch64-apple-ios-sim
runtime="$(xcrun simctl list runtimes -j | python3 -c 'import json,sys; r=[x for x in json.load(sys.stdin)["runtimes"] if x.get("isAvailable") and "iOS" in x["name"]]; print(sorted(r,key=lambda x:tuple(map(int,x["version"].split("."))))[-1]["identifier"])')"
device="$(xcrun simctl create Busmap-AppStore com.apple.CoreSimulator.SimDeviceType.iPhone-16-Pro "$runtime")"
trap 'xcrun simctl delete "$device" >/dev/null 2>&1 || true' EXIT
xcrun simctl boot "$device"
python3 - "$device" <<'PY'
import subprocess,sys
subprocess.run(['xcrun','simctl','bootstatus',sys.argv[1],'-b'],check=True,timeout=240)
PY
xcrun simctl status_bar "$device" override --time '9:41' --dataNetwork wifi --wifiMode active --wifiBars 3 --batteryState charged --batteryLevel 100
xcrun simctl location "$device" set 57.48084,-4.22526
cd ios
xcodegen generate
xcodebuild -project Busmap.xcodeproj -scheme Busmap -configuration Release -sdk iphonesimulator -destination "id=$device" -derivedDataPath build CODE_SIGNING_ALLOWED=NO build-for-testing
xcrun simctl install "$device" build/Build/Products/Release-iphonesimulator/Busmap.app
xcrun simctl privacy "$device" grant location uk.benjs.busapp
result="$PWD/build/AppStore-$(date +%s).xcresult"
xcodebuild -project Busmap.xcodeproj -scheme Busmap -configuration Release -sdk iphonesimulator -destination "id=$device" -derivedDataPath build -parallel-testing-enabled NO -only-testing:BusmapUITests/AppStoreScreenshotTests -resultBundlePath "$result" CODE_SIGNING_ALLOWED=NO test-without-building
cd ..
mkdir -p release/$version/screenshots/raw
find "$HOME/Library/Developer/CoreSimulator/Devices/$device/data/Containers/Data/Application" -path '*/Documents/app-store/*.png' -exec cp {} release/$version/screenshots/raw/ \;
test -f release/$version/screenshots/raw/01-map.png
echo "Screenshots: $PWD/release/$version/screenshots/raw"
