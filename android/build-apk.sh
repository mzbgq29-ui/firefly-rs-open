#!/usr/bin/env bash
set -euo pipefail
export LC_ALL=C.UTF-8

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

SDK="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-/usr/local/lib/android/sdk}}"
NDK="${ANDROID_NDK_LATEST_HOME:-${ANDROID_NDK_HOME:-$(ls -d "$SDK/ndk/"* 2>/dev/null | sort -V | tail -n1)}}"
BUILD_TOOLS="$(ls -d "$SDK/build-tools/"* | grep -E '/[0-9]+\.[0-9]+\.[0-9]+$' | sort -V | tail -n1)"
ANDROID_JAR="$(ls "$SDK/platforms/"android-*/android.jar | grep -E '/android-[0-9]+/android\.jar$' | sort -V | tail -n1)"
TOOLCHAIN="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
CLANG="$TOOLCHAIN/aarch64-linux-android24-clang"

echo "SDK:         $SDK"
echo "NDK:         $NDK"
echo "BUILD_TOOLS: $BUILD_TOOLS"
echo "ANDROID_JAR: $ANDROID_JAR"

# Verify our zero-dependency JNI table offsets against the real Android NDK <jni.h>.
"$CLANG" -x c -fsyntax-only - <<'EOF'
#include <jni.h>
#include <stddef.h>
_Static_assert(offsetof(struct JNINativeInterface, NewStringUTF) == 167 * sizeof(void*), "NewStringUTF");
_Static_assert(offsetof(struct JNINativeInterface, GetStringUTFChars) == 169 * sizeof(void*), "GetStringUTFChars");
_Static_assert(offsetof(struct JNINativeInterface, ReleaseStringUTFChars) == 170 * sizeof(void*), "ReleaseStringUTFChars");
EOF

export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$CLANG"
export CC_aarch64_linux_android="$CLANG"
export AR_aarch64_linux_android="$TOOLCHAIN/llvm-ar"

cargo clippy --locked --target aarch64-linux-android --lib -- -D warnings
cargo build --locked --target aarch64-linux-android --release --lib

SO_RAW="$ROOT/target/aarch64-linux-android/release/libfirefly.so"
"$TOOLCHAIN/llvm-nm" -D "$SO_RAW" | grep -E 'Java_com_firefly_viewer_FireflyNative_(nativeSurfaceCreated|nativeSurfaceChanged|nativeDrawFrame|nativePointer|nativeCommand|nativeSavePhoto|nativePause)'

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

mkdir -p "$WORK/assets" "$WORK/classes" "$WORK/dex" "$WORK/stage/lib/arm64-v8a"
"$TOOLCHAIN/llvm-strip" --strip-unneeded -o "$WORK/stage/lib/arm64-v8a/libfirefly.so" "$SO_RAW"

cp assets/{流萤3.0.pmx,脸.png,头发.png,衣服.png,表情.png,mc1.png,mc3.png,toon2.png,toon3.png,使用规则.txt} "$WORK/assets/"

VERSION_CODE="${ANDROID_VERSION_CODE:-1}"
SHORT_SHA="$(git rev-parse --short=7 HEAD 2>/dev/null || echo dev)"
VERSION_NAME="${ANDROID_VERSION_NAME:-0.1.0-${SHORT_SHA}}"

"$BUILD_TOOLS/aapt2" compile --dir android/res -o "$WORK/res.zip"
"$BUILD_TOOLS/aapt2" link \
  -o "$WORK/unaligned.apk" \
  -I "$ANDROID_JAR" \
  --manifest android/AndroidManifest.xml \
  --version-code "$VERSION_CODE" \
  --version-name "$VERSION_NAME" \
  -A "$WORK/assets" \
  "$WORK/res.zip"

javac -encoding UTF-8 -source 1.8 -target 1.8 \
  -classpath "$ANDROID_JAR" \
  -d "$WORK/classes" \
  android/src/com/firefly/viewer/*.java

"$BUILD_TOOLS/d8" --min-api 24 --lib "$ANDROID_JAR" --output "$WORK/dex" \
  $(find "$WORK/classes" -name '*.class')

cp "$WORK/dex/classes.dex" "$WORK/stage/classes.dex"
(cd "$WORK/stage" && zip -q -r "$WORK/unaligned.apk" classes.dex lib)

"$BUILD_TOOLS/zipalign" -f -p 4 "$WORK/unaligned.apk" "$WORK/aligned.apk"

KEYSTORE="$WORK/firefly.jks"
keytool -genkeypair -noprompt \
  -keystore "$KEYSTORE" \
  -storepass firefly2026 \
  -keypass firefly2026 \
  -alias firefly \
  -keyalg RSA -keysize 2048 -validity 10000 \
  -dname "CN=Firefly RS, OU=Showcase, O=firefly-rs, L=Penacony, S=Dreamscape, C=CN"

OUT_APK="${1:-$ROOT/firefly-Android-arm64.apk}"
"$BUILD_TOOLS/apksigner" sign \
  --ks "$KEYSTORE" \
  --ks-pass pass:firefly2026 \
  --key-pass pass:firefly2026 \
  --ks-key-alias firefly \
  --v1-signing-enabled true \
  --v2-signing-enabled true \
  --v3-signing-enabled true \
  --out "$OUT_APK" \
  "$WORK/aligned.apk"

"$BUILD_TOOLS/apksigner" verify --verbose "$OUT_APK"
"$BUILD_TOOLS/aapt2" dump badging "$OUT_APK" | head -n 25
unzip -l "$OUT_APK"
ls -lh "$OUT_APK"
