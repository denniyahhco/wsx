#!/usr/bin/env python3
"""Run the Phase 14 DevFlow trial in scratch clones and retain JSON receipts."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import signal
import subprocess
import sys
import tempfile

PHASE = "77"
BRANCH = f"feature/phase-{PHASE}"
WORKSPACE = "workspace/trial"
SYSTEM_PATH = "/usr/bin:/bin"
DEVFLOW_MERGE = "176b0ad01e9c7006a14e63bc0453f3c2c3458d5a"


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def under(path, root):
    result = Path(path).resolve()
    require(result != root and result.is_relative_to(root), f"outside trial directory: {result}")
    return result


def dump(path, payload):
    path.write_text(json.dumps(payload, indent=2, sort_keys=True) + "\n")


def run(args, cwd, env, *, limit=40, check=True):
    argv = [str(arg) for arg in args]
    with subprocess.Popen(
        argv, cwd=cwd, env=env, stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
        errors="replace", start_new_session=True,
    ) as child:
        try:
            stdout, stderr = child.communicate(timeout=limit)
        except subprocess.TimeoutExpired:
            os.killpg(child.pid, signal.SIGKILL)
            child.communicate()
            raise RuntimeError(f"timed out after {limit}s: {argv}") from None
    receipt = {
        "argv": argv, "cwd": str(cwd), "exit": child.returncode,
        "stdout": stdout, "stderr": stderr,
    }
    if check:
        require(child.returncode == 0, f"{argv} exited {child.returncode}: {stderr.strip()}")
    return receipt


def identity(path, cwd, env, version_arg="--version"):
    resolved = Path(path).resolve(strict=True)
    with resolved.open("rb") as executable:
        checksum = hashlib.file_digest(executable, "sha256").hexdigest()
    return {
        "path": str(path),
        "realpath": str(resolved),
        "sha256": checksum,
        "version": run([path, version_arg], cwd, env)["stdout"].strip(),
    }


def fixture_env(root, bin_dir):
    env = {
        "PATH": str(bin_dir) + ":" + SYSTEM_PATH,
        "LANG": "C.UTF-8",
        "GIT_CONFIG_NOSYSTEM": "1",
        "GIT_CONFIG_SYSTEM": "/dev/null",
        "GIT_CONFIG_GLOBAL": "/dev/null",
        "GIT_ALLOW_PROTOCOL": "file",
        "GIT_TERMINAL_PROMPT": "0",
        "GIT_AUTHOR_NAME": "WSX trial",
        "GIT_COMMITTER_NAME": "WSX trial",
        "GIT_AUTHOR_EMAIL": "trial@example.invalid",
        "GIT_COMMITTER_EMAIL": "trial@example.invalid",
        "WSX_TRIAL_FIXTURE": str(root),
    }
    for name, suffix in {
        "HOME": "home", "XDG_CONFIG_HOME": "config", "XDG_DATA_HOME": "data",
        "XDG_STATE_HOME": "state", "XDG_CACHE_HOME": "cache",
        "XDG_RUNTIME_DIR": "runtime", "TMPDIR": "tmp",
    }.items():
        child = root / suffix
        child.mkdir(mode=0o700)
        env[name] = str(child)
    return env


class Fixture:
    def __init__(self, root, source, revision, git, devflow, wsx):
        self.root = root.resolve()
        self.root.mkdir(mode=0o700)
        self.project = self.root / "devflow"
        self.origin = self.root / "origin.git"
        self.bin = self.root / "bin"
        self.bin.mkdir()
        self.env = fixture_env(self.root, self.bin)
        self.git_bin = git
        for name, target in {"git": git, "devflow": devflow, "wsx": wsx}.items():
            (self.bin / name).symlink_to(target)
        for name in ("codex", "systemctl", "systemd-run", "loginctl"):
            tool = self.bin / name
            tool.write_text(
                "#!" + sys.executable + "\n"
                "import runpy\n"
                "from pathlib import Path\n"
                f"runpy.run_path({str(Path(__file__).resolve())!r})"
                f"['child_tool']({name!r}, __import__('sys').argv[1:])\n"
            )
            tool.chmod(0o700)
        # Copy Git objects locally without a writable shared object store.
        run([git, "clone", "-q", "--no-hardlinks", "--no-checkout", source, self.project],
            self.root, self.env, limit=90)
        self.git("remote", "remove", "origin")
        self.git("config", "core.hooksPath", str(self.root / "empty-hooks"))
        (self.root / "empty-hooks").mkdir()
        self.git("config", "commit.gpgsign", "false")
        self.git("switch", "-q", "-C", "develop", revision)
        # The source checkout carries workspace planning and settings. This
        # fixture models integration and workspace with deliberately tiny data.
        self.git("rm", "-q", "--ignore-unmatch", "-r", "--", ".planning", "devflow.toml")
        self.write(".gitignore", ".devflow/\n.worktrees/\ndevflow.toml\n")
        self.commit("synthetic integration settings", ".gitignore")
        run([git, "init", "-q", "--bare", "--initial-branch=develop", self.origin],
            self.root, self.env)
        self.git("remote", "add", "origin", str(self.origin))
        self.git("push", "-q", "-u", "origin", "develop")
        self.git("switch", "-q", "-c", WORKSPACE)
        self.write(".wsx.conf", "only .planning\n")
        self.write(".planning/config.json", '{"workflow":{"_auto_chain_active":false}}\n')
        self.write(".planning/STATE.md", "# Project State\n")
        self.write(".planning/ROADMAP.md", f"# Roadmap\n\n### Phase {PHASE}: Disposable trial\n")
        self.commit("synthetic workspace planning", ".wsx.conf", ".planning")
        self.git("push", "-q", "-u", "origin", WORKSPACE)
        self.write("devflow.toml", f'base_branch = "{WORKSPACE}"\n')
        self.git("config", "wsx.baseRef", "develop")
        self.git("config", "wsx.baseRemote", "origin")
        self.git("config", "wsx.sourceBranch", WORKSPACE)
        self.git("config", "wsx.worktreeDir", ".worktrees")
        self.check_scope()

    def check_scope(self):
        require(self.git("remote", "get-url", "--all", "origin") == str(self.origin),
                "origin must name only the disposable bare repo")
        require(self.git("remote", "get-url", "--push", "--all", "origin") == str(self.origin),
                "push origin must name only the disposable bare repo")
        under(self.git("rev-parse", "--absolute-git-dir"), self.root)
        require(not (self.project / ".git/objects/info/alternates").exists(),
                "fixture must not share an object store")
        for row in self.git("worktree", "list", "--porcelain").splitlines():
            if row.startswith("worktree "):
                under(row.removeprefix("worktree "), self.root)

    def git(self, *args, cwd=None):
        return run([self.git_bin, *args], cwd or self.project, self.env)["stdout"].strip()

    def write(self, name, content, cwd=None):
        path = under((cwd or self.project) / name, self.root)
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content)

    def commit(self, message, *paths, cwd=None):
        if paths:
            self.git("add", "--", *paths, cwd=cwd)
        self.git("commit", "-qm", message, cwd=cwd)
        return self.git("rev-parse", "HEAD", cwd=cwd)

    def refs(self):
        namespace = ("refs/heads", "refs/remotes/origin", "refs/wsx")
        return {
            "local": self.git("for-each-ref", "--format=%(refname) %(objectname)", *namespace),
            "origin": self.git("--git-dir", self.origin, "for-each-ref",
                               "--format=%(refname) %(objectname)", "refs/heads"),
            "head": self.git("rev-parse", "HEAD"),
            "worktrees": self.git("worktree", "list", "--porcelain"),
        }

    def wsx(self, verb, *args):
        self.check_scope()
        before = self.refs()
        receipt = run([self.bin / "wsx", verb, *args, "--json"], self.project,
                      self.env, check=False)
        receipt["json"] = json.loads(receipt["stdout"])
        require(receipt["json"]["command"] == verb, f"wrong WSX command receipt for {verb}")
        receipt["before"] = before
        receipt["after"] = self.refs()
        return receipt

    def start(self):
        self.check_scope()
        before = self.refs()
        observation = self.root / "agent.json"
        require(not observation.exists(), "start receipt must be fresh")
        result = run([self.bin / "devflow", "start", "--phase", PHASE, "--mode", "auto",
                      "--until", "plan", "--agent", "codex", self.project],
                     self.project, self.env, limit=55, check=False)
        result["observation"] = json.loads(observation.read_text()) if observation.exists() else None
        result["before"] = before
        result["after"] = self.refs()
        runner_result = self.root / "runner.json"
        result["runner"] = json.loads(runner_result.read_text()) if runner_result.exists() else None
        return result

    def branch_path(self, result):
        payload = result["json"]
        require(result["exit"] == 0 and payload["branch"] == BRANCH, "WSX did not provision branch")
        path = under(self.project / payload["worktree"], self.root)
        require(self.git("branch", "--show-current", cwd=path) == payload["branch"],
                "WSX returned a different branch than the live worktree")
        require(self.git("rev-parse", "HEAD", cwd=path) == payload["tip"],
                "WSX returned a different tip than the live worktree")
        return path


def child_tool(name, args):
    root = Path(os.environ["WSX_TRIAL_FIXTURE"]).resolve()
    env = os.environ.copy()
    if name == "systemctl":
        if "Version" in args:
            print("257")
        elif "ActiveState" in args:
            print("inactive")
        elif "LoadState,Result" in args:
            print("LoadState=not-found\nResult=success")
        else:
            raise SystemExit(f"unhandled fixture systemctl arguments: {args}")
        return
    if name == "loginctl":
        raise SystemExit(f"unhandled fixture loginctl arguments: {args}")
    if name == "systemd-run":
        runner = args[args.index("--") + 1:]
        expected_exe = (root / "bin/devflow").resolve()
        project = root / "devflow"
        require(Path(runner[0]).resolve() == expected_exe and
                runner[1:] == ["__runner", "--project", str(project), "--phase", PHASE],
                f"unexpected service launch: {runner}")
        # Save the stock start state immediately before the actual runner reads
        # it. The adapted trial changes only its isolated fixture fields.
        shutil.copyfile(project / f".devflow/state-{PHASE}.json", root / "launch-state.json")
        dump(root / "runner.json", run(runner, project, env, limit=30, check=False))
        return
    if args == ["--version"]:
        print("codex-cli 0.100.0")
        return
    require(name == "codex" and args[:3] == ["-a", "never", "exec"], f"unexpected observer request: {args}")
    cwd = under(Path.cwd(), root)
    require(cwd.is_relative_to(root / "devflow"), f"observer cwd escaped its project: {cwd}")
    git = root / "bin/git"
    wsx = root / "bin/wsx"
    require(shutil.which("git", path=env["PATH"]) == str(git) and
            shutil.which("wsx", path=env["PATH"]) == str(wsx), "unexpected observer PATH")
    def git_read(*argv):
        return run([git, *argv], cwd, env)["stdout"].strip()

    before = git_read("rev-parse", "HEAD")
    branch = git_read("branch", "--show-current")
    common = under(git_read("rev-parse", "--path-format=absolute", "--git-common-dir"), root)
    require(common == root / "devflow/.git", "unexpected observer Git common dir")
    plan = cwd / f".planning/phases/{PHASE}-trial/{PHASE}-01-PLAN.md"
    plan.parent.mkdir(parents=True, exist_ok=True)
    plan.write_text(f"---\nphase: {PHASE}-trial\nplan: 01\ntype: execute\nautonomous: true\n---\n\n"
                    "<tasks>\n<task type=\"auto\"><name>observer result</name></task>\n</tasks>\n")
    git_read("add", "--", str(plan))
    git_read("commit", "-qm", "docs(77-01): record synthetic observer result")
    dump(root / "agent.json", {
        "cwd": str(cwd), "branch": branch, "before": before, "head": git_read("rev-parse", "HEAD"),
        "side_effect": str(plan.relative_to(cwd)), "git": identity(git, cwd, env),
        "git_exec_path": git_read("--exec-path"), "wsx": identity(wsx, cwd, env),
    })
    for event in (
        {"type": "thread.started", "thread_id": "trial-fake"},
        {"type": "turn.started"},
        {"type": "item.completed", "item": {
            "id": "item_0", "type": "agent_message",
            "text": 'observation recorded\nDEVFLOW_RESULT: {"status":"success","commits":1}',
        }},
        {"type": "turn.completed", "usage": {
            "input_tokens": 1, "cached_input_tokens": 0, "output_tokens": 1,
        }},
    ):
        print(json.dumps(event))


def assert_observation(fixture, observation, path, branch, tip):
    require(observation is not None, "observer never ran")
    require(observation["cwd"] == str(path), "observer used wrong worktree path")
    require(observation["branch"] == branch, "observer used wrong branch")
    require(observation["before"] == tip, "observer started from wrong commit")
    effect = under(path / observation["side_effect"], fixture.root)
    require(effect.is_file() and fixture.git("rev-parse", "HEAD", cwd=path) == observation["head"],
            "observer side effect or commit is missing")
    require(fixture.git("rev-parse", "HEAD^", cwd=path) == tip and
            fixture.git("diff-tree", "--no-commit-id", "--name-only", "-r", "HEAD",
                        cwd=path) == observation["side_effect"],
            "observer side effect is not its own child of the expected tip")


def tracer(make_fixture, tools, context, out):
    stock = make_fixture("stock")
    stock_result = stock.start()
    evidence = {"tools": tools, "context": context, "stock": stock_result}
    dump(out, evidence)
    stock_path = stock.project / f".worktrees/phase-{PHASE}"
    starting_tip = stock.git("rev-parse", WORKSPACE)
    observation = stock_result["observation"]
    require(stock_result["exit"] == 0, f"stock control did not complete: {stock_result['stdout']}; "
            f"{stock_result['stderr']}; runner: {stock_result['runner']}")
    for name, path, branch, reason in (
        ("wrong_path_control", stock_path.parent / BRANCH, BRANCH,
         "observer used wrong worktree path"),
        ("wrong_branch_control", stock_path, "feature/phase-78", "observer used wrong branch"),
    ):
        try:
            assert_observation(stock, observation, path, branch, starting_tip)
        except RuntimeError as error:
            require(str(error) == reason, str(error))
            evidence[name] = {"rejected": True, "reason": str(error)}
        else:
            raise RuntimeError(f"{name} passed")
    assert_observation(stock, observation, stock_path, BRANCH, starting_tip)
    provisioned = make_fixture("wsx-provisioned")
    sync = provisioned.wsx("sync")
    require(sync["exit"] == 0, f"WSX provisioning sync failed: {sync}")
    new = provisioned.wsx("new", "--no-sync", BRANCH)
    path = provisioned.branch_path(new)
    provisioned_result = provisioned.start()
    evidence.update(sync=sync, new=new, stock_over_wsx=provisioned_result)
    dump(out, evidence)
    if provisioned_result["exit"] == 0:
        assert_observation(provisioned, provisioned_result["observation"], path, BRANCH,
                           new["json"]["tip"])
        evidence["result"] = "stock_uses_wsx_path"
    else:
        require(provisioned_result["before"] == provisioned_result["after"] and
                provisioned_result["observation"] is None, "failed start mutated trial state")
        state_path = provisioned.project / f".devflow/state-{PHASE}.json"
        require(not state_path.exists(), "stock refusal left a run state in the WSX fixture")
        require("left from an earlier run" in provisioned_result["stderr"],
                f"stock start failed before the expected branch refusal: {provisioned_result['stderr']}")
        stock_state = json.loads((stock.root / "launch-state.json").read_text())
        # Use actual start-produced state. Substitute only the new synthetic
        # project, the worktree returned by WSX, and its baseline commit.
        changed = {}
        updates = {"project_root": str(provisioned.project), "worktree_path": str(path)}
        for key, value in stock_state.items():
            if value == starting_tip:
                updates[key] = new["json"]["tip"]
        for key, value in updates.items():
            require(key in stock_state, f"runner state does not contain {key}")
            if value != stock_state[key]:
                changed[key] = {"before": stock_state[key], "after": value}
                stock_state[key] = value
        state_path.parent.mkdir(exist_ok=True)
        dump(state_path, stock_state)
        runner = run([provisioned.bin / "devflow", "__runner", "--project", provisioned.project,
                      "--phase", PHASE], provisioned.project, provisioned.env, limit=35, check=False)
        observed_path = provisioned.root / "agent.json"
        adapted_observation = json.loads(observed_path.read_text()) if observed_path.exists() else None
        evidence["adapted"] = {"state_delta": changed, "runner": runner,
                               "observation": adapted_observation}
        if adapted_observation is None:
            evidence["result"] = "runner_blocked"
            evidence["adapted"]["blocker"] = (
                f"real runner exit {runner['exit']} did not produce an agent observation. "
                "See exact runner output in this receipt."
            )
        else:
            assert_observation(provisioned, adapted_observation, path, BRANCH, new["json"]["tip"])
            evidence["result"] = "adapted_runner_uses_wsx_path"
    dump(out, evidence)
    print(f"tracer: {evidence['result']}; receipt {out}")


def is_ancestor(fixture, older, newer):
    status = run([fixture.git_bin, "merge-base", "--is-ancestor", older, newer],
                 fixture.project, fixture.env, check=False)
    require(status["exit"] in (0, 1), f"could not check ancestry: {status}")
    return status["exit"] == 0


def outcome(receipt, expected):
    require(receipt["exit"] == 0 and receipt["json"]["outcome"] == expected,
            f"expected {expected}, got {receipt}")


def refusal(receipt, expected):
    require(receipt["exit"] == 1 and receipt["json"]["refusal"]["kind"] == expected,
            f"expected refusal {expected}, got {receipt}")


def create_branch(fixture):
    result = fixture.wsx("new", "--no-sync", BRANCH)
    outcome(result, "created")
    return result, fixture.branch_path(result)


def unique_commit(fixture, path):
    fixture.write("trial-unique.txt", "synthetic work that must survive refusal\n", path)
    return fixture.commit("add trial-only content", "trial-unique.txt", cwd=path)


def preserved(fixture, path, tip):
    require(path.is_dir() and fixture.git("rev-parse", f"refs/heads/{BRANCH}") == tip and
            (path / "trial-unique.txt").read_text() == "synthetic work that must survive refusal\n",
            "refusal did not preserve the fixture's unique work")


def removed(fixture, path):
    afterward = fixture.refs()
    require(not path.exists() and f"refs/heads/{BRANCH} " not in afterward["local"] and
            f"refs/wsx/new/{BRANCH} " not in afterward["local"],
            "WSX reported removal but the branch, worktree or record remains")


def land_in_integration(fixture, tip):
    # Reproduce a completed PR through a local integration checkout and
    # fast-forward its bare origin before invoking WSX's safe removal.
    integration = fixture.root / "integration"
    fixture.git("worktree", "add", "-q", integration, "develop")
    fixture.git("cherry-pick", tip, cwd=integration)
    fixture.git("push", "-q", "origin", "develop", cwd=integration)
    result = fixture.wsx("sync")
    require(result["exit"] == 0 and
            fixture.git("rev-parse", "refs/heads/develop") ==
            fixture.git("--git-dir", fixture.origin, "rev-parse", "refs/heads/develop"),
            "integration fixture did not publish the matching change")
    return result


def matrix(make_fixture, tools, context, out, handoff):
    tracer_path = out.parent / "tracer.json"
    previous = json.loads(tracer_path.read_text())
    require(previous["context"] == context and previous["tools"] == tools and
            previous["wrong_path_control"]["rejected"], "tracer provenance is stale or incomplete")
    evidence = {"context": context, "tools": tools, "tracer": str(tracer_path), "cases": []}

    def record(case, expected, verdict, **receipts):
        evidence["cases"].append({"id": case, "expected": expected, "verdict": verdict,
                                  "receipts": receipts})
        dump(out, evidence)

    fixture = make_fixture("sequence")
    sync = fixture.wsx("sync")
    require(sync["exit"] == 0, f"sync failed: {sync}")
    record("sync", "sync the workspace from local origin", "observed", command=sync)
    new, path = create_branch(fixture)
    record("new", "use the WSX-provisioned branch and worktree", "observed", command=new)
    tip = unique_commit(fixture, path)
    fixture.write(".planning/workspace-progress.md", "# Synthetic progress\n")
    workspace_tip = fixture.commit("advance workspace independently", ".planning/workspace-progress.md")
    update = fixture.wsx("update", BRANCH)
    outcome(update, "merged")
    branch_tip = fixture.git("rev-parse", "HEAD", cwd=path)
    require(is_ancestor(fixture, tip, branch_tip) and is_ancestor(fixture, workspace_tip, branch_tip),
            "update did not preserve both histories")
    preserved(fixture, path, branch_tip)
    record("update", "merge workspace into a started branch and preserve its work",
           "observed", command=update, prior_tip=tip, workspace_tip=workspace_tip,
           branch_tip=branch_tip)
    land = fixture.wsx("land", BRANCH)
    outcome(land, "merged")
    require(is_ancestor(fixture, branch_tip, WORKSPACE), "land failed to preserve branch ancestry")
    record("land", "merge the phase into the workspace", "observed", command=land)
    rm = fixture.wsx("rm", BRANCH)
    refusal(rm, "not_landed")
    preserved(fixture, path, branch_tip)
    require(rm["before"] == rm["after"], "rm after land mutated refs despite refusal")
    record("rm", "refuse removal after land until integration contains the work",
           "refused_as_expected", command=rm)

    fixture = make_fixture("reattach")
    _, path = create_branch(fixture)
    tip = unique_commit(fixture, path)
    start = fixture.start()
    require(start["exit"] == 1 and "left from an earlier run" in start["stderr"] and
            start["before"] == start["after"], "expected stock leftover-branch refusal")
    fixture.git("worktree", "remove", path)
    require(not path.exists(), "fixture reattachment path already exists")
    new = fixture.wsx("new", "--no-sync", BRANCH)
    outcome(new, "attached")
    require(fixture.branch_path(new) == path, "reattachment returned another worktree")
    preserved(fixture, path, tip)
    record("reattach", "attach the same branch and preserve its work after a refused start",
           "observed", start=start, command=new, tip=tip)

    fixture = make_fixture("active-sibling")
    sibling_branch = "feature/phase-78"
    sibling_new = fixture.wsx("new", "--no-sync", sibling_branch)
    outcome(sibling_new, "created")
    sibling = under(fixture.project / sibling_new["json"]["worktree"], fixture.root)
    sibling_tip = fixture.git("rev-parse", "HEAD", cwd=sibling)
    fixture.write("in-progress.txt", "synthetic sibling edit\n", sibling)
    # A live child keeps the sibling directory as its cwd. It is our own
    # process and is reaped even if an assertion raises.
    with subprocess.Popen([sys.executable, "-c", "import sys; sys.stdin.read()"], cwd=sibling,
                          env=fixture.env, stdin=subprocess.PIPE) as holder:
        try:
            require(holder.poll() is None, "sibling holder did not start")
            sibling_snapshot = (sibling / "in-progress.txt").read_bytes()
            sync = fixture.wsx("sync")
            require(sync["exit"] == 0, "sync refused with a sibling in progress")
            new, path = create_branch(fixture)
            update = fixture.wsx("update", BRANCH)
            outcome(update, "up_to_date")
            rm = fixture.wsx("rm", BRANCH)
            outcome(rm, "removed")
            removed(fixture, path)
            require(holder.poll() is None and fixture.git("rev-parse", "HEAD", cwd=sibling) ==
                    sibling_tip and (sibling / "in-progress.txt").read_bytes() == sibling_snapshot,
                    "operation disturbed the live sibling or its work")
            record("active_sibling", "sync, create, update and remove without disturbing sibling",
                   "observed", sibling=sibling_new, sync=sync, new=new, update=update, rm=rm,
                   holder_pid=holder.pid, sibling_tip=sibling_tip,
                   witness_before=sibling_snapshot.decode(), witness_after=sibling_snapshot.decode())
        finally:
            holder.communicate(timeout=5)

    fixture = make_fixture("safe-cleanup")
    _, path = create_branch(fixture)
    tip = unique_commit(fixture, path)
    land = fixture.wsx("land", BRANCH)
    outcome(land, "merged")
    sync = land_in_integration(fixture, tip)
    require(fixture.git("show", "develop:trial-unique.txt") == "synthetic work that must survive refusal",
            "fixture did not integrate the unique bytes before rm")
    rm = fixture.wsx("rm", BRANCH)
    outcome(rm, "removed")
    removed(fixture, path)
    require(is_ancestor(fixture, tip, WORKSPACE) and
            fixture.git("show", "develop:trial-unique.txt") == "synthetic work that must survive refusal",
            "safe cleanup lost integrated work")
    record("safe_cleanup", "remove a merged branch whose change is in integration",
           "observed", land=land, sync=sync, command=rm, tip=tip)

    fixture = make_fixture("unique-work-refusal")
    _, path = create_branch(fixture)
    tip = unique_commit(fixture, path)
    rm = fixture.wsx("rm", BRANCH)
    refusal(rm, "not_merged")
    require(rm["before"] == rm["after"] and not is_ancestor(fixture, tip, WORKSPACE),
            "unmerged control did not preserve refs or was already merged")
    preserved(fixture, path, tip)
    record("unique_work_refused", "preserve a unique unmerged commit", "refused_as_expected",
           command=rm, tip=tip)

    fixture = make_fixture("forced-discard")
    _, path = create_branch(fixture)
    tip = unique_commit(fixture, path)
    before = fixture.wsx("rm", BRANCH)
    refusal(before, "not_merged")
    preserved(fixture, path, tip)
    after = fixture.wsx("rm", "--force", BRANCH)
    outcome(after, "removed")
    removed(fixture, path)
    require(not is_ancestor(fixture, tip, WORKSPACE), "force control accidentally merged work")
    record("forced_discard", "discard a distinct fixture's unmerged work only with --force",
           "observed", before_force=before, command=after, tip=tip)

    expected_cases = {"sync", "new", "update", "land", "rm", "reattach",
                      "active_sibling", "safe_cleanup", "unique_work_refused", "forced_discard"}
    require({entry["id"] for entry in evidence["cases"]} == expected_cases and
            len(evidence["cases"]) == len(expected_cases), "missing or duplicated lifecycle case")
    write_handoff(handoff, evidence, previous, out)
    print(f"matrix: {len(evidence['cases'])} observed cases; receipt {out}")


def write_handoff(handoff, evidence, tracer, receipt):
    context = evidence["context"]
    tools = evidence["tools"]
    wsx = tools["candidate_wsx"]
    git = tools["git"]
    devflow = tools["installed_devflow"]
    stock = tracer["stock"]
    provisioned = tracer["stock_over_wsx"]
    adapted = tracer.get("adapted", {})
    lines = [
        "# Phase 14 DevFlow handoff", "",
        "## Trial provenance", "",
        f"- WSX candidate `{context['WSX_PHASE14_TRIAL_CANDIDATE']}`. Build log `wsx-build.log`.",
        f"- Candidate executable `{wsx['realpath']}`, `{wsx['version']}`, SHA-256 `{wsx['sha256']}`.",
        f"- DevFlow `{devflow['realpath']}`, `{devflow['version']}`, SHA-256 `{devflow['sha256']}`.",
        f"- Git `{git['realpath']}`, `{git['version']}`, helpers `{tools['git_exec_path']}`.",
        f"- Raw evidence directory `{receipt.parent}`. See `tracer.json` and `{receipt.name}`.",
        "- Each trial used a disposable DevFlow snapshot, a separate local origin and synthetic settings.",
        "- The fixture used a service-manager double and synthetic Codex observer. DevFlow's start "
        "command, runner, Git and WSX binaries were real. This trial covers runner path handling.",
        "",
        "## Stock launch and WSX integration", "",
        f"- Fresh stock start exited {stock['exit']}. The runner exited {stock['runner']['exit']} "
        f"and the observer committed in `{stock['observation']['branch']}` at "
        f"`{Path(stock['observation']['cwd']).relative_to(stock['cwd'])}`.",
        f"- After WSX created `{tracer['new']['json']['branch']}`, stock start exited "
        f"{provisioned['exit']}. The exact refusal and unchanged refs are in "
        "`tracer.json: stock_over_wsx`.",
        f"- Runner outcome `{tracer['result']}`. The recorded start-state substitutions are in "
        "`tracer.json: adapted.state_delta` when the adapter ran.",
    ]
    if adapted.get("observation"):
        observation = adapted["observation"]
        lines.append(f"- The adapted runner used WSX's returned worktree and branch. The observer "
                     f"committed `{observation['side_effect']}` and resolved "
                     f"`{observation['git']['version']}` and `{observation['wsx']['version']}` "
                     "with the same binary hashes as the trial.")
    if adapted.get("blocker"):
        lines.append(f"- {adapted['blocker']}")
    lines.extend([
        "- The independent path and branch checks rejected deliberately wrong values.",
        "", "## Lifecycle results", "",
        "Fixture readiness applies to these observed states. Phase 14 still has compatibility, "
        "file-preservation and release checks to complete.", "",
        "| Case | Expected caller behavior | Observed result | Receipt |",
        "| --- | --- | --- | --- |",
    ])
    for entry in evidence["cases"]:
        details = []
        for key, item in entry["receipts"].items():
            if isinstance(item, dict) and "json" in item:
                result = item["json"]
                code = (result.get("refusal") or result.get("error") or {}).get("kind")
                details.append(f"`{key}` exit {item['exit']}, `{code or result['outcome']}`")
        lines.append(f"| `{entry['id']}` | {entry['expected']} | "
                     f"{', '.join(details)} | `{receipt.name}: {entry['id']}` |")
    lines.extend([
        "", "The active sibling fixture used a live synthetic process and checked its edit and branch tip.",
        "", "## Pending measurements", "",
        "- Base states, initialization, ignored-file loss controls and named-base ancestry are in 14-02.",
        "- DevFlow CI Git provenance, issue replay and spike-asset dispositions are in later Phase 14 plans.",
        "- The operator owns adoption policy, including mandatory WSX, ignored settings and unmerged chaining.",
    ])
    handoff.write_text("\n".join(lines) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stage", choices=["tracer", "matrix"])
    parser.add_argument("--out", required=True, type=Path)
    parser.add_argument("--handoff", type=Path)
    options = parser.parse_args()
    context_dir = Path(os.environ["WSX_PHASE14_EVIDENCE"]).resolve(strict=True)
    require(context_dir.stat().st_uid == os.getuid() and context_dir.stat().st_mode & 0o077 == 0,
            "evidence directory must be owner-only")
    context = json.loads((context_dir / "run.json").read_text())
    require(context["run_id"] == context_dir.name, "unexpected trial run ID")
    for name in ("WSX_PHASE14_WORKSPACE", "WSX_PHASE14_EVIDENCE",
                 "WSX_PHASE14_DEVFLOW_ROOT", "WSX_PHASE14_TRIAL_CANDIDATE"):
        require(os.environ[name] == context[name], f"run descriptor mismatch: {name}")
    run_env = {"PATH": SYSTEM_PATH}
    cwd = Path.cwd().resolve()
    require(str(cwd) == context["phase_worktree"], "run from the authorized phase worktree")
    git = Path(shutil.which("git", path=SYSTEM_PATH)).resolve(strict=True)
    def git_read(root, *argv):
        return run([git, *argv], root, run_env)["stdout"].strip()

    require(git_read(cwd, "symbolic-ref", "HEAD") == context["authorized_phase_ref"],
            "unexpected worktree branch")
    require(git_read(cwd, "rev-parse", "--path-format=absolute", "--git-common-dir") ==
            context["git_common_dir"], "unexpected git common directory")
    require(run([git, "merge-base", "--is-ancestor", context["WSX_PHASE14_TRIAL_CANDIDATE"],
                 "HEAD"], cwd, run_env, check=False)["exit"] == 0, "wrong trial ancestry")
    source = Path(context["WSX_PHASE14_DEVFLOW_ROOT"]).resolve(strict=True)
    revision = context["WSX_PHASE14_DEVFLOW_REVISION"]
    require(git_read(source, "rev-parse", "HEAD") == revision, "wrong DevFlow source checkout")
    require(run([git, "merge-base", "--is-ancestor", DEVFLOW_MERGE,
                 revision], source, run_env, check=False)["exit"] == 0, "DevFlow lacks merged #665")
    tools = {"git": identity(git, cwd, run_env),
             "git_exec_path": git_read(cwd, "--exec-path")}
    build_root = Path((context_dir / "candidate-build-root").read_text().strip()).resolve(strict=True)
    scratch = Path(os.environ["TMPDIR"]).resolve(strict=True)
    wsx = under(build_root / "target/debug/wsx", scratch)
    devflow = Path(shutil.which("devflow")).resolve(strict=True)
    tools["candidate_wsx"] = identity(wsx, cwd, run_env)
    tools["installed_devflow"] = identity(devflow, cwd, run_env)
    require(f"({revision}, clean)" in tools["installed_devflow"]["version"],
            "installed DevFlow revision does not match source")
    operator_wsx = shutil.which("wsx")
    if operator_wsx:
        tools["operator_wsx_unattested_revision"] = identity(operator_wsx, cwd, run_env)
    out = under(options.out, context_dir)
    with tempfile.TemporaryDirectory(prefix="wsx-trial-", dir=scratch) as directory:
        root = Path(directory).resolve()
        seed = root / "snapshot"
        seed_bin = root / "bin"
        seed_bin.mkdir()
        seed_env = fixture_env(root, seed_bin)
        # WSX refuses to sync a history with a shallow boundary. Build one
        # full, single-branch object snapshot and copy it into each fixture.
        run([git, "clone", "-q", "--single-branch", "--no-tags", "--no-local",
             "--no-checkout", source, seed], root, seed_env, limit=180)
        require(git_read(seed, "rev-parse", "HEAD") == revision and
                git_read(seed, "rev-parse", "--is-shallow-repository") == "false",
                "the copied source is shallow or does not match the selected revision")

        def make_fixture(name):
            return Fixture(root / name, seed, revision, git, devflow, wsx)

        if options.stage == "tracer":
            tracer(make_fixture, tools, context, out)
        else:
            require(options.handoff is not None, "matrix requires --handoff")
            handoff = under(options.handoff, cwd)
            require(handoff == Path(__file__).resolve().parent / "14-DEVFLOW.md",
                    "refusing handoff outside the designated phase report")
            matrix(make_fixture, tools, context, out, handoff)


if __name__ == "__main__":
    try:
        main()
    except (RuntimeError, OSError, ValueError) as error:
        sys.exit(f"Phase 14 trial: {error}")
