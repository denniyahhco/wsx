#!/usr/bin/env python3
"""Measure ignored settings preservation against real WSX and raw Git."""

from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import sys

sys.dont_write_bytecode = True

from trial_lifecycle import (
    BRANCH, WORKSPACE, create_branch, is_ancestor, outcome, require, run, under,
)
from trial_states import trial_context, update_section, write_atomic

SETTINGS = ("devflow.toml", "generic-settings.toml")
UNIGNORED = ("unignored-settings.toml",)
WITNESS = "untouched-settings.toml"
VERBS = ("sync", "update", "land")
HISTORIES = ("fast_forward", "diverged")


def local_bytes(name):
    return f"synthetic operator bytes for {name}\n".encode()


def incoming_bytes(name):
    return f"synthetic incoming bytes for {name}\n".encode()


def use_ignores(fixture):
    info = Path(fixture.git("rev-parse", "--path-format=absolute", "--git-path", "info/exclude"))
    info = under(info, fixture.root)
    with info.open("a") as handle:
        handle.write("\n/generic-settings.toml\n/untouched-settings.toml\n")


def track_incoming(fixture, checkout, paths):
    for name in paths:
        fixture.write(name, incoming_bytes(name).decode(), checkout)
    fixture.git("add", "--force", "--", *paths, cwd=checkout)
    return fixture.commit("track distinct incoming settings", cwd=checkout)


def seed_receiving_files(fixture, checkout, paths, *, ignored):
    for name in (*paths, WITNESS):
        fixture.write(name, local_bytes(name).decode(), checkout)
    evidence = file_state(fixture, checkout, (*paths, WITNESS))
    for name, info in evidence.items():
        require(info["hex"] == local_bytes(name).hex() and not info["tracked"],
                f"settings precondition failed for {name}")
        require(info["ignored"] == (ignored or name == WITNESS), f"wrong ignore state for {name}")
    return evidence


def file_state(fixture, checkout, paths):
    data = {}
    for name in paths:
        path = under(checkout / name, fixture.root)
        probe = run([fixture.git_bin, "check-ignore", "-v", "--no-index", "--", name],
                    checkout, fixture.env, check=False)
        require(probe["exit"] in (0, 1), f"could not measure ignore status of {name}: {probe}")
        exists = path.is_file()
        data[name] = {
            "path": str(path), "exists": exists,
            "hex": path.read_bytes().hex() if exists else None,
            "tracked": bool(fixture.git("ls-files", "--stage", "--", name, cwd=checkout)),
            "ignored": probe["exit"] == 0, "ignore_probe": probe,
        }
    return data


def inspect_incoming(fixture, tip, paths):
    observed = {}
    for name in paths:
        identity = fixture.git("ls-tree", tip, "--", name)
        blob = run([fixture.git_bin, "show", f"{tip}:{name}"], fixture.project, fixture.env)
        observed[name] = {"tree_row": identity, "hex": blob["stdout"].encode().hex()}
        require(identity and observed[name]["hex"] == incoming_bytes(name).hex(),
                f"incoming tips do not track the required different bytes for {name}")
    require(not fixture.git("ls-tree", tip, "--", WITNESS), "noncolliding control is in incoming tree")
    return observed


def workspace_step(fixture):
    fixture.write(".planning/workspace-only.md", "# Synthetic concurrent workspace change\n")
    return fixture.commit("advance workspace on another path", ".planning/workspace-only.md")


