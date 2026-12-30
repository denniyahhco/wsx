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
        self.git("--git-dir", self.origin, "config", "receive.shallowUpdate", "true")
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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stage", choices=["tracer"])
    parser.add_argument("--out", required=True, type=Path)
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
        run([git, "clone", "-q", "--depth", "1", "--single-branch", "--no-local",
             "--no-checkout", source, seed], root, seed_env, limit=90)
        require(git_read(seed, "rev-parse", "HEAD") == revision, "cloned the wrong source tip")

        def make_fixture(name):
            return Fixture(root / name, seed, revision, git, devflow, wsx)

        tracer(make_fixture, tools, context, out)


if __name__ == "__main__":
    try:
        main()
    except (RuntimeError, OSError, ValueError) as error:
        sys.exit(f"Phase 14 trial: {error}")
