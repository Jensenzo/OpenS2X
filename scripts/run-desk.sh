#!/usr/bin/env bash
# The guard of one desktop run (a timed or picture run of the repository's
# scripts on this PC's screen), the release helpers' run-desk.sh made one:
#
#   scripts/run-desk.sh OUT LABEL DEADLINE COMMAND...
#
# OUT: the folder for guard.log, LABEL.log (the command's output) and
# LABEL.rc; DEADLINE: HH:MM Pacific time of the same day, no start at or
# after it (exit 2). The command runs in the repository's folder.
#
# Before each start, all read right then: nobody's input for 10 minutes
# (below), no recording flag, no busy lock of another project (S2_BUSY_LOCKS), no recorder (auto_record),
# no game or program of ours running (S2DNG, s2-viewer, ...), no cargo or
# rustc, no foreign process over half a core over 5 s, and a minute 3 to 5
# after a quarter hour (just after Windows' licence poll, LICENCE_GAP=0 for
# any minute). A run with input from no job of ours during it, or a foreign
# process over half a core, is thrown away and run again (TRIES, 3).
#
# Whose input (scripts/own-input.sh): the clock is read every half second
# while the guard waits and while the run runs (scripts/idle-watch.ps1, it
# makes no input). An input inside a line of the shared record of our own
# input (any job's: our display wakes and windows, the investigation's
# recorder) is that job's: a start does not wait ten more minutes for it
# and a run is not thrown away for it. Any other input counts as before.
# After the run, the clock is read again once every line the run wrote has
# ended. guard.log names whose each input was: "own input at 15:18:24
# (s2-reborn s2-viewer: display wake ...)", "input at 16:16:02 from no job
# of ours", never a person for what is only unknown.
#
# For the tests: S2_IDLE_WATCH (a command run as `CMD SECONDS STOPFILE`
# printing "<unix s> <idle s>" lines), S2_DESK_BUSY (a command printing the
# reasons the desk is busy, nothing when free), S2_OWN_INPUT_LOG, WATCH_S
# (seconds per reading of the waiting guard, 25), IDLE_MIN_S (600).
set -u
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/.." && pwd)"
# shellcheck source=own-input.sh
source "$here/own-input.sh"
out="${1:?OUT}"; label="${2:?LABEL}"; deadline="${3:?DEADLINE HH:MM Pacific}"; shift 3
[[ $# -gt 0 ]] || { echo "run-desk.sh: no command" >&2; exit 64; }
mkdir -p "$out"
out="$(cd "$out" && pwd)"
log="$out/guard.log"
state="$out/idle-state"
idle_min="${IDLE_MIN_S:-600}"
watch_s="${WATCH_S:-25}"
pst() { TZ=America/Los_Angeles date +%H:%M; }
say() { echo "$(pst) $*" >>"$log"; }
past_deadline() { [ "$(pst | tr -d :)" -ge "$(echo "$deadline" | tr -d :)" ]; }

watch_clock() { # SECONDS STOPFILE: readings to stdout
  if [[ -n "${S2_IDLE_WATCH:-}" ]]; then
    $S2_IDLE_WATCH "$1" "$2"
    return
  fi
  local stop=()
  [[ -n "$2" ]] && stop=(-StopFile "$(wslpath -w "$2")")
  powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$(wslpath -w "$here/idle-watch.ps1")" \
    -Seconds "$1" "${stop[@]}" 2>/dev/null | tr -d '\r'
}

# Feeds readings (stdin) to the tracker; logs each new input with whose it
# was; leaves the last result in $track.
# Only a reading whose last input moved, the one just before it (the
# hidden-input rule needs the last reading before an interval) and the
# last reading go to the tracker.
track=""
changes() {
  awk '$1 ~ /^[0-9.]+$/ && $2 ~ /^[0-9.]+$/ {
    i = $1 - $2
    if (n == 0 || i - li > 1 || li - i > 1) { if (prev != "" && prev != sent) print prev; print; sent = $0; li = i }
    prev = $0; n++ }
    END { if (prev != "" && prev != sent) print prev }'
}
feed() {
  local now idle r
  while read -r now idle; do
    r=$(own_input_track "$state" "$now" "$idle")
    track="$r"
    if [[ "$(cut -d' ' -f2 <<<"$r")" == 1 ]]; then say "clock: $(cut -d' ' -f5- <<<"$r")"; fi
  done
}

busy_reasons() {
  if [[ -n "${S2_DESK_BUSY:-}" ]]; then $S2_DESK_BUSY; return; fi
  local why=""
  [ -e "${S2_RECORDING_FLAG:-/mnt/c/Users/${USER:-$(id -un)}/s2trace/RECORDING-IN-PROGRESS}" ] && why="$why recording-flag"
  local lock
  for lock in ${S2_BUSY_LOCKS:-}; do [ -e "$lock" ] && why="$why busy-lock($(basename "$lock"))"; done
  pgrep -f 'auto_record\.sh' >/dev/null && why="$why auto_record"
  tasklist.exe 2>/dev/null | tr -d '\r' | grep -qi -E 'S2DNG|s2-viewer|s2-reborn|s2-frontier|OpenS2X' && why="$why s2-program"
  { pgrep -x cargo || pgrep -x rustc; } >/dev/null && why="$why cargo"
  if [ -z "$why" ]; then
    local f
    f=$(foreign_cpu 5)
    [ -n "$f" ] && why="foreign $f"
  fi
  echo "$why"
}

cpu() { powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$(wslpath -w "$here/desk-cpu.ps1")" 2>/dev/null | tr -d '\r' | tr ',' '.'; }
# The processes not ours over half a core between two snapshots.
over_half() { # before after seconds
  awk -v t="$3" 'NR==FNR{a[$1]=$3;next} ($1 in a){d=($3-a[$1])/t; n=$2;
    if(n=="Idle"||n=="dwm"||n=="csrss"||n=="System"||n=="audiodg"||n=="powershell"||n=="conhost"||n=="Registry"||n=="Memory Compression") next;
    s[n]+=d} END{for(n in s) if (s[n] > 0.5) printf "%s %.2f,", n, s[n]}' "$1" "$2"
}
foreign_cpu() { # over SECONDS now
  [[ -n "${S2_DESK_BUSY:-}" ]] && return 0
  cpu >"$out/c0.txt"; command sleep "$1"; cpu >"$out/c1.txt"
  over_half "$out/c0.txt" "$out/c1.txt" "$1"
}

# Waits until the desk is free; 1 at the deadline.
guard() {
  local pidle why m
  while :; do
    past_deadline && { say "deadline $deadline reached"; return 1; }
    feed < <(watch_clock "$watch_s" "" | changes)
    pidle=$(cut -d' ' -f1 <<<"$track"); pidle=${pidle:-0}
    why=""
    awk -v i="$pidle" -v n="$idle_min" 'BEGIN{exit !(i>=n)}' || why="nobody's input for ${pidle}s only"
    [ -z "$why" ] && why="$(busy_reasons)"
    if [ -n "$why" ]; then say "waiting: $why"; continue; fi
    m=$(( 10#$(date +%M) % 15 ))
    if [[ "${LICENCE_GAP:-1}" != 0 ]] && { [ "$m" -lt 3 ] || [ "$m" -gt 5 ]; }; then
      continue   # not just after a licence poll; the clock is still read
    fi
    say "guard ok: nobody's input for ${pidle}s ($(cut -d' ' -f5- <<<"$track"))"
    return 0
  done
}

for try in $(seq 1 "${TRIES:-3}"); do
  guard || exit 2
  stop="$out/watch.stop"; rm -f "$stop"
  readings="$out/$label.clock"; : >"$readings"
  watch_clock 86400 "$stop" >"$readings" &
  watcher=$!
  for _ in $(seq 100); do [ -s "$readings" ] && break; command sleep 0.1; done
  [[ -n "${S2_DESK_BUSY:-}" ]] || cpu >"$out/c0.txt"
  start=$(date +%s)
  record_lines_before=$(own_input_lines | wc -l)
  (cd "$repo" && "$@") </dev/null >"$out/$label.log" 2>&1
  rc=$?
  end=$(date +%s)
  # The clock read again once every line written during the run has ended.
  until_s=$(own_input_lines | tail -n +"$((record_lines_before + 1))" | awk -v e="$end" '{ if ($2 > e) e = $2 } END { print e + 1 }')
  while [ "$(date +%s)" -lt "$until_s" ]; do command sleep 0.5; done
  touch "$stop"; wait "$watcher" 2>/dev/null
  took=$(( end - start ))
  heavy=""
  if [[ -z "${S2_DESK_BUSY:-}" ]]; then cpu >"$out/c1.txt"; heavy=$(over_half "$out/c0.txt" "$out/c1.txt" "$took"); fi
  feed < <(changes <"$readings")
  person=$(cut -d' ' -f3 <"$state")
  if awk -v p="$person" -v s="$start" 'BEGIN{exit !(p < s - 1)}' && [ -z "$heavy" ]; then
    say "$label kept (rc $rc, ${took}s; last input: $(cut -d' ' -f5- <<<"$track"))"
    echo "$rc" >"$out/$label.rc"; exit 0
  fi
  say "$label try $try THROWN AWAY (rc $rc, ${took}s): ${heavy:+foreign during: $heavy; }last input taken as a person's or unknown at $(TZ=America/Los_Angeles date -d "@${person%.*}" +%H:%M:%S)"
done
exit 3
