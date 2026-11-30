# Sourced by the scripts that make input Windows counts (a display wake, a
# window of ours opening) and by the guards that read Windows' last-input
# clock before and after a desktop run. Windows keeps one clock for the time
# since the last keyboard or mouse input, and our own jobs reset it too: the
# guards took every reset for a person's, so a start waited ten more minutes
# for another job's wake, a run was thrown away for its own, and the task
# board said a person had touched a PC nobody touched (27 Nov 2026).
#
# The shared record (the task board's OWN-INPUT.md): one line per input of a
# job, appended before the input is made, never rewritten:
#
#   <time>\t<source>\t<what>\t<seconds>
#
# time: ISO 8601 with its offset, the moment just before the first input;
# source: the repository and the script; what: plain words; seconds: how
# long from `time` the job may go on making input. Input from 2 s before a
# line's time to 2 s after its end is that job's, not a person's. Our lines
# may say "the clock read N s idle just before" in `what`: the reading the
# writer made right before its input, which tells what the input hid.
#
# S2_OWN_INPUT_LOG names another record (the tests use one). The viewer
# writes its own lines (a display wake, its window opening) only when the
# variable reaches it, through WSLENV (`own_input_export`): a viewer started
# by hand writes nothing.

# Where the record is on this PC (and the other desk files the guard
# reads) is no part of the repository: a file of this machine's sets them,
# ~/.config/s2-reborn/desk.env (S2_DESK_ENV names another), for example
#   S2_OWN_INPUT_LOG=/mnt/c/Users/<you>/<board>/own-input.log
#   S2_BUSY_LOCKS="/mnt/c/Users/<you>/<another project's lock>"
# Without it there is no record: nothing is written, and every input counts
# as no job's, as before the record.
desk_env="${S2_DESK_ENV:-$HOME/.config/s2-reborn/desk.env}"
if [[ -z "${S2_OWN_INPUT_LOG+set}" && -r "$desk_env" ]]; then
  # shellcheck disable=SC1090
  source "$desk_env"
fi

own_input_log() {
  echo "${S2_OWN_INPUT_LOG:-}"
}

# Passes the record to the Windows programs this script starts (the viewer).
own_input_export() {
  [[ -n "${S2_OWN_INPUT_LOG:-}" ]] || return 0
  export S2_OWN_INPUT_LOG
  case ":${WSLENV:-}:" in
    *:S2_OWN_INPUT_LOG/p:*) ;;
    *) export WSLENV="${WSLENV:+$WSLENV:}S2_OWN_INPUT_LOG/p" ;;
  esac
}

# own_input_note SOURCE WHAT SECONDS: appends the line, timed now. A record
# that cannot be written is said on stderr and does not stop the job.
own_input_note() {
  local log line
  log="$(own_input_log)"
  [[ -n "$log" ]] || return 0
  line="$(date +%FT%T%:z)	$1	$2	$3"
  if ! { [[ -d "$(dirname "$log")" ]] && printf '%s\n' "$line" >>"$log"; } 2>/dev/null; then
    echo "own-input: could not write the record $log: $line" >&2
  fi
}

# own_input_lines [RECORD]: the record's readable lines as
# "<from> <to> <pre-input> <time>\t<source>\t<what>", from and to the
# interval's ends (epoch seconds, with the 2 s on each side), pre-input the
# last input the writer's own reading showed (epoch seconds, or -1). An
# unreadable or missing record has no lines; a line whose time or seconds do
# not read is left out.
own_input_lines() {
  local log="${1:-$(own_input_log)}"
  [[ -r "$log" ]] || return 0
  tr -d '\r' <"$log" 2>/dev/null | TZ=UTC awk -F'\t' '
    NF >= 4 && $4 ~ /^[0-9]+(\.[0-9]+)?$/ &&
    match($1, /^([0-9]{4})-([0-9]{2})-([0-9]{2})T([0-9]{2}):([0-9]{2}):([0-9]{2})(\.[0-9]+)?(Z|([+-])([0-9]{2}):?([0-9]{2}))$/, m) {
      t = mktime(m[1] " " m[2] " " m[3] " " m[4] " " m[5] " " m[6], 1)
      if (t < 0) next
      if (m[9] != "") { off = (m[10] * 3600 + m[11] * 60); t -= (m[9] == "+" ? off : -off) }
      pre = -1
      if (match($3, /clock read ([0-9]+(\.[0-9]+)?) s idle just before/, q)) pre = t - q[1]
      printf "%d %d %s %s\t%s\t%s\n", t - 2, t + $4 + 2, (pre < 0 ? "-1" : sprintf("%.1f", pre)), $1, $2, $3
    }'
}

