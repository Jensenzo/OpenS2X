#!/usr/bin/env bash
# The Windows build's traces against the Linux build's (docs/fidelity.md,
# "The ratchet"): the cross-built s2-app.exe, run from WSL, makes every trace
# of `s2-app fidelity` (`--make-only`), and each must be the same bytes as
# the Linux build's in LINUX_DIR (made by `s2-app fidelity --traces
# LINUX_DIR`). The program is deterministic, so equal traces mean the ratchet
# holds on Windows as it does on Linux.
#
#   scripts/fidelity-windows.sh LINUX_DIR WINDOWS_DIR
#
# Needs S2_GAME_DIR and WSL's Windows interop; a headless run, no window.
# While the original is being recorded it starts no Windows program and
# exits 75 (scripts/recording-guard.sh), as golden.sh does.
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/recording-guard.sh
refuse_while_recording
if [[ $# -ne 2 ]]; then
  echo "usage: scripts/fidelity-windows.sh LINUX_DIR WINDOWS_DIR" >&2
  exit 2
fi
linux_dir=$1
windows_dir=$2
cargo build --release --target x86_64-pc-windows-gnu -p s2-app
source scripts/windows-copy.sh
windows_copy "${CARGO_TARGET_DIR:-target}/x86_64-pc-windows-gnu/release/s2-app.exe"
rm -rf "$windows_dir"
mkdir -p "$windows_dir"
export WSLENV="${WSLENV:+$WSLENV:}S2_GAME_DIR/p"
list="$(mktemp)"
trap 'rm -f "$list" "${windows_copies[@]}"' EXIT
"$copy" fidelity --make-only --traces "$(wslpath -w "$windows_dir")" | tr -d '\r' > "$list"
status=0
count=0
while read -r file; do
  count=$((count + 1))
  if cmp -s "$linux_dir/$file" "$windows_dir/$file"; then
    echo "$file: the same"
  else
    echo "$file: the Windows build's trace differs from the Linux build's"
    status=1
  fi
done < "$list"
if [[ $count -eq 0 ]]; then
  echo "the Windows build made no trace"
  status=1
fi
exit $status