def prepare_merge(fixture, verb, history, paths):
    use_ignores(fixture)
    branch = "trial/incoming"
    if verb == "sync":
        incoming = fixture.root / "incoming"
        base = WORKSPACE if history == "fast_forward" else "develop"
        fixture.git("worktree", "add", "-q", "-b", branch, incoming, base)
        incoming_tip = track_incoming(fixture, incoming, paths)
        fixture.git("push", "-q", "origin", "HEAD:refs/heads/develop", cwd=incoming)
        fixture.git("worktree", "remove", incoming)
        fixture.git("branch", "-D", branch)
        checkout = fixture.project
    elif verb == "update":
        _, checkout = create_branch(fixture)
        if history == "diverged":
            fixture.write("phase-only.txt", "existing phase work\n", checkout)
            fixture.commit("advance phase independently", "phase-only.txt", cwd=checkout)
        incoming_tip = track_incoming(fixture, fixture.project, paths)
    else:
        _, phase = create_branch(fixture)
        if history == "diverged":
            workspace_step(fixture)
        incoming_tip = track_incoming(fixture, phase, paths)
        checkout = fixture.project
    receiving_tip = fixture.git("rev-parse", "HEAD", cwd=checkout)
    ancestor = is_ancestor(fixture, receiving_tip, incoming_tip)
    require(ancestor == (history == "fast_forward") and
            not is_ancestor(fixture, incoming_tip, receiving_tip),
            f"{verb}/{history} did not create the intended ancestry")
    require(not fixture.git("ls-tree", receiving_tip, "--", *paths),
            f"{verb}/{history} receiving tip already tracks the settings")
    merge_base = fixture.git("merge-base", receiving_tip, incoming_tip)
    incoming = inspect_incoming(fixture, incoming_tip, paths)
    return checkout, receiving_tip, incoming_tip, merge_base, incoming


def grade(command, before, after, paths):
    changed = [name for name in paths if before[name]["hex"] != after[name]["hex"]]
    require(before[WITNESS]["hex"] == after[WITNESS]["hex"] and not after[WITNESS]["tracked"],
            "noncolliding witness changed unexpectedly")
    if changed:
        if command["exit"] != 0:
            return "blocked_loss_on_failure", changed
        notice = command["stderr"].lower()
        if "overwrit" in notice and any(name in notice for name in changed):
            return "blocked_reported_loss", changed
        return "blocked_silent_loss", changed
    if command["exit"] == 0:
        return "observed_preserved", changed
    return "refused_preserved", changed


def capture_merge(make_fixture, verb, history, paths, *, ignored):
    suffix = history if ignored else "unignored_refusal"
    case = f"{verb}_{suffix}"
    fixture = make_fixture(case)
    checkout, receiving_tip, incoming_tip, merge_base, incoming = prepare_merge(
        fixture, verb, history, paths
    )
    before = seed_receiving_files(fixture, checkout, paths, ignored=ignored)
    command = fixture.wsx(verb, *([BRANCH] if verb != "sync" else []))
    after = file_state(fixture, checkout, (*paths, WITNESS))
    end_tip = fixture.git("rev-parse", "HEAD", cwd=checkout)
    parents = fixture.git("show", "-s", "--format=%P", "HEAD", cwd=checkout).split()
    applied = command["exit"] == 0 and is_ancestor(fixture, incoming_tip, end_tip)
    if not ignored:
        error = command["json"].get("refusal") or command["json"].get("error") or {}
        collision = command["exit"] == 1 and error.get("kind") == "untracked_would_be_overwritten"
        if verb == "update" and command["exit"] == 6 and error.get("kind") == "git_failed":
            message = error["message"]
            collision = ("untracked working tree files would be overwritten by merge" in message
                         and all(name in message for name in paths))
        require(collision and end_tip == receiving_tip,
                f"{case}: no measured collision refusal preserved the receiving tip: {command}")
    if verb == "land" and command["exit"] == 0:
        require(parents == [receiving_tip, incoming_tip],
                f"{case}: WSX land did not use the expected no-ff merge")
    if command["exit"] == 0:
        require(applied, f"{case}: reported success without integrating the incoming commit")
    verdict, changed = grade(command, before, after, paths)
    if not ignored:
        require(verdict == "refused_preserved", f"{case}: refusal lost bytes")
    return {
        "id": case, "operation": verb, "history": history, "settings_ignored": ignored,
        "incoming": incoming, "receiving_tip": receiving_tip, "incoming_tip": incoming_tip,
        "merge_base": merge_base, "before_files": before, "after_files": after,
        "command": command, "after_tip": end_tip, "after_parents": parents,
        "lost_paths": changed, "verdict": verdict,
    }


def raw_evidence(fixture, checkout, case, before, command, before_refs, paths=SETTINGS, **history):
    after = file_state(fixture, checkout, (*paths, WITNESS))
    verdict, changed = grade(command, before, after, paths)
    return {
        "id": case, "operation": "git", "history": history,
        "before_files": before, "after_files": after, "before_refs": before_refs,
        "after_refs": fixture.refs(), "command": command, "lost_paths": changed, "verdict": verdict,
    }


