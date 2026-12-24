#!/bin/bash
# usage: issue-135-repro.sh <case> [wsx binary]
# cases for #135: control, after_add_hook, between_check_and_rm, readd_hook
set -u
C=$1; WSX=$(realpath "${2:-target/debug/wsx}") || exit 2; S=$(mktemp -d); trap 'rm -rf -- "$S"' EXIT; D=$S/$C; rm -rf -- "$S/$C"; mkdir -p $D/home $D/bin; cd $D
export HOME=$D/home GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=$D/home/gc
RG=$(command -v git)
cat > $GIT_CONFIG_GLOBAL <<E
[user]
 name=t
 email=t@example.invalid
[init]
 defaultBranch=develop
E
git init -q --bare origin.git
git init -q work; cd work
echo a > a.txt; git add .; git commit -qm base
git remote add origin ../origin.git; git push -q origin develop
git remote set-head origin develop
git switch -qc workspace/dev; mkdir notes; echo n > notes/todo.md; git add .; git commit -qm ws
OTHER=$(printf 'only other\n' | git hash-object -w --stdin)
H=.git/hooks; mkdir -p $H
printf '#!/bin/sh\necho rejected >&2\nexit 1\n' > $H/pre-commit; chmod +x $H/pre-commit
PATHX=$PATH
printf '#!/bin/sh\necho "pre-commit sees standard entry: $(env -u GIT_INDEX_FILE git ls-files --stage -- .wsx.conf)" >> $D/trace\necho rejected >&2\nexit 1\n' > $H/pre-commit
sed -i "s#\$D#$D#" $H/pre-commit
case $C in
 add_fails_locked) printf '#!/bin/sh\ncase " $* " in *" add --force "*) : > .git/index.lock; %s "$@"; r=$?; rm -f .git/index.lock; echo "add rc $r" >> %s/trace; exit $r;; esac\nexec %s "$@"\n' $RG $D $RG > $D/bin/git; chmod +x $D/bin/git; PATHX=$D/bin:$PATH;;
 add_fails_corrupt) printf '#!/bin/sh\ncase " $* " in *" add --force "*) printf junk > .git/index; %s "$@"; r=$?; echo "add rc $r" >> %s/trace; exit $r;; esac\nexec %s "$@"\n' $RG $D $RG > $D/bin/git; chmod +x $D/bin/git; PATHX=$D/bin:$PATH;;
 restage_before_check)
  printf '#!/bin/sh\nenv -u GIT_INDEX_FILE git update-index --cacheinfo 100644,%s,.wsx.conf 2>>%s/trace; env -u GIT_INDEX_FILE git ls-files --stage -- .wsx.conf >> %s/trace\nexit 1\n' $OTHER $D $D > $H/pre-commit;;
 control) ;;
 after_add_hook)
  # a real post-index-change hook that restages other bytes once, right after init's git add
  printf '#!/bin/sh\n[ -f "%s" ] || exit 0\nrm -f "%s"\ngit update-index --cacheinfo 100644,%s,.wsx.conf\n' $D/arm $D/arm $OTHER > $H/post-index-change; chmod +x $H/post-index-change; touch $D/arm;;
 between_check_and_rm)
  printf '#!/bin/sh\ncase " $* " in *" rm --cached "*|*" apply --cached "*) [ ! -f ../trace ] || %s update-index --cacheinfo 100644,%s,.wsx.conf; %s ls-files --stage -- .wsx.conf > %s/before-rm;; esac\nexec %s "$@"\n' $RG $OTHER $RG $D $RG > $D/bin/git; chmod +x $D/bin/git; PATHX=$D/bin:$PATH;;
 readd_hook)
  # re-adds other bytes whenever the entry has disappeared
  printf '#!/bin/sh\n[ -f "%s" ] || exit 0\n[ -n "$(git ls-files --stage -- .wsx.conf)" ] && exit 0\nrm -f "%s"\ngit update-index --add --cacheinfo 100644,%s,.wsx.conf\n' $D/arm $D/arm $OTHER > $H/post-index-change; chmod +x $H/post-index-change
  touch $D/arm;;
 mode)
  printf '#!/bin/sh\n[ -f "%s" ] || exit 0\nrm -f "%s"\ngit update-index --chmod=+x .wsx.conf\n' $D/arm $D/arm > $H/post-index-change; chmod +x $H/post-index-change; touch $D/arm;;
esac
echo "other blob $OTHER"
PATH=$PATHX "$WSX" init --base-ref develop --workspace workspace/dev --push-remote origin --only notes --apply --json > $D/out.json 2> $D/err
echo "exit $?"
python3 -c "
import json;o=json.load(open('$D/out.json'));print('outcome',o.get('outcome'));print(json.dumps(o.get('refusal') or o.get('error'),indent=1))"
grep -vE 'inferred|default|flag|compared|differs|key |proposed' $D/err | cut -c1-500
[ -f $D/before-rm ] && echo "entry just before init's rm: $(cat $D/before-rm)"
echo "trace: $(cat $D/trace 2>/dev/null)"
echo "armed left: $(ls $D/arm 2>/dev/null)"
echo "entry after: [$(git ls-files --stage -- .wsx.conf)] file: $(ls -la .wsx.conf 2>&1)"
echo "keys: [$(git config --local --get-regexp '^wsx' )]"
