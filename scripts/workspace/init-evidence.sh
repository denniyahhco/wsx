#!/usr/bin/env bash
# Workspace-only evidence tooling for Phase 12 (INIT-04, D-18). It never reaches
# develop: scripts/workspace/ is stripped by the PR cut.
#
# Records a read-only `wsx init` preview of one real repository: snapshot the
# repository, run the preview twice (--json and human), snapshot again, and
# require the two snapshots to be byte-identical.
#
# usage: scripts/workspace/init-evidence.sh WORKSPACE_DIR OUT_DIR -- [wsx init flags...]
#
#   WORKSPACE_DIR  the worktree that has the workspace branch checked out; the
#                  preview runs from there
#   OUT_DIR        where the evidence goes (created; must be empty if it exists)
#
# The caller builds the binary first (`cargo build`); this script runs
# target/debug/wsx of this checkout by absolute path, never a wsx on PATH
# (Research Pitfall 7). Every git read passes --no-optional-locks, so no read
# refreshes an index (Research Pitfall 3). --apply is refused.
set -euo pipefail

usage() {
    echo "usage: scripts/workspace/init-evidence.sh WORKSPACE_DIR OUT_DIR -- [wsx init flags...]" >&2
    exit 2
}

[ "$#" -ge 3 ] || usage
WORKSPACE_DIR=$1
OUT_DIR=$2
[ "$3" = "--" ] || usage
shift 3
FLAGS=("$@")

for flag in "${FLAGS[@]}"; do
    case "$flag" in
        --apply | --apply=*)
            echo "error: init-evidence.sh records previews only; --apply is refused" >&2
            exit 2
            ;;
    esac
done

WSX_ROOT=$(CDPATH="" cd -- "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd -P)
WSX="$WSX_ROOT/target/debug/wsx"
if [ ! -x "$WSX" ]; then
    echo "error: $WSX is missing; run cargo build first" >&2
    exit 1
fi

WORKSPACE_DIR=$(CDPATH="" cd -- "$WORKSPACE_DIR" && pwd -P)
if [ -e "$OUT_DIR" ] && [ -n "$(ls -A -- "$OUT_DIR")" ]; then
    echo "error: $OUT_DIR is not empty; give each run its own directory" >&2
    exit 1
fi
mkdir -p -- "$OUT_DIR"
OUT_DIR=$(CDPATH="" cd -- "$OUT_DIR" && pwd -P)

g() {
    git --no-optional-locks "$@"
}

COMMON=$(g -C "$WORKSPACE_DIR" rev-parse --path-format=absolute --git-common-dir)

RAW=$(mktemp -d)
trap 'rm -rf -- "$RAW"' EXIT

# One stream's size and sha256, so a multi-megabyte index listing or status
# stays out of the snapshot file while any changed byte still changes it. The
# raw streams themselves are compared too, in RAW, before it is removed.
digest() {
    local bytes sum
    bytes=$(wc -c <"$1")
    sum=$(sha256sum <"$1")
    printf 'bytes %s sha256 %s\n' "$bytes" "${sum%% *}"
}

# $1 = snapshot file, $2 = directory for the raw streams.
snapshot() {
    local out=$1 raw=$2 line wt index n=0
    local -a worktrees=()
    mkdir -p -- "$raw"
    g -C "$WORKSPACE_DIR" worktree list --porcelain -z >"$raw/worktree-list"
    while IFS= read -r -d '' line; do
        case "$line" in
            "worktree "*) worktrees+=("${line#worktree }") ;;
        esac
    done <"$raw/worktree-list"
    {
        printf '== refs\n'
        g -C "$WORKSPACE_DIR" for-each-ref --format='%(objectname) %(refname) %(symref)'
        printf '\n== config --local --list -z\n'
        g -C "$WORKSPACE_DIR" config --local --list -z
        printf '\n== config files\n'
        sha256sum -- "$COMMON/config"
        find "$COMMON" -maxdepth 3 -name config.worktree -print0 | sort -z | xargs -0 -r sha256sum --
        printf '\n== worktree list --porcelain -z\n'
        cat -- "$raw/worktree-list"
        for wt in "${worktrees[@]}"; do
            n=$((n + 1))
            printf '\n== worktree %s\n' "$wt"
            if [ ! -d "$wt" ]; then
                printf 'missing\n'
                continue
            fi
            index=$(g -C "$wt" rev-parse --path-format=absolute --git-path index)
            printf 'index %s\n' "$index"
            if [ -e "$index" ]; then
                sha256sum <"$index"
            else
                printf 'index absent\n'
            fi
            g -C "$wt" ls-files -s -z >"$raw/ls-files.$n"
            printf 'ls-files -s -z: '
            digest "$raw/ls-files.$n"
            g -C "$wt" status --porcelain=v2 --ignored --untracked-files=all -z >"$raw/status.$n"
            printf 'status --porcelain=v2 --ignored --untracked-files=all -z: '
            digest "$raw/status.$n"
        done
        printf '\n== wsx/init\n'
        if [ -e "$COMMON/wsx/init" ]; then printf 'present\n'; else printf 'absent\n'; fi
        printf '\n== lock files under the common directory\n'
        find "$COMMON" -name '*.lock' -print | sort
        printf '== end\n'
    } >"$out"
}

# $1 = file name stem, then the wsx arguments.
run_wsx() {
    local stem=$1 rc=0
    shift
    (cd -- "$WORKSPACE_DIR" && "$WSX" "$@") >"$OUT_DIR/$stem.stdout" 2>"$OUT_DIR/$stem.stderr" || rc=$?
    printf '%s\n' "$rc" >"$OUT_DIR/$stem.exit"
}

{
    printf 'binary %s\n' "$WSX"
    printf 'version %s\n' "$("$WSX" --version)"
    printf 'workspace_dir %s\n' "$WORKSPACE_DIR"
    printf 'common_dir %s\n' "$COMMON"
    printf 'date %s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)"
    printf 'flags'
    if [ "${#FLAGS[@]}" -gt 0 ]; then printf ' %q' "${FLAGS[@]}"; fi
    printf '\n'
} >"$OUT_DIR/run.txt"
g -C "$WORKSPACE_DIR" for-each-ref --format='%(objectname) %(refname)' refs/heads/personal refs/heads/workspace \
    >"$OUT_DIR/candidates.txt"

snapshot "$OUT_DIR/before.snapshot" "$RAW/before"
run_wsx init-json init --json "${FLAGS[@]}"
run_wsx init-human init "${FLAGS[@]}"
snapshot "$OUT_DIR/after.snapshot" "$RAW/after"

verdict=identical
if ! cmp -s -- "$OUT_DIR/before.snapshot" "$OUT_DIR/after.snapshot"; then
    verdict="differs: after.snapshot"
elif ! diff -r -q -- "$RAW/before" "$RAW/after" >"$RAW/raw-diff"; then
    verdict="differs: $(head -n 1 -- "$RAW/raw-diff")"
fi
printf 'Snapshot verdict: %s\n' "$verdict" >"$OUT_DIR/verdict.txt"
cat -- "$OUT_DIR/verdict.txt"
printf 'init --json exit %s; init exit %s\n' "$(cat -- "$OUT_DIR/init-json.exit")" "$(cat -- "$OUT_DIR/init-human.exit")"
[ "$verdict" = identical ]
