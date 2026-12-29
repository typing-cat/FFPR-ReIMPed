#!/bin/sh
# Builds the Android apps (docs/ANDROID.md).
#   tools/cross/android.sh ffvi|dev [debug]
#       dist/ffpr-reimped-<ffvi|dev>-android[-debug].apk
#     debug: also for the emulator (x86_64), quick to build, takes the test switches
# Needs in ~/Android: jdk/ (Java 21), sdk/ (platform 36, build-tools 36.0.0, ndk 28.2.13676358),
# keys/release.properties (file, password, alias: signs the released apps; without the same key nobody can update),
# gradle-*/ and SDL2-2.32.10/ (its source, from libsdl.org).
set -e
[ "$1" = ffvi ] || [ "$1" = dev ] || { sed -n 2,8p "$0"; exit 2; }
A=${ANDROID_TOOLS:-$HOME/Android}
SDL=$A/SDL2-2.32.10
NDK=$A/sdk/ndk/28.2.13676358
export JAVA_HOME=$A/jdk ANDROID_HOME=$A/sdk PATH=$A/jdk/bin:$PATH
cd "$(dirname "$0")/../.."
[ "$1" = ffvi ] && more="--features public --target-dir target/public" out=target/public || { more=; out=target; }
[ "$2" = debug ] && abis="arm64-v8a x86_64" profile=fast || { abis=arm64-v8a; profile=release; }
bin=$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$bin/aarch64-linux-android26-clang
export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER=$bin/x86_64-linux-android26-clang
# (Android 15 and newer may use memory pages of 16 KB)
export RUSTFLAGS="--remap-path-prefix=$HOME=/build -C link-arg=-Wl,-z,max-page-size=16384"
rm -rf "android/libs/$1"
for abi in $abis; do
  [ $abi = arm64-v8a ] && target=aarch64-linux-android || target=x86_64-linux-android
  if [ ! -f "$A/build-sdl2/$abi/libSDL2.so" ]; then
    cmake -S "$SDL" -B "$A/build-sdl2/$abi" -DCMAKE_TOOLCHAIN_FILE="$NDK/build/cmake/android.toolchain.cmake" -DANDROID_ABI=$abi \
      -DANDROID_PLATFORM=android-26 -DANDROID_SUPPORT_FLEXIBLE_PAGE_SIZES=ON -DCMAKE_BUILD_TYPE=Release -DSDL_STATIC=OFF -DSDL_TEST=OFF \
      -DCMAKE_C_FLAGS="-ffile-prefix-map=$HOME=/build" -DCMAKE_CXX_FLAGS="-ffile-prefix-map=$HOME=/build" -DCMAKE_SHARED_LINKER_FLAGS=-Wl,-s
    cmake --build "$A/build-sdl2/$abi" -j4
  fi
  cargo rustc --lib --crate-type cdylib --profile $profile --target $target $more
  mkdir -p "android/libs/$1/$abi"
  cp "$out/$target/$profile/libffpr_reimped.so" "$A/build-sdl2/$abi/libSDL2.so" "android/libs/$1/$abi/"
done
ver=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
kind=${2:-release}
key=$A/keys/release.properties
if [ $kind = release ]; then
  [ -f "$key" ] || { echo "the signing key is missing: $key"; exit 1; }
  more="-Pkey=$key"
else more=; fi
"$(ls -d "$A"/gradle-*/bin/gradle | tail -1)" -q -p android "assemble$( [ $1 = ffvi ] && echo Ffvi || echo Dev )$( [ $kind = debug ] && echo Debug || echo Release )" \
  -PsdlJava="$SDL/android-project/app/src/main/java" -Pver="$ver" $more
mkdir -p dist
made=$(ls android/app/build/outputs/apk/"$1"/"$kind"/*.apk | head -1)
[ $kind = debug ] && apk=dist/ffpr-reimped-$1-android-debug.apk || apk=dist/ffpr-reimped-$1-android.apk
cp "$made" "$apk"
if [ $kind = release ]; then
  "$A/sdk/build-tools/36.0.0/apksigner" verify "$apk"
  # nothing of the games and no folder of the builder's in it
  python3 -I - "$apk" "$HOME" <<'CHECK'
import re, sys, zipfile
z, home = zipfile.ZipFile(sys.argv[1]), sys.argv[2].encode()
known = r"(AndroidManifest\.xml|resources\.arsc|classes\d*\.dex|res/.*|META-INF/.*|lib/[^/]+/lib(SDL2|ffpr_reimped)\.so|kotlin/.*|DebugProbesKt\.bin)"
odd = [n for n in z.namelist() if not re.fullmatch(known, n)]
told = [n for n in z.namelist() if home in z.read(n)]
if odd or told:
    sys.exit(f"not to be released: unknown files {odd}, the builder's folder in {told}")
CHECK
fi
ls -l "$apk"
