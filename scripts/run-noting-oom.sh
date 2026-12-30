#!/usr/bin/env bash
# Runs a command inside the gate's container and, when it fails after the
# kernel killed one of the container's processes for memory, says so on stderr.
# cargo reports such a kill as a bare "signal: 9", which reads as a broken test
# or compiler. The command's exit code is kept either way.
#
#   scripts/run-noting-oom.sh <command> [args...]
#
# The command runs as a child so the counters can be compared before and after
# it runs. TERM, INT and HUP are passed on to it.
set -uo pipefail

if [ "$#" -eq 0 ]; then
    echo "usage: $0 <command> [args...]" >&2
    exit 2
fi

# The container's own count of killed processes: cgroup v2, then v1. Tests set
# NOTE_OOM_CGROUP to a directory of planted files.
CGROUP="${NOTE_OOM_CGROUP:-/sys/fs/cgroup}"
oom_kills() {
    awk '$1 == "oom_kill" && $2 ~ /^[0-9]+$/ { print $2; exit }' "$1" 2>/dev/null
}

new_kills() {
    local before="$1" after
    after="$(oom_kills "$2")"
    if [[ -n "$before" && -n "$after" ]] && (( 10#$after > 10#$before )); then
        printf '%s\n' "$((10#$after - 10#$before))"
    else
        printf '0\n'
    fi
}

child=
signal=
# shellcheck disable=SC2329  # invoked by the traps
pass_on() {
    signal=$1
    [ -z "$child" ] || kill "-$signal" "$child" 2>/dev/null
}
trap 'pass_on TERM' TERM
trap 'pass_on INT' INT
trap 'pass_on HUP' HUP
v2="$CGROUP/memory.events"
v1="$CGROUP/memory/memory.oom_control"
before_v2="$(oom_kills "$v2")"
before_v1="$(oom_kills "$v1")"
# bash starts background commands with INT and QUIT ignored and stdin on
# /dev/null; undo both.
env --default-signal=INT,QUIT "$@" <&0 &
child=$!
# A signal that came before the child was known.
[ -z "$signal" ] || pass_on "$signal"
# A trapped signal ends `wait` early, with a status over 128: wait again for
# the child's own status.
while :; do
    signal=
    wait "$child"
    rc=$?
    [ -n "$signal" ] && [ "$rc" -gt 128 ] || break
done

[ "$rc" -ne 0 ] || exit "$rc"
# Compare each counter with itself. If both paths report the same events, use
# the larger increase without counting any event twice.
kills="$(new_kills "$before_v2" "$v2")"
legacy_kills="$(new_kills "$before_v1" "$v1")"
if (( legacy_kills > kills )); then
    kills="$legacy_kills"
fi
[ "$kills" -gt 0 ] || exit "$rc"

memory="${WSX_CI_MEMORY:-none}"
if [ "$memory" = none ]; then
    advice="The container has no memory cap of its own (WSX_CI_MEMORY=none)."
else
    advice="Its configured memory cap is $memory. If the cap was reached, set WSX_CI_MEMORY to a higher value."
fi
echo "error: OUT OF MEMORY: the kernel killed $kills process(es) in this container. $advice" >&2
echo "Failures reported as signal 9 (SIGKILL) may come from that, not from the code." >&2
exit "$rc"