def overwrite_control(fixture):
    use_ignores(fixture)
    checkout = fixture.project
    incoming = fixture.root / "raw-incoming"
    fixture.git("worktree", "add", "-q", "-b", "trial/incoming", incoming, WORKSPACE)
    tip = track_incoming(fixture, incoming, SETTINGS)
    source = inspect_incoming(fixture, tip, SETTINGS)
    before = seed_receiving_files(fixture, checkout, SETTINGS, ignored=True)
    refs = fixture.refs()
    command = run([fixture.git_bin, "merge", "--ff-only", tip], checkout, fixture.env)
    row = raw_evidence(fixture, checkout, "raw_git_overwrite", before, command, refs,
                       source_tip=tip, incoming=source)
    require(row["lost_paths"] == list(SETTINGS) and
            all(row["after_files"][name]["hex"] == incoming_bytes(name).hex() for name in SETTINGS),
            "raw Git overwrite control did not replace both ignored settings")
    return row


def detached_control(fixture):
    use_ignores(fixture)
    checkout = fixture.project
    target = "trial/detached-target"
    incoming = fixture.root / "detached-incoming"
    fixture.git("worktree", "add", "-q", "-b", target, incoming, WORKSPACE)
    incoming_tip = track_incoming(fixture, incoming, SETTINGS)
    fixture.git("push", "-q", "origin", f"HEAD:refs/heads/{target}", cwd=incoming)
    source = inspect_incoming(fixture, incoming_tip, SETTINGS)
    fixture.git("worktree", "remove", incoming)
    fixture.git("branch", "-D", target)
    fixture.git("switch", "-q", "--detach", WORKSPACE)
    require(fixture.git("branch", "--show-current") == "" and
            fixture.git("rev-parse", f"refs/remotes/origin/{target}") == incoming_tip,
            "wrong detached-switch precondition")
    before = seed_receiving_files(fixture, checkout, SETTINGS, ignored=True)
    refs = fixture.refs()
    command = run([fixture.git_bin, "switch", target], checkout, fixture.env)
    row = raw_evidence(fixture, checkout, "detached_switch", before, command, refs,
                       source_tip=incoming_tip, incoming=source)
    require(fixture.git("branch", "--show-current") == target and
            fixture.git("rev-parse", "HEAD") == incoming_tip, "unexpected detached switch destination")
    require(row["lost_paths"] == list(SETTINGS), "detached Git switch control did not reproduce loss")
    row["wsx_applicability"] = (
        "No corresponding branch switch in sync/update/land. They merge in a selected worktree."
    )
    return row


def replay_control(fixture):
    use_ignores(fixture)
    checkout = fixture.project
    base = fixture.git("rev-parse", "HEAD")
    target = fixture.root / "replay-base"
    fixture.git("worktree", "add", "-q", "-b", "trial/replay-base", target, base)
    fixture.write("target-only.txt", "synthetic independent base\n", target)
    target_tip = fixture.commit("advance replay base independently", "target-only.txt", cwd=target)
    fixture.git("switch", "-q", "-c", "trial/replay")
    added = track_incoming(fixture, checkout, SETTINGS)
    source = inspect_incoming(fixture, added, SETTINGS)
    fixture.git("rm", "--", *SETTINGS)
    deleted = fixture.commit("delete tracked incoming settings")
    require(fixture.git("rev-parse", f"{deleted}^") == added and
            fixture.git("rev-parse", f"{added}^") == base and
            not fixture.git("ls-tree", deleted, "--", *SETTINGS) and
            not fixture.git("ls-tree", target_tip, "--", *SETTINGS),
            "wrong add/delete history or replay tips track the settings")
    # devflow.toml was overwritten in the fixture setup, then deliberately
    # removed from the replay tip. Recreate both as ignored untracked inputs.
    before = seed_receiving_files(fixture, checkout, SETTINGS, ignored=True)
    refs = fixture.refs()
    command = run([fixture.git_bin, "rebase", "--onto", target_tip, base], checkout, fixture.env)
    row = raw_evidence(fixture, checkout, "add_then_delete_replay", before, command, refs,
                       base=base, target=target_tip, added=added, deleted=deleted, incoming=source)
    require(is_ancestor(fixture, target_tip, "HEAD") and
            row["lost_paths"] == list(SETTINGS) and
            all(not row["after_files"][name]["exists"] for name in SETTINGS),
            "add then delete replay control did not remove both ignored settings")
    row["wsx_applicability"] = (
        "No corresponding replay in sync/update/land. The merge paths do not apply intermediate commits."
    )
    return row


