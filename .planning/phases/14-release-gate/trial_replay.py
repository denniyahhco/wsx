#!/usr/bin/env python3
"""Replay DevFlow review cases and verify the Phase 14 trial handoff."""

import argparse
from concurrent.futures import ThreadPoolExecutor, as_completed
from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import sys
import tempfile

sys.dont_write_bytecode = True

from trial_lifecycle import (  # noqa: E402
    BRANCH, DEVFLOW_MERGE, PHASE, SYSTEM_PATH, WORKSPACE, assert_observation,
    create_branch, fixture_env, identity, is_ancestor, outcome, require, run, under,
    unique_commit, write_handoff as write_lifecycle_report,
)
from trial_loss import SETTINGS, file_state, incoming_bytes, local_bytes, report as write_loss_report  # noqa: E402
from trial_states import (  # noqa: E402
    LOCAL_REF, TRACKING_REF, StateFixture, configure_base, devflow_start, new_tip,
    oid, report as write_states_report, seed_base, setup_state, snapshot_base, write_atomic,
)

SOURCE_REVISION = "WSX_PHASE14_DEVFLOW_REVISION"
CANDIDATE = "WSX_PHASE14_TRIAL_CANDIDATE"
NAMESPACE = "refs/remotes/origin/develop"
FETCH_SPEC = f"+refs/heads/develop:{NAMESPACE}"
TRIAL_FILES = ("tracer.json", "lifecycle.json", "states.json", "loss.json",
               "devflow-ci-git-probe.log", "wsx-ci-git-probe.log")
GIT_PROGRAM = Path("/usr/bin/git")
BLOCKS = {"blocked_policy", "blocked_scope", "blocked_measurement"}
HANDOFF_PATH = Path(".planning/phases/14-release-gate/14-DEVFLOW.md")