# own_input_whose EPOCH [RECORD]: when an input at EPOCH (seconds, may have
# a fraction) lies in a line's interval, prints that line's "<from> <to>
# <pre-input> <time>\t<source>\t<what>" (the latest such line) and succeeds.
own_input_whose() {
  own_input_lines "${2:-}" | awk -v e="$1" '$1 <= e && e <= $2 { hit = $0 } END { if (hit == "") exit 1; print hit }'
}

# The guard's reading of the clock, one reading at a time:
#
#   own_input_track STATE NOW IDLE [RECORD]
#
# NOW is the time of the reading (epoch seconds), IDLE Windows' idle time
# then (seconds). STATE is a file of "<last read> <last input> <person's
# last input>" the calls share (empty or missing at the start: no reading
# yet). Prints one line:
#
#   <person idle s> <new 0|1> <ours 0|1> <last input> <words>
#
# - An input not seen before (the clock's last input moved by more than a
#   second) inside a line's interval is that job's: the person's last input
#   stays, unless the clock was not read in the 2 s before the interval
#   began (the input of ours hides whatever came before it): then the PC
#   counts as used up to the interval's start, or only up to the writer's
#   own reading of the clock when its line carries one.
# - Any other input is taken as a person's or as one of no job of ours.
# - The words say whose the last input was ("own display wake at 15:18:24
#   (s2-reborn ...)", "input at 16:16:02 from no job of ours"), never
#   "human" for what is only unknown.
own_input_track() {
  local state="$1" now="$2" idle="$3" record="${4:-}"
  local last_read=-1 last_input=-1 person=-1
  if [[ -r "$state" ]]; then
    read -r last_read last_input person <"$state" || true
  fi
  local input
  input=$(awk -v n="$now" -v i="$idle" 'BEGIN { printf "%.1f", n - i }')
  local new=0 ours=0 words="" hit=""
  if [[ "$last_input" == -1 ]] || awk -v a="$input" -v b="$last_input" 'BEGIN { d = a - b; exit !(d > 1 || d < -1) }'; then
    new=1
  fi
  local at
  at=$(TZ=America/Los_Angeles date -d "@${input%.*}" +%H:%M:%S)
  if hit=$(own_input_whose "$input" "$record"); then
    ours=1
    local from pre rest
    read -r from _ pre rest <<<"$hit"
    local src what
    src=$(cut -f2 <<<"$rest")
    what=$(cut -f3 <<<"$rest")
    words="own input at $at ($src: $what)"
    if [[ $new == 1 ]]; then
      if awk -v r="$last_read" -v f="$from" 'BEGIN { exit !(r < 0 || r < f - 2) }'; then
        # Not read in the 2 s before the interval: what came before is hidden.
        local hidden="$from"
        if [[ "$pre" != -1 ]]; then hidden="$pre"; fi
        person=$(awk -v p="$person" -v h="$hidden" 'BEGIN { printf "%.1f", (p > h ? p : h) }')
        if [[ "$pre" != -1 ]]; then
          words="$words; before it the clock's last input was at $(TZ=America/Los_Angeles date -d "@${pre%.*}" +%H:%M:%S) (the writer's reading)"
        else
          words="$words; the clock was not read just before it, so the PC counts as used up to $(TZ=America/Los_Angeles date -d "@${from%.*}" +%H:%M:%S)"
        fi
      fi
    fi
  else
    if [[ $new == 1 ]]; then person="$input"; fi
    words="input at $at from no job of ours"
  fi
  if [[ "$person" == -1 ]]; then person="$input"; fi
  printf '%s %s %s\n' "$now" "$input" "$person" >"$state"
  local pidle
  pidle=$(awk -v n="$now" -v p="$person" 'BEGIN { printf "%.1f", n - p }')
  if [[ $ours == 1 ]] && awk -v p="$person" -v i="$input" 'BEGIN { exit !(p < i - 1) }'; then
    words="$words; the last input taken as a person's or unknown was at $(TZ=America/Los_Angeles date -d "@${person%.*}" +%H:%M:%S)"
  fi
  printf '%s %s %s %s %s\n' "$pidle" "$new" "$ours" "$input" "$words"
}
