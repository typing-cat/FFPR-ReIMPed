#!/bin/sh
# Builds the programs of a release; the ARM and Windows ones with zig as linker.
#   tools/cross/build.sh linux|arm|windows [public]
#       target/x86_64-unknown-linux-gnu/release/ffpr-reimped
#       target/aarch64-unknown-linux-gnu/release/ffpr-reimped   (glibc 2.17 or newer)
#       target/x86_64-pc-windows-gnu/release/ffpr-reimped.exe
#     public: the version for others, with FFVI alone (in target/public/ instead of target/)
#   tools/cross/build.sh android [public]
#       the app, into dist/ (android.sh; needs more, see there)
#   tools/cross/build.sh release
#       both sets for all four systems, into dist/: ffpr-reimped-ffvi-* (public), ffpr-reimped-dev-* (ours)
# The first time it fetches zig into ~/.cache/ffpr-cross (python's ziglang package).
# Needs `rustup target add` for the target. SDL2 is loaded when the game
# starts, so there is nothing else to link; the Windows zips carry SDL2.dll
# and its README-SDL.txt (from libsdl.org, kept in ~/.cache/ffpr-cross/sdl/).
set -e
# keep the builder's home folder out of the program's panic messages
export RUSTFLAGS="--remap-path-prefix=$HOME=/build"
here=$(cd "$(dirname "$0")" && pwd)
env=$HOME/.cache/ffpr-cross
cd "$here/../.."

if [ "$1" = release ]; then
  [ -f "$env/sdl/SDL2.dll" ] || { echo "SDL2.dll is missing: put it and its README-SDL.txt in $env/sdl/"; exit 1; }
  # one after the other: each uses every core
  for set in dev public; do
    [ $set = dev ] && name=dev flag= out=target || { name=ffvi flag=public; out=target/public; }
    for sys in linux arm windows; do "$0" $sys $flag; done
    mkdir -p dist
    cp $out/x86_64-unknown-linux-gnu/release/ffpr-reimped dist/ffpr-reimped-$name-x86_64
    cp $out/aarch64-unknown-linux-gnu/release/ffpr-reimped dist/ffpr-reimped-$name-aarch64
    tmp=$(mktemp -d); win=ffpr-reimped-$name-windows-x86_64
    mkdir "$tmp/$win"
    cp $out/x86_64-pc-windows-gnu/release/ffpr-reimped.exe "$env/sdl"/* "$tmp/$win"
    if [ $set = public ]; then cp docs/PUBLIC.md "$tmp/$win/README.md"; else cp README.md CREDITS.md "$tmp/$win"; fi
    rm -f dist/$win.zip
    python3 -I -m zipfile -c dist/$win.zip "$tmp/$win"
    rm -r "$tmp"
    "$here/android.sh" $name
  done
  ls -l dist
  exit
fi

[ "$2" = public ] && more="--features public --target-dir target/public" || more=
if [ "$1" = android ]; then exec "$here/android.sh" "$([ "$2" = public ] && echo ffvi || echo dev)"; fi
if [ "$1" = linux ]; then exec cargo build --release --target x86_64-unknown-linux-gnu $more; fi
[ -x "$env/bin/python3" ] || python3 -m venv "$env"
zig() { "$env/bin/python3" -c 'import ziglang, os; print(os.path.join(os.path.dirname(ziglang.__file__), "zig"))' 2>/dev/null; }
ZIG=$(zig) || { "$env/bin/python3" -m pip install -q ziglang; ZIG=$(zig); }
export ZIG
case "$1" in
  arm) export ZTARGET=aarch64-linux-gnu.2.17 CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="$here/zcc.py"
       cargo build --release --target aarch64-unknown-linux-gnu $more ;;
  windows) export ZTARGET=x86_64-windows-gnu CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="$here/zcc.py"
       cargo build --release --target x86_64-pc-windows-gnu $more ;;
  *) sed -n '2,15p' "$0"; exit 2 ;;
esac
