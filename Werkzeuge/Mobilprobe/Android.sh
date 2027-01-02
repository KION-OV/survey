#!/bin/bash
# This test cannot run against a connected phone. It creates its own AVD.
set -eu -o pipefail
test "${GITHUB_ACTIONS:-}" = true && test "${RUNNER_ENVIRONMENT:-}" = github-hosted || exit 2
test "$(uname -s)-$(uname -m)" = Linux-x86_64
src="$PWD/Werkzeuge/Mobilprobe"
folder="$(mktemp -d "$RUNNER_TEMP/survey-android.XXXXXX")"
tools="$ANDROID_HOME/build-tools/35.0.1"
platform="$ANDROID_HOME/platforms/android-35/android.jar"
export PATH="$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/platform-tools:$tools:$PATH"
mkdir "$folder/assets" "$folder/classes" "$folder/dex"
cp Mobil/Aufmass.html "$src/Bedienung.js" "$folder/assets/"
cd "$folder"
image='system-images;android-35;google_apis;x86_64'
sdkmanager --install "emulator" "$image" > "$folder/sdk.log" || { tail -c 1500 "$folder/sdk.log"; exit 1; }
export ANDROID_AVD_HOME="$folder/avd"
mkdir "$ANDROID_AVD_HOME"
test -c /dev/kvm
# Give only the current job access to the runner's virtual CPU if necessary.
if ! test -w /dev/kvm; then
    getfacl -p /dev/kvm > "$folder/kvm.acl"
    sudo setfacl -m "u:$(id -un):rw" /dev/kvm
fi
phone="survey-$GITHUB_RUN_ID"
serial=emulator-5564
device(){ adb -s "$serial" "$@"; }
finish(){
    if test -n "${pid:-}"; then kill "$pid" 2>/dev/null || true; fi
    if test -e "$folder/kvm.acl"; then sudo setfacl --restore="$folder/kvm.acl"; fi
}
trap finish EXIT
echo no | avdmanager create avd --name "$phone" --package "$image" --device pixel_6
adb start-server
if adb devices | grep -q "^$serial"; then echo "Emulator port occupied"; exit 1; fi
"$ANDROID_HOME/emulator/emulator" -avd "$phone" -port 5564 -no-window -no-snapshot \
    -no-boot-anim -noaudio -gpu swiftshader -accel on -cores 2 -memory 3072 \
    -camera-front none -camera-back none > "$folder/avd.log" 2>&1 &
pid=$!

# No Internet, camera, media or location permission in this throwaway APK.
javac --release 11 -classpath "$platform" -d classes "$src/Probe.java"
d8 --min-api 34 --lib "$platform" --output dex classes/org/kionov/survey/localcheck/*.class
aapt2 link -I "$platform" --manifest "$src/AndroidManifest.xml" -A assets -o probe.zip
zip -qj probe.zip dex/classes.dex
zipalign -f 4 probe.zip aligned.apk
export PROFILE_PASS="$(openssl rand -hex 18)"
keytool -genkeypair -dname "CN=Disposable emulator check" -keystore probe.p12 \
    -storetype PKCS12 -storepass:env PROFILE_PASS -alias test -keyalg RSA -keysize 2048 -validity 1
apksigner sign --ks probe.p12 --ks-pass env:PROFILE_PASS --out probe.apk aligned.apk
unset PROFILE_PASS
unzip -p probe.apk assets/Aufmass.html | cmp assets/Aufmass.html -
for _ in {1..100}; do
    kill -0 "$pid" || { tail -c 1800 avd.log; exit 1; }
    if test "$(timeout 10 adb -s "$serial" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r' || true)" = 1; then break; fi
    sleep 2
done
test "$(device shell getprop sys.boot_completed | tr -d '\r')" = 1 || { tail -c 1800 avd.log; exit 1; }
test "$(device shell getprop ro.kernel.qemu | tr -d '\r')" = 1
test "$(device emu avd name | head -n1 | tr -d '\r')" = "$phone"
device shell getprop ro.build.version.release
device shell dumpsys webviewupdate | head -n 12
device install --no-incremental -t probe.apk
package=org.kionov.survey.localcheck
for step in initial reopen; do
    device shell am start -W -n "$package/.Probe" --es phase "$step"
    for _ in {1..118}; do
        if device shell run-as "$package" test -s "files/$step.json"; then break; fi
        sleep 1
    done
    device exec-out run-as "$package" cat "files/$step.json" > "$step.json" || true
    if ! python3 "$src/Ergebnis.py" "$folder" "$step" android; then
        device logcat -d -s SurveyCheck AndroidRuntime | tail -c 2000
        exit 1
    fi
    device shell am force-stop "$package"
done