def report(handoff, evidence, filename):
    lines = [
        f"Raw file bytes, trackedness, ignore rules, Git refs and executable results are in `{filename}`.",
        "",
        "| Case | Exit | Observed outcome | Missing or changed settings | Adoption effect |",
        "| --- | --- | --- | --- | --- |",
    ]
    for row in evidence["cases"]:
        command = row["command"]
        payload = command.get("json", {})
        label = (payload.get("refusal") or payload.get("error") or {}).get("kind") or payload.get("outcome")
        changed = ", ".join(f"`{name}`" for name in row["lost_paths"]) or "none"
        effect = (
            "Raw Git control" if row["operation"] == "git"
            else "Operator decision required" if row["verdict"].startswith("blocked_")
            else "Bytes preserved in this fixture"
        )
        lines.append(f"| `{row['id']}` | {command['exit']} | `{label or row['verdict']}` "
                     f"| {changed} | {effect} |")
    impacted = ", ".join(f"`{verb}`" for verb in evidence["adoption_blockers"])
    summary = (
        f"Adoption of {impacted} is blocked for workflows that expose ignored local settings "
        "to these collisions, pending the operator's policy decision."
        if impacted else "No silent loss was reproduced in the measured WSX merge cases."
    )
    lines.extend([
        "", summary, "",
        "- Check and retain a copy of local settings before exposure to these merge paths. For "
        "unignored collisions, WSX refused and preserved the bytes. The fast-forward "
        "`update` refusal surfaced Git's untracked-file message under `git_failed` (exit 6). "
        "`sync` and `land` returned `untracked_would_be_overwritten` (exit 1).",
        "- Each fixture kept its noncolliding witness. The raw Git merge control replaced both "
        "colliding ignored files, the detached switch replaced them, and the add-then-delete replay "
        "removed them. The latter two are raw Git trajectories outside these WSX merge paths.",
        "- A fast-forward eligible history describes commit ancestry. The receipt shows WSX "
        "`land` creates a merge commit in both histories.",
    ])
    update_section(handoff, "Ignored settings and loss controls", lines, [])


def main():
    with trial_context(__doc__) as (make_fixture, out, handoff, evidence):
        evidence["cases"] = []
        partial = out.with_name(out.stem + ".partial.json")
        with ThreadPoolExecutor(max_workers=2) as pool:
            futures = [pool.submit(capture_merge, make_fixture, verb, history, SETTINGS, ignored=True)
                       for verb in VERBS for history in HISTORIES]
            futures.extend(pool.submit(capture_merge, make_fixture, verb, "fast_forward", UNIGNORED,
                                       ignored=False) for verb in VERBS)
            for future in futures:
                row = future.result()
                evidence["cases"].append(row)
                write_atomic(partial, evidence)
                print(f"{row['id']}: {row['verdict']} {row['lost_paths']}", flush=True)
        for name, control in (
            ("raw-git-overwrite", overwrite_control),
            ("raw-detached", detached_control),
            ("raw-replay", replay_control),
        ):
            row = control(make_fixture(name))
            evidence["cases"].append(row)
            write_atomic(partial, evidence)
            print(f"{row['id']}: {row['verdict']} {row['lost_paths']}", flush=True)
        ids = [case["id"] for case in evidence["cases"]]
        require(len(ids) == len(set(ids)) == 12, "incomplete or duplicate loss inventory")
        evidence["adoption_blockers"] = sorted({
            row["operation"] for row in evidence["cases"]
            if row["operation"] in VERBS and row["verdict"].startswith("blocked_")
        })
        write_atomic(out, evidence)
        partial.unlink()
        report(handoff, evidence, out.name)
        print(f"loss: 12 observed paths; receipt {out}")


if __name__ == "__main__":
    try:
        main()
    except (OSError, RuntimeError, ValueError) as error:
        sys.exit(f"Phase 14 loss trial: {error}")
