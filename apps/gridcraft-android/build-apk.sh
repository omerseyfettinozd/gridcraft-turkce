#!/usr/bin/env bash
# Builds GridCraft TR for Android (arm64-v8a): the Rust library, the small Java activity that gives
# the soft keyboard a text connection, the resources, then aligns and signs the APK.
#
# Needs: ANDROID_HOME (SDK with build-tools and a platform), an NDK under $ANDROID_HOME/ndk,
# rustup target aarch64-linux-android, a JDK. Signing: APK_KEYSTORE and APK_KEYSTORE_PASS
# (a keystore with one key); without them it stops before signing.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
: "${ANDROID_HOME:=$HOME/Android/Sdk}"
ndk="${ANDROID_NDK_ROOT:-$(ls -d "$ANDROID_HOME"/ndk/* | sort -V | tail -1)}"
bt="$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)"
platform="$(ls -d "$ANDROID_HOME"/platforms/android-* | sort -V | tail -1)/android.jar"
bin="$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin"
min_sdk=26 target_sdk=35
version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)"
out="$root/target/android-apk"
rm -rf "$out" && mkdir -p "$out/classes" "$out/apk/lib/arm64-v8a"

export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$bin/aarch64-linux-android${min_sdk}-clang"
export CC_aarch64_linux_android="$bin/aarch64-linux-android${min_sdk}-clang"
export CXX_aarch64_linux_android="$bin/aarch64-linux-android${min_sdk}-clang++"
export AR_aarch64_linux_android="$bin/llvm-ar"
export RANLIB_aarch64_linux_android="$bin/llvm-ranlib"
cargo build --release --target aarch64-linux-android -p gridcraft-android --manifest-path "$root/Cargo.toml"
"$bin/llvm-strip" -o "$out/apk/lib/arm64-v8a/libgridcraft.so" "$root/target/aarch64-linux-android/release/libgridcraft.so"

mapfile -d '' sources < <(find "$here/android/java" -name '*.java' -print0)
javac --release 11 -nowarn -classpath "$platform" -d "$out/classes" "${sources[@]}"
mapfile -d '' classes < <(find "$out/classes" -name '*.class' -print0)
"$bt/d8" --release --min-api "$min_sdk" --lib "$platform" --output "$out/apk" "${classes[@]}"

"$bt/aapt2" compile --dir "$here/res" -o "$out/res.zip"
"$bt/aapt2" link -o "$out/unsigned.apk" -I "$platform" --manifest "$here/android/AndroidManifest.xml" \
  --min-sdk-version "$min_sdk" --target-sdk-version "$target_sdk" \
  --version-name "$version" --version-code "$(echo "$version" | awk -F. '{print 20000000+$1*10000+$2*100+$3}')" "$out/res.zip"
(cd "$out/apk" && zip -q -r "$out/unsigned.apk" classes.dex lib)
"$bt/zipalign" -f -p 4 "$out/unsigned.apk" "$out/aligned.apk"
if [ -z "${APK_KEYSTORE:-}" ]; then echo "unsigned: $out/aligned.apk (set APK_KEYSTORE to sign)"; exit 0; fi
"$bt/apksigner" sign --ks "$APK_KEYSTORE" --ks-pass env:APK_KEYSTORE_PASS --out "$out/gridcraft-tr.apk" "$out/aligned.apk" 2>/dev/null
"$bt/apksigner" verify "$out/gridcraft-tr.apk"
echo "$out/gridcraft-tr.apk"
