#!/usr/bin/env python3
"""Measure WSX/DevFlow start and setup behavior in hermetic Git fixtures."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True

from trial_lifecycle import (
    BRANCH, DEVFLOW_MERGE, PHASE, SYSTEM_PATH, WORKSPACE, Fixture,
    assert_observation, fixture_env, identity, is_ancestor, outcome, require, run, under,
)

LOCAL_REF = "refs/heads/develop"
TRACKING_REF = "refs/remotes/origin/develop"
ACTIONS = {
    "missing": "Refuse until a usable base exists",
    "origin_only": "Create the exact local base from the fetched ref before starting",
    "equal": "Start from the current local base",
    "behind": "Fast-forward the unheld local base, then start",
    "ahead": "Start while preserving local-only commits",
    "diverged": "Refuse until the caller reconciles the two tips",
    "held_elsewhere": "Refuse until the holder can advance its base",
    "stale_holder": "Refuse or require stale holder metadata recovery before advancing",
    "offline": "Identify fetch failure and distinguish a cached local-base start",
}


def write_atomic(path, evidence):
    with tempfile.NamedTemporaryFile(mode="w", dir=path.parent, delete=False) as handle:
        stage = Path(handle.name)
        try:
            json.dump(evidence, handle, indent=2, sort_keys=True)
            handle.write("\n")
            handle.flush()
            stage.replace(path)
        finally:
            if stage.exists():
                stage.unlink()


def update_section(handoff, title, lines, completed):
    original = handoff.read_text()
    marker = f"\n## {title}\n"
    block = marker + "\n" + "\n".join(lines) + "\n"
    if marker in original:
        prefix, remainder = original.split(marker, 1)
        following = remainder.find("\n## ")
        suffix = remainder[following:] if following != -1 else ""
        result = prefix + block + suffix
    else:
        prefix, pending = original.split("\n## Pending measurements\n", 1)
        result = prefix.rstrip() + "\n" + block + "\n## Pending measurements\n" + pending
    for line in completed:
        result = result.replace(line + "\n", "")
    handoff.write_text(result)


class StateFixture(Fixture):
    def git(self, *args, cwd=None):
        # Local setup pushes carry the full DevFlow snapshot into the fixture
        # origin. Give repacking room when another phase build is active.
        return run([self.git_bin, *args], cwd or self.project, self.env,
                   limit=120)["stdout"].strip()


@contextmanager
def trial_context(description):
    parser = argparse.ArgumentParser(description=description)
    parser.add_argument("--out", required=True, type=Path)
    parser.add_argument("--handoff", required=True, type=Path)
    args = parser.parse_args()
    directory = Path(os.environ["WSX_PHASE14_EVIDENCE"]).resolve(strict=True)
    require(directory.stat().st_uid == os.getuid() and directory.stat().st_mode & 0o077 == 0,
            "evidence directory must be owner-only")
    context = json.loads((directory / "run.json").read_text())
    require(directory.name == context["run_id"], "unexpected trial run ID")
    for key in ("WSX_PHASE14_WORKSPACE", "WSX_PHASE14_EVIDENCE",
                "WSX_PHASE14_DEVFLOW_ROOT", "WSX_PHASE14_TRIAL_CANDIDATE"):
        require(os.environ[key] == context[key], f"run descriptor mismatch: {key}")
    cwd = Path.cwd().resolve()
    require(str(cwd) == context["phase_worktree"], "run from the authorized phase worktree")
    out = under(args.out, directory)
    handoff = under(args.handoff, cwd)
    require(handoff == Path(__file__).resolve().parent / "14-DEVFLOW.md",
            "refusing to update another handoff")
    git = Path(shutil.which("git", path=SYSTEM_PATH)).resolve(strict=True)
    env = {"PATH": SYSTEM_PATH}

    def git_read(root, *argv):
        return run([git, *argv], root, env)["stdout"].strip()

    require(git_read(cwd, "symbolic-ref", "HEAD") == context["authorized_phase_ref"] and
            git_read(cwd, "rev-parse", "--path-format=absolute", "--git-common-dir") ==
            context["git_common_dir"], "wrong trial worktree identity")
    candidate = context["WSX_PHASE14_TRIAL_CANDIDATE"]
    run([git, "merge-base", "--is-ancestor", candidate, "HEAD"], cwd, env)
    source = Path(context["WSX_PHASE14_DEVFLOW_ROOT"]).resolve(strict=True)
    revision = context["WSX_PHASE14_DEVFLOW_REVISION"]
    require(git_read(source, "rev-parse", "HEAD") == revision, "source changed since trial 14-01")
    run([git, "merge-base", "--is-ancestor", DEVFLOW_MERGE, revision], source, env)
    wsx_root = Path((directory / "candidate-build-root").read_text().strip()).resolve(strict=True)
    scratch = Path(os.environ["TMPDIR"]).resolve(strict=True)
    wsx = under(wsx_root / "target/debug/wsx", scratch)
    devflow = Path(shutil.which("devflow")).resolve(strict=True)
    tracer = json.loads((directory / "tracer.json").read_text())
    observed = {
        "git": identity(git, cwd, env), "git_exec_path": git_read(cwd, "--exec-path"),
        "candidate_wsx": identity(wsx, cwd, env), "installed_devflow": identity(devflow, cwd, env),
    }
    require(tracer["context"] == context and
            all(tracer["tools"][key] == value for key, value in observed.items()) and
            f"({revision}, clean)" in observed["installed_devflow"]["version"],
            "trial binaries or source differ from the tracer")

    with tempfile.TemporaryDirectory(prefix="wsx-phase14-", dir=scratch) as parent:
        root = Path(parent).resolve()
        seed = root / "snapshot"
        seed_bin = root / "bin"
        seed_bin.mkdir()
        seed_env = fixture_env(root, seed_bin)
        run([git, "clone", "-q", "--single-branch", "--no-tags", "--no-local",
             "--no-checkout", source, seed], root, seed_env, limit=180)
        require(git_read(seed, "rev-parse", "HEAD") == revision and
                git_read(seed, "rev-parse", "--is-shallow-repository") == "false",
                "fixture seed must have complete selected DevFlow history")

        def make_fixture(name):
            return StateFixture(root / name, seed, revision, git, devflow, wsx)

        yield make_fixture, out, handoff, {"context": context, "tools": observed}


def oid(fixture, ref, *, git_dir=None):
    prefix = ["--git-dir", git_dir] if git_dir else []
    result = run([fixture.git_bin, *prefix, "rev-parse", "--verify", "--quiet", ref],
                 fixture.project, fixture.env, check=False)
    require(result["exit"] in (0, 1), f"cannot resolve {ref}: {result['stderr']}")
    return result["stdout"].strip() if result["exit"] == 0 else None


def snapshot_base(fixture):
    origin = fixture.origin
    offline = origin.with_name("origin-offline.git")
    storage = origin if origin.exists() else offline
    require(storage.is_dir(), "fixture origin metadata is missing")
    holder_path = fixture.root / "base-holder"
    worktrees = fixture.git("worktree", "list", "--porcelain")
    branch_record = f"worktree {holder_path}\n"
    holds_base = any(
        part.startswith(branch_record) and ("branch " + LOCAL_REF) in part
        for part in worktrees.split("\n\n")
    )
    probe = run([fixture.git_bin, "ls-remote", "--exit-code", "origin", LOCAL_REF],
                fixture.project, fixture.env, check=False)
    local = oid(fixture, LOCAL_REF)
    remote = oid(fixture, LOCAL_REF, git_dir=storage)
    return {
        "local": local, "cached": oid(fixture, TRACKING_REF), "origin_tip": remote,
        "workspace": oid(fixture, f"refs/heads/{WORKSPACE}"), "worktrees": worktrees,
        "all_local_refs": fixture.git("for-each-ref", "--format=%(refname) %(objectname)"),
        "all_origin_refs": fixture.git("--git-dir", storage, "for-each-ref",
                                      "--format=%(refname) %(objectname)"),
        "local_is_ancestor": bool(local and remote and is_ancestor(fixture, local, remote)),
        "remote_is_ancestor": bool(local and remote and is_ancestor(fixture, remote, local)),
        "holder": str(holder_path) if holds_base else None,
        "holder_directory": holder_path.is_dir(), "origin_probe": probe,
    }


def classify_base(observed):
    local, remote = observed["local"], observed["origin_tip"]
    probe = observed["origin_probe"]
    if probe["exit"] == 128 and local and remote and observed["cached"] == remote:
        return "offline"
    if probe["exit"] == 2 and not local and not remote and not observed["cached"]:
        return "missing"
    require(probe["exit"] == 0 and remote and probe["stdout"].strip() == f"{remote}\t{LOCAL_REF}",
            "online fixture did not advertise the independently measured base")
    if not local:
        require(observed["cached"] == remote, "origin-only fixture requires a cached tracking ref")
        return "origin_only"
    if local == remote:
        return "equal"
    if observed["local_is_ancestor"] and not observed["remote_is_ancestor"]:
        if observed["holder"]:
            return "held_elsewhere" if observed["holder_directory"] else "stale_holder"
        return "behind"
    if observed["remote_is_ancestor"] and not observed["local_is_ancestor"]:
        return "ahead"
    require(not observed["local_is_ancestor"] and not observed["remote_is_ancestor"],
            "invalid ancestry classification")
    return "diverged"


def assert_state(expected, observed):
    actual = classify_base(observed)
    require(actual == expected, f"expected {expected}, observed {actual}")


def seed_base(fixture):
    """Give the compared base a small runnable GSD project for stock start."""
    integration = fixture.root / "base-author"
    fixture.git("worktree", "add", "-q", integration, "develop")
    planning = (".planning/config.json", ".planning/STATE.md", ".planning/ROADMAP.md")
    for name in planning:
        fixture.write(name, (fixture.project / name).read_text(), integration)
    fixture.commit("seed runnable planning on develop", *planning, cwd=integration)
    fixture.git("push", "-q", "origin", "develop", cwd=integration)
    fixture.git("worktree", "remove", integration)
    sync = fixture.wsx("sync")
    outcome(sync, "merged")
    return oid(fixture, LOCAL_REF)


def new_tip(fixture, branch, directory, name):
    fixture.git("worktree", "add", "-q", "-b", branch, directory, LOCAL_REF)
    fixture.write(name, f"synthetic {branch}\n", directory)
    return fixture.commit(f"advance {branch}", name, cwd=directory)


def configure_base(fixture, state):
    initial = seed_base(fixture)
    if state in {"missing", "origin_only"}:
        fixture.git("update-ref", "-d", LOCAL_REF)
        if state == "missing":
            fixture.git("update-ref", "-d", TRACKING_REF)
            fixture.git("--git-dir", fixture.origin, "update-ref", "-d", LOCAL_REF)
    if state in {"behind", "held_elsewhere", "stale_holder", "diverged"}:
        publishing = fixture.root / "publish"
        new_tip(fixture, "trial/incoming", publishing, "devflow-remote-change.txt")
        fixture.git("push", "-q", "origin", f"HEAD:{LOCAL_REF}", cwd=publishing)
        fixture.git("worktree", "remove", publishing)
        fixture.git("branch", "-D", "trial/incoming")
        require(oid(fixture, LOCAL_REF) == initial, "publication moved local develop")
    if state in {"ahead", "diverged"}:
        local = fixture.root / "local-advance"
        fixture.git("worktree", "add", "-q", local, "develop")
        fixture.write("devflow-local-change.txt", "synthetic local advance\n", local)
        fixture.commit("advance the local base", "devflow-local-change.txt", cwd=local)
        fixture.git("worktree", "remove", local)
    if state in {"held_elsewhere", "stale_holder"}:
        holder = fixture.root / "base-holder"
        fixture.git("worktree", "add", "-q", holder, "develop")
        if state == "stale_holder":
            holder.rename(fixture.root / "base-holder-moved")
    if state == "offline":
        fixture.origin.rename(fixture.origin.with_name("origin-offline.git"))
    measured = snapshot_base(fixture)
    assert_state(state, measured)
    return measured


def wsx_base(fixture):
    fixture.check_scope()
    result = run([fixture.bin / "wsx", "sync", "--json"], fixture.project,
                 fixture.env, check=False)
    result["json"] = json.loads(result["stdout"])
    require(result["json"]["command"] == "sync", "expected sync JSON")
    return result


def devflow_start(fixture, base):
    fixture.check_scope()
    result = run([fixture.bin / "devflow", "start", "--phase", PHASE, "--mode", "auto",
                  "--until", "plan", "--agent", "codex", "--base", base, fixture.project],
                 fixture.project, fixture.env, limit=55, check=False)
    observation = fixture.root / "agent.json"
    result["observation"] = json.loads(observation.read_text()) if observation.exists() else None
    runner = fixture.root / "runner.json"
    result["runner"] = json.loads(runner.read_text()) if runner.exists() else None
    if result["exit"] == 0:
        require(result["runner"] and result["runner"]["exit"] == 0,
                "DevFlow reported success without a completed runner")
        assert_observation(fixture, result["observation"],
                           fixture.project / f".worktrees/phase-{PHASE}", BRANCH,
                           oid(fixture, f"refs/heads/{base}"))
    return result


def variant(make_fixture, state, tool):
    fixture = make_fixture(f"{state}-{tool}")
    before = configure_base(fixture, state)
    result = wsx_base(fixture) if tool == "wsx" else devflow_start(fixture, "develop")
    return {"before": before, "command": result, "after": snapshot_base(fixture)}


def wsx_signature(result):
    payload = result["json"]
    return (
        result["exit"], payload.get("outcome"),
        (payload.get("refusal") or payload.get("error") or {}).get("kind"),
        next((item["status"] for item in payload.get("local_integration", [])), None),
    )


def setup_state(fixture):
    config = run([fixture.git_bin, "config", "--local", "--get-regexp", "^wsx\\."],
                 fixture.project, fixture.env, check=False)
    require(config["exit"] in (0, 1), "could not read setup fixture config")
    manifest = fixture.project / ".wsx.conf"
    return {
        "refs": fixture.refs(), "current_branch": fixture.git("branch", "--show-current"),
        "local_config": config["stdout"], "manifest": manifest.read_text() if manifest.is_file() else None,
        "status": fixture.git("status", "--porcelain"),
    }


def clear_wsx_config(fixture):
    fixture.git("config", "--local", "--remove-section", "wsx")


def setup_id(context, command):
    argv = command["argv"][1:]
    require(argv and argv[-1] == "--json" and argv[0] in {"init", "doctor", "check"},
            f"unexpected setup command {argv}")
    verb = argv[0]
    if verb == "init":
        verb = "init_apply" if "--apply" in argv else "init_preview"
    return f"{context}/{verb}"


def setup_case(make_fixture, context, name, flags):
    fixture = make_fixture(f"setup-{context}-{name}")
    fixture.git("remote", "set-head", "origin", "develop")
    if context == "plain":
        planning = (".planning/config.json", ".planning/STATE.md", ".planning/ROADMAP.md")
        originals = {name: (fixture.project / name).read_text() for name in planning}
        fixture.git("switch", "-q", "develop")
        for path, contents in originals.items():
            fixture.write(path, contents)
        fixture.commit("add synthetic planning on plain develop", *planning)
        fixture.write("devflow.toml", 'base_branch = "develop"\n')
        for branch in fixture.git("for-each-ref", "--format=%(refname)", "refs/heads/workspace").splitlines():
            fixture.git("update-ref", "-d", branch)
        clear_wsx_config(fixture)
    elif context == "applyable_workspace":
        fixture.git("rm", "--", ".wsx.conf")
        fixture.commit("remove synthetic preexisting declaration")
        clear_wsx_config(fixture)
    else:
        fixture.git("config", "wsx.pushRemote", "origin")
    state = setup_state(fixture)
    require((state["manifest"] is not None) == (context == "initialized"), "wrong manifest setup")
    require((state["current_branch"] == "develop") == (context == "plain"), "wrong current branch")
    operation = fixture.wsx(*flags)
    changed = setup_state(fixture)
    if name != "init_apply" or context != "applyable_workspace":
        require(state == changed, f"{context}/{name} changed its supposedly read-only fixture")
    else:
        outcome(operation, "applied")
        require(changed["manifest"] == "only .planning\n" and
                changed["refs"]["head"] != state["refs"]["head"], "init did not commit the manifest")
    case = setup_id(context, operation)
    require(case == f"{context}/{name}", "setup command does not match its requested case")
    return {"id": case, "context": context, "before": state,
            "command": operation, "after": changed}


def chain_cases(make_fixture):
    stock = make_fixture("chain-devflow")
    workspace_tip = oid(stock, f"refs/heads/{WORKSPACE}")
    stock.git("worktree", "add", "-q", "-b", "feature/phase-76",
              stock.root / "phase-76", WORKSPACE)
    stock.write("parent-phase.txt", "unmerged parent\n", stock.root / "phase-76")
    parent_tip = stock.commit("write unmerged parent content", "parent-phase.txt",
                              cwd=stock.root / "phase-76")
    stock.git("worktree", "add", "-q", "-b", "feature/phase-78",
              stock.root / "phase-78", WORKSPACE)
    stock_before = stock.refs()
    result = devflow_start(stock, "feature/phase-76")
    stock_after = stock.refs()
    require(result["exit"] == 0, f"could not start the dependent phase: {result}")
    child_path = Path(result["observation"]["cwd"])
    stock_ancestry = {
        "parent_in_child": is_ancestor(stock, parent_tip, BRANCH),
        "parent_in_workspace": is_ancestor(stock, parent_tip, WORKSPACE),
        "parent_in_sibling": is_ancestor(stock, parent_tip, "feature/phase-78"),
        "parent_file_in_child": (child_path / "parent-phase.txt").is_file(),
        "parent_file_in_workspace": (stock.project / "parent-phase.txt").is_file(),
        "parent_file_in_sibling": (stock.root / "phase-78/parent-phase.txt").is_file(),
    }
    require(stock_ancestry == {
        "parent_in_child": True, "parent_in_workspace": False, "parent_in_sibling": False,
        "parent_file_in_child": True, "parent_file_in_workspace": False,
        "parent_file_in_sibling": False,
    } and oid(stock, f"refs/heads/{WORKSPACE}") == workspace_tip,
        "stock named-base chain did not isolate the parent from workspace and sibling")

    wsx = make_fixture("chain-wsx")
    parent = wsx.wsx("new", "--no-sync", "feature/phase-76")
    outcome(parent, "created")
    parent_path = under(parent["json"]["worktree"], wsx.root)
    wsx.write("parent-phase.txt", "unmerged parent\n", parent_path)
    parent_tip = wsx.commit("write unmerged parent content", "parent-phase.txt", cwd=parent_path)
    wsx_before = wsx.refs()
    land = wsx.wsx("land", "feature/phase-76")
    outcome(land, "merged")
    child = wsx.wsx("new", "--no-sync", BRANCH)
    outcome(child, "created")
    sibling = wsx.wsx("new", "--no-sync", "feature/phase-78")
    outcome(sibling, "created")
    child_path = wsx.branch_path(child)
    sibling_path = under(sibling["json"]["worktree"], wsx.root)
    wsx_ancestry = {
        "parent_in_child": is_ancestor(wsx, parent_tip, BRANCH),
        "parent_in_workspace": is_ancestor(wsx, parent_tip, WORKSPACE),
        "parent_in_sibling": is_ancestor(wsx, parent_tip, "feature/phase-78"),
        "parent_file_in_child": (child_path / "parent-phase.txt").is_file(),
        "parent_file_in_workspace": (wsx.project / "parent-phase.txt").is_file(),
        "parent_file_in_sibling": (sibling_path / "parent-phase.txt").is_file(),
    }
    require(all(wsx_ancestry.values()), "land/new fixture did not demonstrate shared visibility")
    return {
        "stock_named_base": {"before": stock_before, "command": result,
                             "after": stock_after, "ancestry": stock_ancestry},
        "wsx_land_new": {"before": wsx_before, "land": land, "new": child, "sibling": sibling,
                         "after": wsx.refs(), "ancestry": wsx_ancestry},
    }


def report(handoff, evidence, filename):
    lines = [
        f"Full command, outcome and ref evidence is in `{filename}` in the trial evidence directory.",
        "",
        "| Base state | Expected DevFlow action | DevFlow start | WSX sync |",
        "| --- | --- | --- | --- |",
    ]
    for row in evidence["base_states"]:
        devflow = row["devflow"]["command"]
        status = "observer ran" if devflow["observation"] else "no observer"
        signature = wsx_signature(row["wsx"]["command"])
        labels = " / ".join(str(value) for value in signature if value is not None)
        lines.append(f"| `{row['id']}` | {row['expected_action']} | exit {devflow['exit']}, "
                     f"{status} | `{labels}` |")
    lines.extend(["", "The normalized WSX verdict does not distinguish these caller states.", ""])
    for states in evidence["ambiguous_outcomes"]:
        lines.append("- " + ", ".join(f"`{state}`" for state in states))
    if evidence.get("uncached_origin_control"):
        lines.append("- Without a cached tracking ref, a base present only at live origin returned "
                     "the same `base_ref_missing` as an absent base. See "
                     "`states-uncached-origin-control.json`.")
    lines.extend([
        "", "The local-integration field also reports `diverged` for ahead and truly divergent "
        "local bases. WSX's top-level outcome reflects what it did to workspace, and DevFlow "
        "starts from the ahead base while refusing the truly divergent base.",
        "", "### Setup", "", "| Context and command | WSX result |", "| --- | --- |",
    ])
    for row in evidence["setup"]:
        result = row["command"]
        value = result["json"]
        status = (value.get("error") or value.get("refusal") or {}).get("kind") or value.get("outcome")
        if status is None and value.get("problems"):
            status = ", ".join(problem["kind"] for problem in value["problems"])
        if status is None:
            status = f"configured={value.get('configured')}"
        lines.append(f"| `{row['id']}` | exit {result['exit']}, `{status}` |")
    lines.extend([
        "", "### Unmerged chaining", "",
        "- Stock `devflow start --base feature/phase-76` started its dependent from the unmerged "
        "parent. The workspace and the sibling forked from it did not contain the parent commit or file.",
        "- WSX `land` followed by `new` preserved the parent ancestry. It exposed the parent to "
        "both the workspace and the subsequent sibling fork. Named-base support and adoption policy "
        "remain with the operator.",
        "- The changed-state control deliberately judged the equal fixture as behind. The independent "
        "ref comparison rejected that expectation.",
    ])
    update_section(handoff, "Base, setup and chain results", lines, [
        "- Base states, initialization, ignored-file loss controls and named-base ancestry are in 14-02.",
    ])


def main():
    with trial_context(__doc__) as (make_fixture, out, handoff, evidence):
        evidence.update(base_states=[], setup=[], chain={})
        partial = out.with_name(out.stem + ".partial.json")
        signatures = {}
        with ThreadPoolExecutor(max_workers=3) as pool:
            trials = {
                state: (pool.submit(variant, make_fixture, state, "wsx"),
                        pool.submit(variant, make_fixture, state, "devflow"))
                for state in ACTIONS
            }
            for state, (wsx, devflow) in trials.items():
                observed = wsx.result()
                evidence["base_states"].append({
                    "id": state, "expected_action": ACTIONS[state], "wsx": observed,
                    "devflow": devflow.result(),
                })
                signatures.setdefault(wsx_signature(observed["command"]), []).append(state)
                write_atomic(partial, evidence)
                print(f"{state}: {wsx_signature(observed['command'])}", flush=True)
        equal = next(row["wsx"]["before"] for row in evidence["base_states"] if row["id"] == "equal")
        try:
            assert_state("behind", equal)
        except RuntimeError as error:
            require(str(error) == "expected behind, observed equal", str(error))
            evidence["negative_control"] = {"rejected": True, "reason": str(error)}
        else:
            raise RuntimeError("changed-state control passed")
        evidence["ambiguous_outcomes"] = [states for states in signatures.values() if len(states) > 1]
        commands = {"init_preview": ["init"], "init_apply": ["init", "--apply"],
                    "doctor": ["doctor"], "check": ["check"]}
        with ThreadPoolExecutor(max_workers=2) as pool:
            futures = [
                pool.submit(setup_case, make_fixture, context, name, flags)
                for context in ("plain", "initialized") for name, flags in commands.items()
            ]
            futures.append(pool.submit(setup_case, make_fixture, "applyable_workspace",
                                       "init_apply", ["init", "--workspace", WORKSPACE,
                                                      "--preset", "gsd", "--apply"]))
            for future in futures:
                row = future.result()
                evidence["setup"].append(row)
                write_atomic(partial, evidence)
        evidence["chain"] = chain_cases(make_fixture)
        prior = out.with_name("states-uncached-origin-control.json")
        if prior.is_file():
            control = json.loads(prior.read_text())
            states = control["base_states"]
            require(control["context"] == evidence["context"] and len(states) == 2 and
                    [row["id"] for row in states] == ["missing", "origin_only"] and
                    states[0]["wsx"]["before"]["origin_tip"] is None and
                    states[1]["wsx"]["before"]["origin_tip"] and
                    states[1]["wsx"]["before"]["cached"] is None and
                    all(wsx_signature(row["wsx"]["command"])[2] == "base_ref_missing"
                        for row in states), "unexpected uncached-origin control")
            evidence["uncached_origin_control"] = str(prior)
        expected_setup = {f"{context}/{name}" for context in ("plain", "initialized")
                          for name in commands} | {"applyable_workspace/init_apply"}
        case_ids = [row["id"] for row in evidence["setup"]]
        require(set(row["id"] for row in evidence["base_states"]) == ACTIONS.keys() and
                set(case_ids) == expected_setup and len(case_ids) == len(expected_setup) and
                len(evidence["chain"]) == 2, "incomplete or duplicate setup or state inventory")
        write_atomic(out, evidence)
        partial.unlink()
        report(handoff, evidence, out.name)
        print(f"states: 9 base states, 9 setup commands and two chain trajectories; receipt {out}")


if __name__ == "__main__":
    try:
        main()
    except (OSError, RuntimeError, ValueError, subprocess.SubprocessError) as error:
        sys.exit(f"Phase 14 state trial: {error}")