def digest(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def get_json(path):
    return json.loads(path.read_text())


def receipt_file(directory, attachment):
    require(isinstance(attachment, dict) and
            isinstance(attachment.get("path"), str) and attachment["path"],
            "attachment fields")
    target = (directory / attachment["path"]).resolve()
    require(target != directory and target.is_relative_to(directory), "attachment escapes evidence")
    require(target.is_file(), "required attachment missing")
    require(digest(target) == attachment.get("sha256"), "attachment digest mismatch")
    return target


def artifact(directory, path):
    path = under(path, directory)
    require(path.is_file(), f"missing evidence {path}")
    return {"path": str(path.relative_to(directory)), "sha256": digest(path)}


def git_read(repo, *argv):
    return run([GIT_PROGRAM, *argv], repo, {"PATH": SYSTEM_PATH})["stdout"].strip()


def validate_candidate(repo, candidate, context):
    require(isinstance(candidate, str) and re.fullmatch(r"[0-9a-f]{40}", candidate) is not None,
            "candidate must be a full SHA-1")
    require(str(repo.resolve()) == context["WSX_PHASE14_WORKSPACE"], "candidate repository mismatch")
    require(git_read(repo, "rev-parse", "--path-format=absolute", "--git-common-dir") ==
            context["git_common_dir"], "candidate common directory mismatch")
    require(git_read(repo, "rev-parse", "--verify", f"{candidate}^{{commit}}") == candidate,
            "candidate did not resolve exactly")
    require(context[CANDIDATE] == candidate, "candidate receipt does not match the independently supplied revision")


def outcome_name(receipt):
    payload = receipt.get("json", {})
    return (payload.get("refusal") or payload.get("error") or {}).get("kind") or payload.get("outcome")


def measured(reason, **observations):
    return {"status": "observed", "reason": reason, "observations": observations}


def blocked(status, reason, **observations):
    require(status in BLOCKS and bool(reason), "invalid replay blocker")
    return {"status": status, "reason": reason, "observations": observations}


def git_command(fixture, *argv, cwd=None, check=True):
    fixture.check_scope()
    return run([fixture.git_bin, *argv], cwd or fixture.project, fixture.env, check=check)


def printed_git(fixture, snippets, expected, *, cwd=None):
    """Run an exact emitted sequence once it matches the fixture's allowed argv."""
    space = r"[A-Za-z0-9 _./@+=:'-]+"
    sequence = next((part for part in snippets if part == expected), None)
    require(sequence is not None, f"expected printed recovery command missing: {expected}; got {snippets}")
    require(re.fullmatch(rf"{space}(?: && {space})*", sequence) is not None,
            f"unsafe or non-executable printed recovery: {sequence}")
    require(all(step.startswith("git ") for step in sequence.split(" && ")),
            "only fixture Git commands are allowed")
    path = under(cwd or fixture.project, fixture.root)
    fixture.check_scope()
    receipt = run(["/usr/bin/bash", "-c", sequence], path, fixture.env, check=False)
    receipt["printed"] = sequence
    return receipt


def snippets(receipt):
    return re.findall(r"`([^`\n]+)`", receipt["stderr"])


def local_refs(fixture):
    output = fixture.git("for-each-ref", "--format=%(refname) %(objectname) %(symref)")
    return {line.split()[0]: line.split()[1:] for line in output.splitlines()}


def fetch_fixture(make_fixture, name, extra=False):
    fixture = make_fixture(name)
    seed_base(fixture)
    old_tip = oid(fixture, TRACKING_REF)
    remote_work = fixture.root / "publish"
    fresh = new_tip(fixture, "trial/incoming", remote_work, "remote-advance.txt")
    fixture.git("tag", "trial-incoming-tag", fresh, cwd=remote_work)
    fixture.git("push", "-q", "origin", f"HEAD:{LOCAL_REF}", "refs/tags/trial-incoming-tag",
                cwd=remote_work)
    fixture.git("worktree", "remove", remote_work)
    fixture.git("tag", "-d", "trial-incoming-tag")
    fixture.git("branch", "-D", "trial/incoming")
    # Publishing from a linked checkout may itself advance the tracking ref.
    # Restore the independently sampled pre-publication value for the fetch.
    fixture.git("update-ref", TRACKING_REF, old_tip)
    fixture.git("config", "--replace-all", "remote.origin.fetch",
                "+refs/heads/other:refs/remotes/origin/develop-shadow")
    fixture.git("update-ref", "refs/remotes/origin/develop-shadow", old_tip)
    if extra:
        fixture.git("config", "--add", "remote.origin.fetch",
                    "+refs/heads/develop:refs/remotes/origin/side")
        fixture.git("branch", "trial/victim", old_tip)
        fixture.git("symbolic-ref", "refs/remotes/origin/side", "refs/heads/trial/victim")
    require(old_tip != fresh and oid(fixture, TRACKING_REF) == old_tip and
            oid(fixture, LOCAL_REF, git_dir=fixture.origin) == fresh and
            oid(fixture, "refs/tags/trial-incoming-tag") is None, "invalid fetch contrast")
    return fixture, old_tip, fresh


def fetch_narrow(make_fixture):
    fixture, old, new = fetch_fixture(make_fixture, "narrow-fetch")
    plain = git_command(fixture, "fetch", "--no-tags", "origin", "develop")
    require(oid(fixture, "FETCH_HEAD") == new and oid(fixture, TRACKING_REF) == old,
            "implicit destination did not demonstrate a stale tracking ref")
    before = fixture.refs()
    sync = fixture.wsx("sync")
    outcome(sync, "merged")
    require(oid(fixture, TRACKING_REF) == new and oid(fixture, LOCAL_REF) == new,
            "explicit WSX fetch failed to advance the intended refs")
    return measured("The implicit fetch moved only FETCH_HEAD. WSX advanced exact local and tracking refs.",
                    control=plain, before=before, wsx=sync, after=fixture.refs())


def fetch_isolation(make_fixture):
    observations = {}
    for role in ("wsx", "devflow", "raw_refmap", "raw_tags"):
        fixture, old, new = fetch_fixture(make_fixture, f"isolated-fetch-{role}", extra=True)
        before = local_refs(fixture)
        if role == "wsx":
            result = fixture.wsx("sync")
            outcome(result, "merged")
        elif role == "devflow":
            result = devflow_start(fixture, "develop")
            require(result["exit"] == 0, f"stock DevFlow fetch control did not run: {result}")
        elif role == "raw_refmap":
            result = git_command(fixture, "fetch", "--no-tags", "origin", FETCH_SPEC)
        else:
            result = git_command(fixture, "fetch", "--refmap=", "origin", FETCH_SPEC)
        after = local_refs(fixture)
        require(oid(fixture, TRACKING_REF) == new, "target tracking ref did not advance")
        require(oid(fixture, "refs/remotes/origin/develop-shadow") == old,
                "near-prefix tracking ref moved")
        victim, tag = oid(fixture, "refs/heads/trial/victim"), oid(fixture, "refs/tags/trial-incoming-tag")
        expected = {"raw_refmap": (new, None), "raw_tags": (old, new)}.get(role, (old, None))
        require((victim, tag) == expected, f"{role}: incorrect extra destination or tag outcome")
        observations[role] = {"before": before, "command": result, "after": after}
    return measured("Removing only --refmap= moved the symbolic destination's local target. "
                    "Removing only --no-tags fetched a tag. Current WSX and merged DevFlow preserved both.",
                    **observations)


def symbolic_tracking(make_fixture):
    fixture, old, new = fetch_fixture(make_fixture, "symbolic-tracking")
    fixture.git("branch", "trial/victim", old)
    fixture.git("symbolic-ref", TRACKING_REF, "refs/heads/trial/victim")
    before = local_refs(fixture)
    results = {verb: fixture.wsx(verb) for verb in ("check", "doctor", "init", "sync")}
    for verb in results:
        require(results[verb]["exit"] != 0 and
                outcome_name(results[verb]) in {"integration_ref_symbolic", "symbolic_ref"},
                f"{verb} did not refuse the symbolic integration destination: {results[verb]}")
    require(before == local_refs(fixture), "refusal changed a ref")
    # Switch only the destination's reference kind and agree on every OID before rerunning.
    fixture.git("symbolic-ref", "--delete", TRACKING_REF)
    fixture.git("update-ref", TRACKING_REF, old)
    control = fixture.wsx("sync")
    outcome(control, "merged")
    require(oid(fixture, TRACKING_REF) == new and oid(fixture, "refs/heads/trial/victim") == old,
            "direct tracking contrast did not retain the victim")
    return measured("WSX refused the symbolic tracking ref without moving any refs; a direct ref synced safely.",
                    before=before, refused=results, direct_control=control, after=local_refs(fixture))


def shadowed_refs(make_fixture):
    fixture, old, new = fetch_fixture(make_fixture, "shadowed-refs")
    fixture.git("fetch", "--no-tags", "--refmap=", "origin", FETCH_SPEC)
    fixture.git("tag", "origin/develop", old)
    fixture.git("tag", "develop", old)
    short = git_command(fixture, "rev-parse", "--verify", "origin/develop^{commit}")
    exact = git_command(fixture, "rev-parse", "--verify", f"{TRACKING_REF}^{{commit}}")
    require(short["stdout"].strip() == old and exact["stdout"].strip() == new,
            "tag did not shadow the short revision in the control")
    result = fixture.wsx("sync")
    outcome(result, "merged")
    require(result["json"]["integration"]["tip"] == new and
            is_ancestor(fixture, new, WORKSPACE) and oid(fixture, "refs/tags/origin/develop") == old,
            "WSX chose the shadow tag or moved it")
    return measured("A tag won the short-name lookup, but WSX used the exact integration ref and merged the new tip.",
                    bare_control=short, exact=exact, wsx=result)


def literal_at(make_fixture):
    fixture = make_fixture("literal-at")
    fixture.git("update-ref", "refs/heads/@", LOCAL_REF)
    branch_tip = oid(fixture, "refs/heads/@")
    head = oid(fixture, "HEAD")
    require(branch_tip != head, "control must distinguish literal @ from HEAD")
    control = git_command(fixture, "rev-parse", "@")
    require(control["stdout"].strip() == head, "raw @ control did not select HEAD")
    before = fixture.refs()
    result = fixture.wsx("new", "--no-sync", "@")
    after = fixture.refs()
    require(oid(fixture, "refs/heads/@") == branch_tip and oid(fixture, "HEAD") == head,
            f"WSX ran a branch-selecting command on the wrong ref: {result}")
    if result["exit"] == 0:
        created = under(result["json"]["worktree"], fixture.root)
        require(fixture.git("symbolic-ref", "HEAD", cwd=created) == "refs/heads/@",
                "created worktree did not hold literal ref")
    else:
        require(before == after, "literal-name refusal changed a ref")
    return measured("Raw Git treated @ as HEAD. The WSX contrast preserved exact literal branch and workspace refs.",
                    control=control, before=before, wsx=result, after=after)


def literal_unicode(make_fixture):
    fixture, old, _ = fetch_fixture(make_fixture, "literal-unicode")
    name = "alternate\u00a0"
    ref = "refs/heads/" + name
    holder = fixture.root / "unicode-holder"
    fixture.git("worktree", "add", "-q", "-b", name, holder, old)
    fixture.git("push", "-q", "origin", f"HEAD:{ref}", cwd=holder)
    fixture.git("update-ref", "refs/remotes/origin/" + name, old)
    advancer = fixture.root / "advance-unicode"
    fixture.git("worktree", "add", "-q", "-b", "trial/unicode-advance", advancer, ref)
    fixture.write("alternate-advance.txt", "incoming unicode branch\n", advancer)
    incoming = fixture.commit("advance unicode ref", "alternate-advance.txt", cwd=advancer)
    fixture.git("push", "-q", "origin", f"HEAD:{ref}", cwd=advancer)
    fixture.git("config", "wsx.baseRef", name)
    result = fixture.wsx("sync")
    outcome(result, "merged")
    status = result["json"]["local_integration"][0]
    require(status["branch"] == name and status["worktree"] == str(holder) and
            status["status"] == "stale_checked_out" and oid(fixture, ref) == old and
            result["json"]["integration"]["tip"] == incoming, "Unicode holder name was lost")
    return measured("WSX preserved the Unicode suffix while identifying the checked-out stale branch.",
                    byte_name=name.encode().hex(), wsx=result)


def exact_drop_recovery(make_fixture):
    fixture = make_fixture("drop-recovery")
    before = configure_base(fixture, "diverged")
    start = devflow_start(fixture, "develop")
    require(start["exit"] == 1 and "have diverged" in start["stderr"], "no diverged-base refusal")
    refs = local_refs(fixture)
    result = printed_git(fixture, snippets(start), f"git branch -f develop {TRACKING_REF}")
    after = local_refs(fixture)
    changed = [key for key in refs if refs[key] != after.get(key)]
    require(result["exit"] == 0 and changed == [LOCAL_REF] and
            refs.keys() == after.keys() and oid(fixture, "HEAD") == before["workspace"],
            "merged drop advice changed more than the synthetic chosen branch")
    return measured("Current DevFlow prints a confined branch move in place of resetting the checkout.",
                    devflow=start, printed=result, before=refs, after=after)


def held_recovery(make_fixture):
    results = {}
    for state in ("held_elsewhere", "stale_holder"):
        fixture = make_fixture(f"recovery-{state}")
        before = configure_base(fixture, state)
        start = devflow_start(fixture, "develop")
        require(start["exit"] == 1 and "is checked out" in start["stderr"], "wrong holder refusal")
        attempt = []
        if state == "stale_holder":
            attempt.append(printed_git(fixture, snippets(start), "git worktree prune"))
            attempt.append(printed_git(fixture, snippets(start), "git switch develop"))
            if attempt[-1]["exit"] == 0:
                attempt.append(printed_git(fixture, snippets(start), f"git merge --ff-only {TRACKING_REF}"))
        else:
            attempt.append(printed_git(fixture, snippets(start), f"git merge --ff-only {TRACKING_REF}",
                                       cwd=fixture.root / "base-holder"))
            require(attempt[-1]["exit"] == 0, "holder merge recovery failed")
        after = snapshot_base(fixture)
        if attempt[-1]["exit"] == 0:
            require(after["local"] == before["origin_tip"] and after["workspace"] == before["workspace"],
                    "printed recovery changed the wrong ref")
        results[state] = {"before": before, "devflow": start, "printed": attempt, "after": after}
    return measured("Executed both current printed holder recovery paths in their actual worktrees. "
                    "The receipt retains each command exit and resulting ref.", **results)


def printed_fetch(make_fixture):
    fixture, old, new = fetch_fixture(make_fixture, "printed-fetch", extra=True)
    lock = fixture.project / ".git/refs/heads/develop.lock"
    lock.touch(exist_ok=False)
    try:
        start = devflow_start(fixture, "develop")
    finally:
        lock.unlink()
    require(start["exit"] == 1 and "behind" in start["stderr"], "ref lock did not force a stale-base refusal")
    before = local_refs(fixture)
    expected = (f"git fetch --no-tags --refmap= origin '{FETCH_SPEC}' && git checkout develop "
                f"&& git merge --ff-only {TRACKING_REF}")
    result = printed_git(fixture, snippets(start), expected)
    after = local_refs(fixture)
    changed = [key for key in before if before[key] != after.get(key)]
    require(result["exit"] == 0 and oid(fixture, LOCAL_REF) == new and
            oid(fixture, "refs/heads/trial/victim") == old and
            changed == [LOCAL_REF] and before.keys() == after.keys(),
            "the literal printed fetch changed a non-target ref or failed")
    return measured("The emitted full recovery chain fetched and fast-forwarded only the intended branch.",
                    devflow=start, before=before, printed=result, after=after)


def run_start_unselected(fixture, *base_args):
    fixture.check_scope()
    return run([fixture.bin / "devflow", "start", "--phase", PHASE, "--mode", "auto",
                "--until", "plan", "--agent", "codex", *base_args, fixture.project],
               fixture.project, fixture.env, check=False, limit=55)


def preserve_named_base(make_fixture):
    fixture = make_fixture("named-base-recovery")
    seed_base(fixture)
    fixture.git("switch", "-q", "-c", "trial-base", "develop")
    fixture.git("push", "-q", "-u", "origin", "trial-base")
    fixture.write("devflow.toml", 'base_branch = "trial-base"\n')
    mine = (fixture.project / "devflow.toml").read_bytes()
    incoming = fixture.root / "named-incoming"
    fixture.git("worktree", "add", "-qb", "trial/advance", incoming, "trial-base")
    fixture.write("devflow.toml", 'base_branch = "develop"\n', incoming)
    fixture.git("add", "--force", "--", "devflow.toml", cwd=incoming)
    fresh = fixture.commit("publish a different tracked settings file", cwd=incoming)
    fixture.git("push", "-q", "origin", "HEAD:refs/heads/trial-base", cwd=incoming)
    fixture.git("worktree", "remove", incoming)
    start = run_start_unselected(fixture)
    words = snippets(start)
    require(start["exit"] == 1 and "--base trial-base" in words and
            "move `devflow.toml` out" in start["stderr"] and "base_branch" in start["stderr"],
            "current start did not preserve its selected base in recovery advice")
    saved = fixture.root / "devflow.toml.saved"
    (fixture.project / "devflow.toml").rename(saved)
    action = next((word for word in words if word in {
        "git merge --ff-only refs/remotes/origin/trial-base",
        "git -C . merge --ff-only refs/remotes/origin/trial-base",
    }), None)
    require(action is not None, "stale-base refusal did not give a runnable merge")
    merge = printed_git(fixture, words, action)
    require(merge["exit"] == 0 and saved.read_bytes() == mine, "printed merge did not preserve saved bytes")
    retry = run_start_unselected(fixture, *"--base trial-base".split())
    observer = get_json(fixture.root / "agent.json") if (fixture.root / "agent.json").is_file() else None
    require(retry["exit"] == 0 and fresh == oid(fixture, "refs/heads/trial-base"),
            f"real retry did not start on the fixed base: {retry}")
    assert_observation(fixture, observer, fixture.project / f".worktrees/phase-{PHASE}", BRANCH, fresh)
    return measured("The merged refusal warned about settings and preserved the selected base after the actual retry.",
                    initial=start, move_aside={"path": str(saved), "hex": mine.hex()},
                    printed_merge=merge, retry=retry, observation=observer)


def init_prep(fixture):
    fixture.git("remote", "set-head", "origin", "develop")
    fixture.git("rm", "--", ".wsx.conf")
    fixture.commit("prepare an uninitialized workspace")
    fixture.git("config", "--local", "--remove-section", "wsx")
    return ["init", "--workspace", WORKSPACE, "--preset", "gsd"]


def init_concurrent(make_fixture):
    results = {}
    for role in ("hook", "control"):
        fixture = make_fixture(f"concurrent-init-{role}")
        args = init_prep(fixture)
        settings = fixture.project / "devflow.toml"
        before = settings.read_bytes()
        preview = fixture.wsx(*args)
        outcome(preview, "ready")
        if role == "hook":
            hook = fixture.root / "empty-hooks/post-commit"
            hook.write_text("#!/bin/sh\nprintf '\\n# synthetic concurrent edit\\n' >> devflow.toml\n")
            hook.chmod(0o700)
        command = fixture.wsx(*args, "--apply")
        outcome(command, "applied")
        after = settings.read_bytes()
        expected = before + b"\n# synthetic concurrent edit\n" if role == "hook" else before
        require(after == expected and (fixture.project / ".wsx.conf").is_file(),
                f"concurrent init changed settings unexpectedly: {role}")
        results[role] = {"before_hex": before.hex(), "after_hex": after.hex(),
                         "preview": preview, "apply": command, "setup": setup_state(fixture)}
    return measured("WSX init applied its manifest while preserving the concurrent hook edit to DevFlow settings.",
                    **results)


def staged_rename(make_fixture):
    fixture = make_fixture("staged-rename")
    args = init_prep(fixture)
    fixture.write("rename-source.txt", "synthetic changed ignore rule\n")
    fixture.commit("seed the rename source", "rename-source.txt")
    fixture.git("mv", "--force", "--", "rename-source.txt", ".gitignore")
    before = setup_state(fixture)
    command = fixture.wsx(*args, "--apply")
    after = setup_state(fixture)
    require("rename-source.txt" in before["status"] and ".gitignore" in before["status"] and
            command["exit"] != 0 and before == after, "staged rename was not preserved on refusal")
    return measured("WSX init refused and the staged rename and refs remained unchanged.",
                    before=before, wsx=command, after=after)


def directory_probes(make_fixture):
    fixture = make_fixture("real-ignore-directories")
    paths = (".worktrees/phase-dir/file.txt", "sub/.devflow/notes.txt",
             "café/.devflow/x.txt", "sub/.planning/state.json")
    rules = "*\n!*/\n!*.txt\n!/.gitignore\n!/.wsx.conf\n"
    fixture.write(".gitignore", rules)
    fixture.commit("exercise an ignore whitelist against real directories", ".gitignore")
    for path in paths:
        fixture.write(path, f"synthetic actual directory entry {path}\n")
    fixture.git("add", "--force", "--", paths[0])
    fixture.commit("track a generated worktree path intentionally")
    probes = {name: git_command(fixture, "check-ignore", "--verbose", "--no-index", "--", name,
                                check=False) for name in paths}
    require(all((fixture.project / name).parent.is_dir() for name in paths) and
            fixture.git("ls-files", "--", paths[0]) == paths[0],
            "ignore probes did not exercise real generated paths")
    git_status = git_command(fixture, "status", "--porcelain=v1", "-z", "--untracked-files=all")
    devflow = run([fixture.bin / "devflow", "doctor", "--json", fixture.project],
                  fixture.project, fixture.env, check=False)
    wsx = fixture.wsx("doctor")
    return blocked("blocked_scope",
                   "The real ignore and doctor probes are retained. Classification of generated "
                   "DevFlow and GSD files belongs to the DevFlow setup policy.",
                   rules=rules, probes=probes, git_status=git_status, devflow=devflow, wsx=wsx)


def linked_doctor(make_fixture):
    fixture = make_fixture("linked-doctor")
    _, child = create_branch(fixture)
    primary = fixture.wsx("doctor")
    linked = run([fixture.bin / "wsx", "doctor", "--json"], child, fixture.env, check=False)
    linked["json"] = json.loads(linked["stdout"])
    require(linked["exit"] == primary["exit"] and linked["json"] == primary["json"],
            "linked doctor did not diagnose the same repository")
    return measured("The configured repository produced the same WSX doctor result from both worktrees.",
                    primary=primary, linked=linked)


def workspace_removal(make_fixture):
    fixture = make_fixture("printed-worktree-recovery")
    _, checkout = create_branch(fixture)
    tip = unique_commit(fixture, checkout)
    fixture.git("worktree", "remove", checkout)
    update = fixture.wsx("update", BRANCH)
    require(update["exit"] == 1 and outcome_name(update) == "not_checked_out", "wrong update refusal")
    fix = update["json"]["refusal"]["fix"]
    require(fix == f"wsx new {BRANCH}", f"unexpected printed worktree recovery: {fix}")
    recovery = run(["/usr/bin/bash", "-c", fix], fixture.project, fixture.env)
    require(fixture.git("rev-parse", "HEAD", cwd=checkout) == tip and checkout.is_dir(),
            "printed reattachment did not preserve the old work")
    return measured("Ran the printed WSX reattachment command and recovered the exact branch tip.",
                    refused=update, recovery=recovery, after=fixture.refs())


def planning_merge_noop(make_fixture):
    fixture = make_fixture("planning-merge-noop")
    seed_base(fixture)
    fixture.git("switch", "-q", "develop")
    fixture.git("branch", "main")
    fixture.git("rm", "-r", "--", ".planning")
    tip = fixture.commit("remove planning from develop")
    fixture.git("push", "-q", "origin", "develop")
    # With an explicit or configured base, init takes a different refusal
    # path. Remove the synthetic settings and other local planning candidates.
    (fixture.project / "devflow.toml").rename(fixture.root / "devflow.toml.saved")
    for ref in fixture.git("for-each-ref", "--format=%(refname)", "refs/heads/workspace").splitlines():
        fixture.git("update-ref", "-d", ref)
    argv = [fixture.bin / "devflow", "init", fixture.project]
    before = run(argv, fixture.project, fixture.env, check=False)
    emitted = snippets(before) + re.findall(r"`([^`\n]+)`", before["stdout"])
    if "git merge refs/heads/main" not in emitted:
        return blocked("blocked_measurement",
                       "Merged DevFlow did not emit the historical merge command on this fixture. "
                       "The exact refusal and measured source/destination refs are retained.",
                       devflow=before, refs=fixture.refs())
    action = printed_git(fixture, emitted, "git merge refs/heads/main")
    after = run(argv, fixture.project, fixture.env, check=False)
    require(action["exit"] == 0 and fixture.git("rev-parse", "HEAD") == tip and
            before["exit"] != 0 and after["exit"] != 0 and
            not (fixture.project / ".planning/config.json").exists(),
            "the historical no-op command did not reproduce")
    return measured("The printed Git merge exited successfully without restoring any planning files. "
                    "Workspace declaration setup does not restore DevFlow planning history.",
                    devflow=before, printed=action, after=after, refs=fixture.refs())


def scope_submodule(make_fixture):
    outcomes = {}
    for role in ("default", "disabled"):
        fixture = make_fixture(f"submodule-{role}")
        source = fixture.root / "submodule-source"
        origin = fixture.root / "submodule-origin.git"
        run([fixture.git_bin, "init", "-q", "-b", "main", source], fixture.root, fixture.env)
        run([fixture.git_bin, "init", "-q", "--bare", "--initial-branch=main", origin],
            fixture.root, fixture.env)
        fixture.write("README.md", "submodule initial content\n", source)
        old = fixture.commit("seed submodule", "README.md", cwd=source)
        fixture.git("remote", "add", "origin", origin, cwd=source)
        fixture.git("push", "-q", "origin", "main", cwd=source)
        author = fixture.root / "submodule-author"
        fixture.git("worktree", "add", "-q", "-b", "trial/submodule-integration", author, LOCAL_REF)
        fixture.git("submodule", "add", "--quiet", origin, "component", cwd=author)
        fixture.commit("add fixture submodule", cwd=author)
        fixture.git("push", "-q", "origin", f"HEAD:{LOCAL_REF}", cwd=author)
        outcome(fixture.wsx("sync"), "merged")
        fixture.git("submodule", "update", "--init", "--", "component")
        component = under(fixture.project / "component", fixture.root)
        require(fixture.git("remote", "get-url", "--all", "origin", cwd=component) == str(origin),
                "fixture nested fetch origin escaped scratch")
        nested_before = fixture.git("rev-parse", "refs/remotes/origin/main", cwd=component)
        require(nested_before == old, "old nested tracking ref was not established")
        fixture.write("README.md", "submodule incoming content\n", source)
        new = fixture.commit("advance submodule", "README.md", cwd=source)
        fixture.git("push", "-q", "origin", "main", cwd=source)
        fixture.git("update-index", "--cacheinfo", f"160000,{new},component", cwd=author)
        fixture.commit("advance integration submodule pointer", cwd=author)
        fixture.git("push", "-q", "origin", f"HEAD:{LOCAL_REF}", cwd=author)
        if role == "disabled":
            fixture.git("config", "fetch.recurseSubmodules", "false")
        action = fixture.wsx("sync")
        outcome(action, "merged")
        nested_after = fixture.git("rev-parse", "refs/remotes/origin/main", cwd=component)
        require(nested_after in (old, new), "nested tracking ref moved to an unexpected object")
        outcomes[role] = {"before": nested_before, "incoming": new, "after": nested_after,
                          "origin": str(origin), "wsx": action}
    if outcomes["default"]["after"] == outcomes["default"]["incoming"]:
        require(outcomes["disabled"]["after"] == outcomes["disabled"]["before"],
                "disabling submodule recursion did not isolate the nested tracking ref")
        return measured("WSX sync's default Git fetch also advanced the configured submodule tracking ref. "
                        "Setting fetch.recurseSubmodules=false preserved it in the control.", **outcomes)
    return measured("The scratch submodule tracking refs stayed unchanged in both tested Git configurations.",
                    **outcomes)


LIVE_PROBES = {
    fn.__name__: fn for fn in (
        fetch_narrow, fetch_isolation, symbolic_tracking, shadowed_refs, literal_at, literal_unicode,
        exact_drop_recovery, held_recovery, printed_fetch, preserve_named_base, init_concurrent,
        staged_rename, directory_probes, linked_doctor, workspace_removal, planning_merge_noop,
        scope_submodule,
    )
}
REFERENCE_PROBES = {
    "loss_detached": ("loss.json", ["detached_switch", "land_fast_forward"], "blocked_policy",
                      "Raw Git switches replace both files. WSX does not switch an existing caller checkout "
                      "and its merge collision separately blocks adoption."),
    "loss_merge": ("loss.json", [f"{verb}_{history}" for verb in ("sync", "update", "land")
                                 for history in ("fast_forward", "diverged")], "blocked_policy",
                   "All six WSX merges replaced both ignored settings files with success exits."),
    "loss_replay": ("loss.json", ["add_then_delete_replay"], "blocked_scope",
                    "Raw Git removed both settings during replay. These WSX verbs merge tip trees and "
                    "do not replay intermediate commits."),
    "base_missing": ("states.json", ["missing", "origin_only", "offline"], "observed",
                     "Cached origin-only can sync in WSX while DevFlow needs a local branch. A missing "
                     "or uncached origin-only tracking ref needs an explicit prerequisite fetch."),
    "planning_origin_only": ("states.json", ["origin_only", "plain/init_preview", "plain/init_apply"],
                             "blocked_scope", "Selection of a branch based on committed GSD planning "
                             "files is DevFlow setup policy. WSX resolves the workspace declaration setup."),
}
SCOPE_REASONS = {
    "scope_gsd_ignore_newline": "WSX initialization writes .wsx.conf and WSX config. It does not add "
                               "rules to the GSD-owned .gsd/.gitignore.",
    "scope_deleted_base_notice": "The deleted-base notice belongs to DevFlow's per-run accounting "
                                 "and does not pass through WSX's request/result interface.",
    "scope_changed_reviewers": "The changed-reviewers approval shortcut belongs to DevFlow's gate and wait contracts.",
    "scope_wait_aborted": "The workflow_aborted event and its stage are DevFlow wait accounting.",
    "scope_start_rollback": "WSX new uses a dedicated linked worktree. It has no equivalent of a failed "
                            "DevFlow --no-worktree start restoring the primary checkout.",
    "scope_wait_stage": "The missing finish/resume stage belongs to DevFlow wait event serialization.",
    "scope_git_reader_verb": "The diagnosed verb label is from DevFlow's private git_read helper. "
                             "No WSX caller consumes that error.",
    "scope_discard_settings": "DevFlow discard interprets per-checkout devflow.toml and its run's "
                              "recorded base. WSX rm does not interpret that file.",
    "scope_comment": "This issue attaches a doc comment to the wrong internal DevFlow test.",
    "scope_init_retry": "The merged retry change removed an obsolete DevFlow init command. "
                        "Resolving DevFlow settings and choosing its GSD base stay in DevFlow.",
    "scope_old_git": "The review's Git 2.48–2.49 assertion lies below WSX's 2.55 floor and was "
                     "not verified by the author. The measured trial used the actual lane Git.",
    "scope_operations_doc": "The missing --base hint is in DevFlow's OPERATIONS.md.",
}


def verify_inventory(inventory):
    keys = ("tracer", "lifecycle", "base_states", "setup", "chain", "loss", "settings_paths")
    for key in keys:
        data = inventory.get(key)
        require(isinstance(data, list) and data and all(isinstance(x, str) for x in data)
                and len(set(data)) == len(data), f"invalid independent inventory {key}")
    require(inventory.get("schema_version") == 1, "unexpected inventory schema")
    cases = inventory.get("cases")
    assets = inventory.get("assets")
    require(isinstance(cases, list) and len(cases) == 64 and
            all(isinstance(row, dict) and all(row.get(key) for key in
                ("id", "source", "historical", "probe", "expected")) for row in cases)
            and len({row["id"] for row in cases}) == len(cases), "invalid independent issue roster")
    for issue, count in ((658, 17), (659, 10), (661, 15)):
        require({row["id"] for row in cases if row["id"].startswith(f"{issue}.")} ==
                {f"{issue}.{number:02}" for number in range(1, count + 1)}, f"incorrect issue roster {issue}")
    require(isinstance(assets, list) and len(assets) == 9 and
            len({row["id"] for row in assets}) == len(assets) and
            all(all(row.get(key) for key in ("id", "rationale", "owner", "source", "probe", "disposition"))
                and row["disposition"] in {"covered", "port", "drop"} for row in assets),
            "invalid independent spike roster")
    return inventory


def verify_run_identity(directory, context):
    require(directory.stat().st_mode & 0o077 == 0 and directory.stat().st_uid == os.getuid() and
            context["run_id"] == directory.name and context["WSX_PHASE14_EVIDENCE"] == str(directory),
            "run directory identity or ownership")
    for key in ("WSX_PHASE14_WORKSPACE", "WSX_PHASE14_EVIDENCE",
                "WSX_PHASE14_DEVFLOW_ROOT", CANDIDATE):
        require(os.environ.get(key) == context[key], f"run descriptor disagrees with expected {key}")
    checkout = Path.cwd().resolve()
    require(str(checkout) == context["phase_worktree"] and
            git_read(checkout, "symbolic-ref", "HEAD") == context["authorized_phase_ref"] and
            git_read(checkout, "rev-parse", "--path-format=absolute", "--git-common-dir") ==
            context["git_common_dir"], "wrong Phase 14 worktree")
    validate_candidate(Path(context["WSX_PHASE14_WORKSPACE"]), context[CANDIDATE], context)


@contextmanager
def replay_fixtures(directory, context):
    verify_run_identity(directory, context)
    env = {"PATH": SYSTEM_PATH}
    source = Path(context["WSX_PHASE14_DEVFLOW_ROOT"])
    revision = context[SOURCE_REVISION]
    require(git_read(source, "rev-parse", "HEAD") == revision, "DevFlow revision changed")
    run([GIT_PROGRAM, "merge-base", "--is-ancestor", DEVFLOW_MERGE, revision], source, env)
    scratch = Path(os.environ["TMPDIR"]).resolve(strict=True)
    build = Path((directory / "candidate-build-root").read_text().strip()).resolve(strict=True)
    wsx = under(build / "target/debug/wsx", scratch)
    devflow = Path(shutil.which("devflow")).resolve(strict=True)
    tools = {
        "git": identity(GIT_PROGRAM, Path.cwd(), env),
        "git_exec_path": git_read(Path.cwd(), "--exec-path"),
        "candidate_wsx": identity(wsx, Path.cwd(), env),
        "installed_devflow": identity(devflow, Path.cwd(), env),
    }
    require(f"({revision}, clean)" in tools["installed_devflow"]["version"],
            "installed DevFlow source is unverified")
    tracer = get_json(directory / "tracer.json")
    require(tracer["context"] == context and
            all(tracer["tools"][key] == value for key, value in tools.items()), "trial tool identity changed")
    with tempfile.TemporaryDirectory(prefix="wsx-phase14-replay-", dir=scratch) as parent:
        root = Path(parent).resolve()
        seed = root / "snapshot"
        bin_dir = root / "bin"
        bin_dir.mkdir()
        seed_env = fixture_env(root, bin_dir)
        run([GIT_PROGRAM, "clone", "-q", "--single-branch", "--no-tags", "--no-local",
             "--no-checkout", source, seed], root, seed_env, limit=180)
        require(git_read(seed, "rev-parse", "HEAD") == revision and
                git_read(seed, "rev-parse", "--is-shallow-repository") == "false", "wrong full DevFlow seed")

        def make_fixture(name):
            return StateFixture(root / name, seed, revision, GIT_PROGRAM, devflow, wsx)

        yield make_fixture, tools


def execute_probe(key, make_fixture, directory):
    if key in LIVE_PROBES:
        try:
            result = LIVE_PROBES[key](make_fixture)
        except (RuntimeError, OSError, ValueError) as error:
            result = blocked("blocked_measurement", f"{key}: {error}",
                             task="The replay did not produce a confirmed positive result.")
    elif key in REFERENCE_PROBES:
        file, ids, status, reason = REFERENCE_PROBES[key]
        reference = get_json(directory / file)
        rows = reference.get("base_states", []) + reference.get("setup", []) + reference.get("cases", [])
        require(set(ids) <= {row["id"] for row in rows}, f"missing matching evidence for {key}")
        observations = {"reference_ids": ids, "reference": artifact(directory, directory / file)}
        result = measured(reason, **observations) if status == "observed" else blocked(status, reason, **observations)
    else:
        require(key in SCOPE_REASONS, f"unknown replay probe {key}")
        result = blocked("blocked_scope", SCOPE_REASONS[key], attribution="Numbered DevFlow issue source")
    print(f"{key}: {result['status']}", flush=True)
    return result


def replay(args):
    inventory = verify_inventory(get_json(args.inventory))
    directory = Path(os.environ["WSX_PHASE14_EVIDENCE"]).resolve(strict=True)
    context = get_json(directory / "run.json")
    out = under(args.out, directory)
    evidence = {name: artifact(directory, directory / name) for name in TRIAL_FILES}
    probes = sorted({case["probe"] for case in inventory["cases"]})
    with replay_fixtures(directory, context) as (make_fixture, tools):
        owned = directory / "review-probes"
        owned.mkdir(mode=0o700, exist_ok=True)
        require(under(owned, directory) == owned, "review probe output directory is symlinked")
        results = {}
        requested = set(args.refresh or probes)
        require(requested <= set(probes), "refresh requests an unknown probe")
        if args.refresh:
            previous = get_json(out)
            require(previous["context"] == context and previous["tools"] == tools and
                    previous["inventory_sha256"] == digest(args.inventory) and
                    previous["attachments"] == evidence, "cannot refresh stale replay inputs")
            for row in previous["cases"]:
                key = row["probe"]
                if key not in requested:
                    item = get_json(receipt_file(directory, row["evidence"]))
                    require(item["id"] == key and item["candidate"] == context[CANDIDATE],
                            "previous replay probe provenance")
                    results[key] = {"status": item["status"], "reason": item["reason"],
                                    "evidence": row["evidence"]}
        with ThreadPoolExecutor(max_workers=3) as pool:
            futures = {pool.submit(execute_probe, key, make_fixture, directory): key
                       for key in sorted(requested)}
            for future in as_completed(futures):
                key = futures[future]
                result = future.result()
                name = owned / (key + ".json")
                write_atomic(name, {"id": key, "candidate": context[CANDIDATE], **result})
                results[key] = {
                    "status": result["status"], "reason": result["reason"],
                    "evidence": artifact(directory, name),
                }
        cases = [{**case, **results[case["probe"]]} for case in inventory["cases"]]
        measured_merge = git_read(Path(context["WSX_PHASE14_DEVFLOW_ROOT"]), "rev-parse",
                                  f"{DEVFLOW_MERGE}^2")
        assets = []
        for item in inventory["assets"]:
            key = item["probe"]
            ref = {"status": "observed", "evidence": {"path": out.name, "case_set": True}}
            if key != "issue_ledger":
                ref = results[key]
            if item["disposition"] == "covered" and ref["status"] == "blocked_measurement":
                assets.append({**item, "disposition": "port",
                               "rationale": f"Coverage remains unverified. {ref['reason']}",
                               "evidence": ref["evidence"]})
            else:
                assets.append({**item, "evidence": ref["evidence"]})
        write_atomic(out, {
            "candidate": context[CANDIDATE], "context": context, "tools": tools,
            "devflow_pr": {
                "number": 665, "merge_commit": DEVFLOW_MERGE, "reviewed_head": measured_merge,
                "fixed_items": ["661.02", "661.13", "661.14", "662.WR-83", "662.WR-85"],
                "current_open_loss_items": ["661.01", "661.03"],
            },
            "inventory_sha256": digest(args.inventory), "attachments": evidence,
            "cases": cases, "assets": assets,
        })
    print(f"replay: {len(cases)} review items, {len(assets)} asset dispositions and {len(probes)} probe records")


SCENARIO_PROBES = {
    "sync::isolated_fetch_with_symbolic_destination::rust": "fetch_isolation",
    "sync::stale_checked_out_integration::rust": "held_recovery",
    "sync::stale_checked_out_integration::oracle": "held_recovery",
    "sync::untracked_would_be_overwritten::rust": "unignored_collision",
    "sync::untracked_would_be_overwritten::oracle": "unignored_collision",
    "check::feature_worktree::rust": "linked_doctor",
    "check::feature_worktree::oracle": "linked_doctor",
}
RED_SCENARIO = "sync::isolated_fetch_with_symbolic_destination::rust"


def check_nextest_log(path, name, *, failing=False):
    contents = path.read_text()
    require(f"-E test(={name})" in contents, f"{name}: exact selector was not recorded")
    pattern = r"(?m)^\s*" + ("FAIL" if failing else "PASS") + r"\s+\[[^\]]+\]\s+(?:\(\d+/\d+\)\s+)?\S+\s+" + re.escape(name) + r"\s*$"
    require(re.search(pattern, contents) is not None, f"{name}: exact nextest result is missing")
    if failing:
        require("refs/heads/victim" in contents and "isolated_fetch_with_symbolic_destination" in contents,
                "negative nextest selector did not fail on the expected ref")
    else:
        require("check.sh: test OK" in contents, f"{name}: repository check did not record success")


def log_receipts(args):
    directory = args.evidence_dir.resolve(strict=True)
    inventory = verify_inventory(get_json(args.inventory))
    logs = {}
    for name, probe in SCENARIO_PROBES.items():
        path = directory / "replay-nextest" / (name + ".log")
        check_nextest_log(path, name)
        logs[name] = {"probe": probe, "argv": ["scripts/check.sh", "test", "-E", f"test(={name})"],
                      "exit": 0, "log": artifact(directory, path)}
    red = directory / "replay-nextest" / (RED_SCENARIO + ".red.log")
    red_exit_file = red.with_suffix(".exit")
    red_exit = int(red_exit_file.read_text().strip())
    require(red_exit != 0, "negative nextest selector returned success")
    check_nextest_log(red, RED_SCENARIO, failing=True)
    receipts = {
        "inventory_sha256": digest(args.inventory),
        "context": get_json(directory / "run.json"),
        "tested_base": git_read(Path.cwd(), "rev-parse", "HEAD"),
        "test_inputs": {name: digest(Path(name)) for name in
                        ("tests/harness/sync.rs", "tests/harness/check.rs", "tests/harness/scenario.rs")},
        "scenarios": logs,
        "failing_direction": {"selector": RED_SCENARIO, "exit": red_exit,
                              "log": artifact(directory, red),
                              "exit_file": artifact(directory, red_exit_file)},
    }
    require(inventory["base_states"], "empty inventory")
    write_atomic(directory / "scenario-runs.json", receipts)


def verify_scenarios(directory, inventory_path):
    receipts = get_json(directory / "scenario-runs.json")
    replay = get_json(directory / "replay.json")
    require(receipts["context"] == replay["context"] and
            receipts["inventory_sha256"] == replay["inventory_sha256"] == digest(inventory_path),
            "scenario provenance does not match replay")
    require(set(receipts["scenarios"]) == set(SCENARIO_PROBES), "missing replay-specific named scenarios")
    for name, probe in SCENARIO_PROBES.items():
        row = receipts["scenarios"][name]
        require(row["probe"] == probe and row["exit"] == 0 and
                row["argv"] == ["scripts/check.sh", "test", "-E", f"test(={name})"],
                f"{name}: mismatched invocation, result or replay case")
        check_nextest_log(receipt_file(directory, row["log"]), name)
    red = receipts["failing_direction"]
    require(red["selector"] == RED_SCENARIO and red["exit"] != 0 and
            int(receipt_file(directory, red["exit_file"]).read_text().strip()) == red["exit"],
            "invalid named failing direction")
    check_nextest_log(receipt_file(directory, red["log"]), red["selector"], failing=True)
    loss = get_json(directory / "loss.json")
    require(set(loss["adoption_blockers"]) == {"sync", "update", "land"} and
            all(row["verdict"] == "blocked_silent_loss" and row["lost_paths"]
                for row in loss["cases"] if row["operation"] in {"sync", "update", "land"}
                and row["settings_ignored"]), "policy-bound reproducer was lost")
    return len(receipts["scenarios"])


def identified(rows, expected, label):
    require(isinstance(rows, list) and all(isinstance(row, dict) and isinstance(row.get("id"), str)
                                           and row["id"] for row in rows), f"{label}: invalid rows")
    identifiers = [row["id"] for row in rows]
    require(len(identifiers) == len(set(identifiers)), f"{label}: duplicate IDs")
    require(set(identifiers) == set(expected), f"{label}: missing or extra IDs")
    return {row["id"]: row for row in rows}


def command(value, label):
    require(isinstance(value, dict) and type(value.get("exit")) is int and
            isinstance(value.get("argv"), list) and value["argv"] and
            all(isinstance(arg, str) and arg for arg in value["argv"]) and
            isinstance(value.get("cwd"), str) and value["cwd"].startswith("/") and
            all(isinstance(value.get(field), str) for field in ("stdout", "stderr")),
            f"{label}: missing observed invocation or exit")


def check_trial_receipts(data, inventory):
    tracer, lifecycle, states, loss = (data[name] for name in ("tracer", "lifecycle", "states", "loss"))
    context = data["replay"]["context"]
    require(all(document["context"] == context for document in (tracer, lifecycle, states, loss)),
            "trial receipt candidate mismatch")
    tools = data["replay"]["tools"]
    require(set(tools) == {"git", "git_exec_path", "candidate_wsx", "installed_devflow"} and
            isinstance(tools["git_exec_path"], str) and tools["git_exec_path"].startswith("/"),
            "missing replay tool provenance")
    for tool in ("git", "candidate_wsx", "installed_devflow"):
        info = tools[tool]
        require(all(isinstance(info.get(key), str) and info[key]
                    for key in ("path", "realpath", "version", "sha256")) and
                re.fullmatch(r"[0-9a-f]{64}", info["sha256"]) is not None, "invalid tool fingerprint")
    require(all(all(receipt["tools"][name] == fingerprint for name, fingerprint in tools.items())
                for receipt in (tracer, lifecycle, states, loss)), "trial tool identities disagree")
    require(set(inventory["tracer"]) <= tracer.keys(), "tracer missing required observations")
    for key in ("stock", "stock_over_wsx"):
        command(tracer[key], f"tracer/{key}")
    command(tracer["adapted"]["runner"], "adapted runner")
    command(tracer["new"], "tracer provisioning")
    for key in ("wrong_path_control", "wrong_branch_control"):
        require(tracer[key]["rejected"] is True and tracer[key]["reason"], f"tracer {key} did not reject")
    require(tracer["stock"]["exit"] == 0 and tracer["stock_over_wsx"]["exit"] == 1 and
            tracer["adapted"]["runner"]["exit"] == 0 and
            tracer["adapted"]["observation"]["cwd"] == tracer["new"]["json"]["worktree"] and
            tracer["adapted"]["observation"]["branch"] == tracer["new"]["json"]["branch"],
            "tracer observed worktree provenance")

    rows = identified(lifecycle["cases"], inventory["lifecycle"], "lifecycle")
    for key, row in rows.items():
        require(row.get("expected") and row.get("verdict") in {"observed", "refused_as_expected"}
                and isinstance(row.get("receipts"), dict), f"lifecycle/{key}: incomplete receipt")
        commands = [entry for entry in row["receipts"].values() if isinstance(entry, dict) and "argv" in entry]
        require(commands, f"lifecycle/{key}: no command receipt")
        for entry in commands:
            command(entry, f"lifecycle/{key}")
        require(any(entry.get("before") and entry.get("after") for entry in commands),
                f"lifecycle/{key}: missing before and after state")
    require(rows["safe_cleanup"]["receipts"]["command"]["json"]["outcome"] == "removed" and
            rows["unique_work_refused"]["receipts"]["command"]["json"]["refusal"]["kind"] == "not_merged",
            "safe removal outcome mismatch")

    base = identified(states["base_states"], inventory["base_states"], "base states")
    setup = identified(states["setup"], inventory["setup"], "setup")
    chain = states["chain"]
    require(isinstance(chain, dict) and set(chain) == set(inventory["chain"]) and
            all(isinstance(arm, dict) for arm in chain.values()), "chain: invalid arms")
    for key, row in base.items():
        require(row.get("expected_action"), f"base/{key}: missing expected action")
        for name in ("wsx", "devflow"):
            operation = row[name]
            command(operation["command"], f"base/{key}/{name}")
            require(all(isinstance(operation[side], dict) and
                        {"local", "origin_tip", "cached", "workspace", "worktrees"} <= operation[side].keys()
                        for side in ("before", "after")), f"base/{key}/{name}: missing refs")
    for key, row in setup.items():
        command(row["command"], f"setup/{key}")
        require(row["context"] == key.split("/")[0] and row["before"]["refs"] and
                row["after"]["refs"] and row["command"]["json"]["schema_version"] == 1,
                f"setup/{key}: missing context or refs")
    require(states["negative_control"]["rejected"] is True, "base precondition control was not rejected")
    for name, arm in chain.items():
        command(arm.get("command") or arm.get("new"), f"chain/{name}")
        require(arm["before"] and arm["after"] and arm["ancestry"]["parent_in_child"] is True and
                arm["ancestry"]["parent_in_sibling"] == (name == "wsx_land_new") and
                arm["ancestry"]["parent_in_workspace"] == (name == "wsx_land_new"),
                f"chain/{name}: missing measured ancestry or isolation")

    loss_rows = identified(loss["cases"], inventory["loss"], "loss")
    newly_blocked = set()
    for key, row in loss_rows.items():
        command(row["command"], f"loss/{key}")
        names = (["unignored-settings.toml"] if key.endswith("_unignored_refusal")
                 else inventory["settings_paths"])
        require(set(row["before_files"]) == set(row["after_files"]) == set(names + ["untouched-settings.toml"]),
                f"loss/{key}: missing settings paths")
        differences = []
        for name in names:
            old, new = row["before_files"][name], row["after_files"][name]
            require(isinstance(old["hex"], str) and bytes.fromhex(old["hex"]) == local_bytes(name) and
                    old["tracked"] is False and old["exists"] is True and
                    all(type(side["ignored"]) is bool and type(side["exists"]) is bool and
                        type(side["tracked"]) is bool and isinstance(side["path"], str)
                        for side in (old, new)), f"loss/{key}: invalid bytes or file state")
            if old["hex"] != new["hex"]:
                differences.append(name)
        require(set(differences) == set(row["lost_paths"]) and
                row["before_files"]["untouched-settings.toml"]["hex"] ==
                row["after_files"]["untouched-settings.toml"]["hex"], f"loss/{key}: witness or byte mismatch")
        expected_loss = not key.endswith("_unignored_refusal")
        require(bool(differences) == expected_loss and
                (row["command"]["exit"] == 0) == expected_loss, f"loss/{key}: wrong control direction")
        if row["operation"] != "git":
            require(row["command"]["before"] and row["command"]["after"], f"loss/{key}: missing command refs")
            if differences:
                require(row["verdict"].startswith("blocked_"), f"loss/{key}: loss classified ready")
                newly_blocked.add(row["operation"])
        else:
            require(row["before_refs"] and row["after_refs"], f"loss/{key}: missing Git control refs")
    require(sorted(newly_blocked) == loss["adoption_blockers"] == ["land", "sync", "update"],
            "loss-derived adoption blocker mismatch")
    return newly_blocked


def command_records(value):
    if isinstance(value, dict):
        if "argv" in value or "exit" in value:
            if "argv" in value and "exit" in value:
                yield value
        for child in value.values():
            yield from command_records(child)
    elif isinstance(value, list):
        for child in value:
            yield from command_records(child)


def trial_bundle(directory):
    return {name: get_json(directory / f"{name}.json")
            for name in ("tracer", "lifecycle", "states", "loss", "replay")}


def current_equivalence(repo, older, newer, paths, label):
    require(git_read(repo, "rev-parse", "--verify", f"{older}^{{commit}}") == older and
            git_read(repo, "rev-parse", "--verify", f"{newer}^{{commit}}") == newer,
            f"{label}: unresolved revisions")
    result = run([GIT_PROGRAM, "diff", "--exit-code", older, newer, "--", *paths],
                 repo, {"PATH": SYSTEM_PATH}, check=False)
    require(result["exit"] == 0, f"{label}: inputs changed and require a fresh trial")


EVIDENCE_SECTIONS = (
    "Lifecycle results",
    "Base, setup and chain results",
    "Ignored settings and loss controls",
    "DevFlow review replay and adoption disposition",
)


def handoff_sections(report):
    parts = re.split(r"^## ([^\n]+)\n", report, flags=re.MULTILINE)
    measured = []
    other = [parts[0]]
    for title, content in zip(parts[1::2], parts[2::2], strict=True):
        if title not in EVIDENCE_SECTIONS:
            other.append(content)
            continue
        lines = content.strip().splitlines()
        if title == "Lifecycle results":
            # The lifecycle JSON sorts command keys. The archived table preserves
            # their original rendering order, which is not part of the verdict.
            for index, line in enumerate(lines):
                if line.startswith("| `"):
                    cells = line.split(" | ")
                    if len(cells) == 4:
                        commands = re.split(r", (?=`[^`]+` exit )", cells[2])
                        cells[2] = ", ".join(sorted(commands))
                        lines[index] = " | ".join(cells)
        measured.append((title, lines))
    return measured, other


def verify_handoff_report(directory, report, data):
    # Replay only the report writers. The measured commands and JSON are inputs.
    with tempfile.TemporaryDirectory(prefix="wsx-handoff-rows-") as scratch:
        expected = Path(scratch) / "handoff.md"
        write_lifecycle_report(
            expected, data["lifecycle"], data["tracer"], directory / "lifecycle.json"
        )
        write_states_report(expected, data["states"], "states.json")
        write_loss_report(expected, data["loss"], "loss.json")
        canonical, _ = handoff_sections(render_handoff(expected.read_text(), data))

    actual, other = handoff_sections(report)
    require(
        tuple(title for title, _ in actual) == EVIDENCE_SECTIONS,
        "handoff evidence sections are missing, duplicated or out of order",
    )
    for (title, lines), (_, expected_lines) in zip(actual, canonical, strict=True):
        require(
            lines == expected_lines, f"handoff {title} does not match measured receipts"
        )
    require(
        not any("|" in section for section in other),
        "handoff contains rows outside measured sections",
    )


def verify_handoff(directory, repo, candidate, inventory, inventory_path, report, data):
    receipt = data["replay"]
    descriptor = get_json(directory / "run.json")
    # The candidate passed by the orchestrator is resolved separately from the
    # evidence. A later doc/test-only commit may reuse identical product inputs.
    require(receipt["candidate"] == descriptor[CANDIDATE] and receipt["context"] == descriptor,
            "candidate receipt mismatch")
    validate_candidate(repo, descriptor[CANDIDATE], descriptor)
    if candidate != descriptor[CANDIDATE]:
        require(re.fullmatch(r"[0-9a-f]{40}", candidate) is not None, "candidate must be a full SHA-1")
        current_equivalence(repo, descriptor[CANDIDATE], candidate,
                            ["src", "Cargo.toml", "Cargo.lock", "rust-toolchain.toml", ".cargo", "build.rs"],
                            "candidate executable")
    require(receipt["inventory_sha256"] == digest(inventory_path), "inventory digest mismatch")
    pr = receipt["devflow_pr"]
    require(pr["number"] == 665 and pr["merge_commit"] == DEVFLOW_MERGE and
            re.fullmatch(r"[0-9a-f]{40}", pr["reviewed_head"]) is not None and
            {"661.02", "661.13", "661.14", "662.WR-83", "662.WR-85"} == set(pr["fixed_items"]) and
            set(pr["current_open_loss_items"]) == {"661.01", "661.03"},
            "DevFlow merge and round-four disposition mismatch")
    require(set(receipt["attachments"]) == set(TRIAL_FILES), "required attachment set mismatch")
    for name, attachment in receipt["attachments"].items():
        target = receipt_file(directory, attachment)
        require(target == directory / name, "attachment name mismatch")
    check_trial_receipts(data, inventory)
    cases = identified(receipt["cases"], [item["id"] for item in inventory["cases"]], "review cases")
    assets = identified(receipt["assets"], [item["id"] for item in inventory["assets"]], "spike assets")
    for expected in inventory["cases"]:
        row = cases[expected["id"]]
        require(all(row.get(key) == expected[key] for key in ("source", "historical", "probe", "expected")),
                f"review case {row['id']}: source or action mismatch")
        require(row.get("status") in {"observed"} | BLOCKS and isinstance(row.get("reason"), str)
                and row["reason"], f"review case {row['id']}: missing disposition or blocker")
        probe = get_json(receipt_file(directory, row["evidence"]))
        require(probe["id"] == row["probe"] and probe["candidate"] == descriptor[CANDIDATE] and
                probe["status"] == row["status"] and probe["reason"] == row["reason"] and
                isinstance(probe.get("observations"), dict) and probe["observations"],
                f"review case {row['id']}: missing linked probe")
        observations = probe["observations"]
        if probe["status"] == "observed":
            commands = list(command_records(observations))
            if "reference" in observations:
                receipt_file(directory, observations["reference"])
                require(observations.get("reference_ids"), f"review case {row['id']}: referenced no case")
            else:
                require(commands, f"review case {row['id']}: observed without execution")
                for actual in commands:
                    command(actual, f"review case {row['id']}")
        if "reference" in observations:
            receipt_file(directory, observations["reference"])
    for expected in inventory["assets"]:
        key = expected["id"]
        row = assets[key]
        require(all(isinstance(row.get(field), str) and row[field]
                    for field in ("owner", "rationale", "source"))
                and row.get("disposition") in {"covered", "port", "drop"} and
                all(row.get(field) == expected[field] for field in ("owner", "source", "probe")),
                f"asset {key}: invalid disposition")
        if row["probe"] == "issue_ledger":
            require(row["evidence"] == {"case_set": True, "path": "replay.json"},
                    "asset issue roster missing backing receipt")
        else:
            probe = get_json(receipt_file(directory, row["evidence"]))
            require(probe["id"] == row["probe"] and probe["candidate"] == descriptor[CANDIDATE],
                    f"asset {key}: wrong evidence")
            require(row["disposition"] != "covered" or probe["status"] != "blocked_measurement",
                    f"asset {key}: covered by failed measurement")
    require(descriptor[CANDIDATE] in report and "devflow-ci-git-probe.log" in report,
            "handoff missing candidate or CI provenance")
    verify_handoff_report(directory, report, data)
    return len(cases), len(assets)


def doctored_controls(directory, repo, candidate, inventory, inventory_path, report, valid):
    from copy import deepcopy

    def check(label, expected, change):
        data = deepcopy(valid)
        altered_report = change(data) or report
        try:
            verify_handoff(directory, repo, candidate, inventory, inventory_path, altered_report, data)
        except (RuntimeError, KeyError, TypeError, ValueError) as error:
            require(expected in str(error), f"{label}: rejected for wrong reason: {error}")
            return {"control": label, "rejection": str(error)}
        raise RuntimeError(f"{label}: doctored evidence passed")

    results = []
    results.append(check("null states", "base states: invalid rows",
                         lambda d: d["states"].update(base_states=[None] * 9)))
    results.append(check("null setup", "setup: invalid rows",
                         lambda d: d["states"].update(setup=[None] * 6, chain=None)))
    results.append(check("null chain", "chain: invalid arms",
                         lambda d: d["states"].update(chain=None)))
    results.append(check("null issue", "review cases: invalid rows",
                         lambda d: d["replay"].update(cases=[None], assets=[{"disposition": "covered"}])))
    def stripped_asset(data):
        row = data["replay"]["assets"][0]
        data["replay"]["assets"][0] = {"id": row["id"], "disposition": row["disposition"]}
    results.append(check("disposition only", "invalid disposition", stripped_asset))
    results.append(check("missing ID", "review cases: missing or extra IDs",
                         lambda d: d["replay"]["cases"].pop() and None))
    results.append(check("duplicate ID", "review cases: duplicate IDs",
                         lambda d: d["replay"]["cases"].append(d["replay"]["cases"][0])))
    results.append(check("wrong candidate", "candidate receipt mismatch",
                         lambda d: d["replay"].update(candidate="0" * 40)))
    results.append(check("missing attachment", "required attachment missing", lambda d:
                         d["replay"]["attachments"]["loss.json"].update(path="missing-loss.json")))
    results.append(check("digest mismatch", "attachment digest mismatch", lambda d:
                         d["replay"]["attachments"]["loss.json"].update(sha256="0" * 64)))
    results.append(check("path escape", "attachment escapes evidence", lambda d:
                         d["replay"]["attachments"]["loss.json"].update(path="../loss.json")))
    results.append(check("loss marked ready", "loss classified ready", lambda d:
                         d["loss"]["cases"][0].update(verdict="ready")))
    base_error = (
        "handoff Base, setup and chain results does not match measured receipts"
    )
    replay_error = "handoff DevFlow review replay and adoption disposition does not match measured receipts"
    report_changes = (
        (
            "unsupported report readiness",
            replay_error,
            report.replace("| `wsx sync` | blocked |", "| `wsx sync` | ready |", 1),
        ),
        (
            "contradictory offline outcome",
            base_error,
            re.sub(
                r"^(\| `offline` .* \| )`6 / git_failed`",
                r"\g<1>`0 / up_to_date`",
                report,
                flags=re.MULTILINE,
            ),
        ),
        (
            "missing initialized doctor row",
            base_error,
            re.sub(r"^\| `initialized/doctor`[^\n]*\n", "", report, flags=re.MULTILINE),
        ),
        (
            "swapped review evidence reference",
            replay_error,
            report.replace(
                "`review-probes/loss_detached.json` |",
                "`review-probes/fetch_narrow.json` |",
                1,
            ),
        ),
        (
            "duplicate contradictory operation",
            replay_error,
            report.replace(
                "| `wsx sync` | blocked |",
                "| `wsx sync` | ready | Retry. |\n| `wsx sync` | blocked |",
                1,
            ),
        ),
    )
    for label, expected, changed in report_changes:
        require(changed != report, f"{label}: control did not alter the report")
        results.append(check(label, expected, lambda _, changed=changed: changed))
    results.append(failed_render_control(repo, candidate, inventory_path, report, valid))
    return results


def failed_render_control(repo, candidate, inventory_path, report, data):
    with tempfile.TemporaryDirectory(prefix="wsx-handoff-publication-") as scratch:
        checkout = Path(scratch).resolve()
        directory = checkout / "evidence"
        directory.mkdir()
        report_path = checkout / HANDOFF_PATH
        report_path.parent.mkdir(parents=True)
        retained = report.replace("| `wsx sync` | blocked |", "| `wsx sync` | retained |", 1)
        require(retained != report, "failed render control did not change retained report")
        report_path.write_text(retained)
        original = report_path.read_bytes()
        for name, receipt in data.items():
            if name == "replay":
                receipt = {**receipt, "context": {**receipt["context"], "phase_worktree": str(checkout)}}
            write_atomic(directory / f"{name}.json", receipt)
        # The candidate render would revise the retained row, but this replica has
        # no scenario receipt. The CLI must fail without publishing that revision.
        result = run(
            [sys.executable, str(Path(__file__).resolve()), "render-handoff",
             "--inventory", str(inventory_path.resolve()), "--report", str(report_path),
             "--evidence-dir", str(directory), "--repo", str(repo.resolve()), "--candidate", candidate],
            checkout, {"PATH": SYSTEM_PATH, "TMPDIR": scratch}, check=False,
        )
        require(result["exit"] == 1 and "scenario-runs.json" in result["stderr"],
                f"failed render control rejected for the wrong reason: {result['stderr']}")
        require(report_path.read_bytes() == original, "failed render changed the retained handoff")
        return {"control": "failed render preserves the report",
                "rejection": "missing scenario receipt, previous bytes retained"}


def cell(text):
    return " ".join(str(text).split()).replace("|", "&#124;")


def render_handoff(report, data):
    replay = data["replay"]
    lines = [
        f"Trial candidate `{replay['candidate']}`. DevFlow PR #665 merged at "
        f"`{replay['devflow_pr']['merge_commit']}` from reviewed head "
        f"`{replay['devflow_pr']['reviewed_head']}`.",
        "",
        "The merged DevFlow start fetch adds `--refmap=` and `--no-tags`, and its retry advice "
        "retains the selected base. The recorded recovery cases execute the actual emitted Git "
        "commands in the disposable repositories. DevFlow's settings-dependent init, doctor, "
        "discard and run-specific policies remain DevFlow responsibilities.",
        "",
        "### Operation disposition",
        "",
        "| Operation | Readiness | Evidence and next decision |",
        "| --- | --- | --- |",
        "| `wsx new` | stock integration blocked | Stock DevFlow refuses the WSX-created branch. "
        "The adapted real runner consumed the returned worktree. See `tracer.json`. |",
        "| `wsx sync` | blocked | Ignored-file loss in both histories. Decide protection before "
        "adopting this operation where settings can collide. See `loss.json`. |",
        "| `wsx update` | blocked | Ignored-file loss in both histories. The ordinary unignored "
        "fast-forward collision preserves the file and reports `git_failed`. See `loss.json`. |",
        "| `wsx land` | blocked | Ignored-file loss in both histories. Landing then starting another "
        "branch also exposes the parent to the workspace and subsequent sibling. See `loss.json` and `states.json`. |",
        "| `wsx rm` | observed safe on fixture | Safe cleanup succeeded after the change was in "
        "integration. Unique work was refused. Forced discard was measured separately. See `lifecycle.json`. |",
        "| `wsx init`, `doctor`, `check` | observed for workspace setup | The manifest apply, "
        "read-only setup diagnostics and concurrent settings edit safeguards were exercised. "
        "Generated DevFlow paths and named-base setup remain DevFlow-specific. See `states.json` "
        "and `review-probes/init_concurrent.json`. |",
        "",
        "### Review-item ledger",
        "",
        "| ID | Original evidence | WSX/DevFlow outcome | Meaning | Receipt |",
        "| --- | --- | --- | --- | --- |",
    ]
    for row in replay["cases"]:
        lines.append(f"| `{row['id']}` | [{row['historical'].replace('_', ' ')}]({row['source']}) | "
                     f"`{row['status']}` | {cell(row['reason'])} | `{row['evidence']['path']}` |")
    lines.extend([
        "", "### Spike assets", "",
        "| Asset | Disposition | Owner | Rationale | Receipt |", "| --- | --- | --- | --- | --- |",
    ])
    for row in replay["assets"]:
        lines.append(f"| `{row['id']}` | {row['disposition']} | {row['owner']} | "
                     f"{cell(row['rationale'])} | `{row['evidence']['path']}` |")
    lines.extend([
        "", "The release gate checks remain separate from these measured operation dispositions.",
    ])
    marker = "\n## DevFlow review replay and adoption disposition\n"
    prefix, present, remaining = report.partition(marker)
    if present:
        _, closing_heading, trailing = remaining.partition("\n## ")
        suffix = closing_heading + trailing
    else:
        prefix, pending_heading, trailing = report.partition("\n## Pending measurements\n")
        require(pending_heading, "handoff has no insertion point for the replay section")
        prefix = prefix.rstrip() + "\n"
        suffix = pending_heading + trailing
    suffix = suffix.replace("- Issue replay and spike-asset dispositions are in later Phase 14 plans.\n", "")
    return prefix + marker + "\n" + "\n".join(lines) + "\n" + suffix


def replace_handoff(path, original, report):
    with tempfile.NamedTemporaryFile(mode="w", dir=path.parent, delete=False) as handle:
        stage = Path(handle.name)
        try:
            require(path.read_text() == original, "retained handoff changed during validation")
            os.fchmod(handle.fileno(), path.stat().st_mode & 0o777)
            handle.write(report)
            handle.close()
            stage.replace(path)
        finally:
            stage.unlink(missing_ok=True)


def add_handoff_arguments(parser):
    parser.add_argument("--inventory", required=True, type=Path)
    parser.add_argument("--report", required=True, type=Path)
    parser.add_argument("--evidence-dir", required=True, type=Path)
    parser.add_argument("--repo", required=True, type=Path)
    parser.add_argument("--candidate", required=True)


def run_handoff(args):
    directory = args.evidence_dir.resolve(strict=True)
    inventory = verify_inventory(get_json(args.inventory))
    data = trial_bundle(directory)
    report_path = args.report.resolve(strict=True)
    original = report_path.read_text()
    report = original
    if args.command == "render-handoff":
        checkout = Path(data["replay"]["context"]["phase_worktree"])
        require(Path.cwd() == checkout and report_path == checkout / HANDOFF_PATH,
                "rendering requires the authorized phase worktree and handoff path")
        report = render_handoff(original, data)
    verify_scenarios(directory, args.inventory)
    cases, assets = verify_handoff(directory, args.repo, args.candidate, inventory, args.inventory,
                                   report, data)
    if args.command == "render-handoff" and report != original:
        replace_handoff(report_path, original, report)
    if args.command == "verify-handoff-controls":
        controls = doctored_controls(directory, args.repo, args.candidate, inventory,
                                     args.inventory, report, data)
        write_atomic(directory / "handoff-controls.json", {
            "candidate": args.candidate, "pass_count": len(controls), "controls": controls,
        })
        print(f"handoff controls: {len(controls)} independent doctored inputs were rejected")
    else:
        print(f"handoff verification: {cases} review rows and {assets} asset dispositions")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    run_parser = commands.add_parser("run")
    run_parser.add_argument("--inventory", type=Path, required=True)
    run_parser.add_argument("--out", type=Path, required=True)
    run_parser.add_argument("--refresh", action="append", metavar="PROBE")
    for name in ("record-scenarios", "verify-scenarios"):
        subparser = commands.add_parser(name)
        subparser.add_argument("--inventory", type=Path, required=True)
        subparser.add_argument("--evidence-dir", type=Path, required=True)
    for name in ("render-handoff", "verify-handoff", "verify-handoff-controls"):
        add_handoff_arguments(commands.add_parser(name))
    args = parser.parse_args()
    if args.command == "run":
        replay(args)
    elif args.command == "record-scenarios":
        log_receipts(args)
    elif args.command == "verify-scenarios":
        count = verify_scenarios(args.evidence_dir.resolve(strict=True), args.inventory)
        print(f"scenarios: {count} exact named nextest results and their negative controls")
    else:
        run_handoff(args)


if __name__ == "__main__":
    try:
        main()
    except (OSError, RuntimeError, ValueError, KeyError) as error:
        sys.exit(f"Phase 14 replay: {error}")
