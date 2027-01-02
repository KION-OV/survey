#!/bin/bash
# Only run on a disposable standard GitHub-hosted arm64 runner.
set -eu -o pipefail
test "${GITHUB_ACTIONS:-}" = true && test "${RUNNER_ENVIRONMENT:-}" = github-hosted || exit 2
test "$(uname -s)-$(uname -m)" = Darwin-arm64
home="$(pwd)"
src="$home/Werkzeuge/Mobilprobe"
work="$(mktemp -d "$RUNNER_TEMP/survey-ios.XXXXXX")"
app="$work/SurveyCheck.app"
name=org.kionov.survey.localcheck
mkdir "$app"
cp "$home/Mobil/Aufmass.html" "$src/Bedienung.js" "$app/"
cmp "$home/Mobil/Aufmass.html" "$app/Aufmass.html"
xcodebuild -version
sdk="$(xcrun --sdk iphonesimulator --show-sdk-path)"
xcrun --sdk iphonesimulator clang -isysroot "$sdk" -target arm64-apple-ios17.0-simulator \
    -fobjc-arc -framework UIKit -framework WebKit "$src/iOS.m" -o "$app/SurveyCheck"
python3 - "$app" "$name" <<'PY'
import plistlib, pathlib, sys
p=pathlib.Path(sys.argv[1])/"Info.plist"
info=dict(CFBundleExecutable="SurveyCheck",CFBundleIdentifier=sys.argv[2],
          CFBundleName="SurveyCheck",CFBundlePackageType="APPL",
          CFBundleShortVersionString="1.0",CFBundleVersion="1",MinimumOSVersion="17.0",
          CFBundleSupportedPlatforms=["iPhoneSimulator"],UIDeviceFamily=[1],
          LSRequiresIPhoneOS=True,UILaunchScreen={})
p.write_bytes(plistlib.dumps(info))
PY
codesign --force --sign - "$app"
xcrun simctl list -j runtimes > "$work/runtimes"
xcrun simctl list -j devicetypes > "$work/devices"
read -r runtime model < <(python3 - "$work" <<'PY'
import json,pathlib,sys
d=pathlib.Path(sys.argv[1])
r=[x for x in json.loads((d/"runtimes").read_text())["runtimes"] if x.get("isAvailable") and x["name"].startswith("iOS ")]
r=max(r,key=lambda x:tuple(int(y) for y in x["version"].split(".")))
types=json.loads((d/"devices").read_text())["devicetypes"]
phone=next(d for n in ("iPhone 16","iPhone 15","iPhone 14") for d in types if d["name"]==n)
print(r["identifier"],phone["identifier"])
PY
)
echo "$runtime · $model"
device="$(xcrun simctl create "SURVEY-$GITHUB_RUN_ID" "$model" "$runtime")"
test -n "$device"
trap 'xcrun simctl shutdown "$device" || true; xcrun simctl delete "$device" || true' EXIT
xcrun simctl boot "$device"
xcrun simctl bootstatus "$device" -b
xcrun simctl install "$device" "$app"
for step in initial reopen; do
    xcrun simctl launch "$device" "$name" "$step"
    box="$(xcrun simctl get_app_container "$device" "$name" data)"
    out="$box/Documents/$step.json"
    for _ in {1..120}; do
        if test -s "$out"; then break; fi
        sleep 1
    done
    test -s "$out" || { echo "No result for $step"; exit 1; }
    cp "$out" "$work/$step.json"
    python3 "$src/Ergebnis.py" "$work" "$step"
    xcrun simctl terminate "$device" "$name"
done
