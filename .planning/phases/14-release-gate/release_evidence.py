"""Reconcile the final release receipt with Git and the raw test evidence."""

import argparse
import ast
import copy
import hashlib
import json
import re
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET
from collections import Counter
from pathlib import Path

CHECKS = (
    "fmt",
    "clippy",
    "deny",
    "oracle",
    "git_floor",
    "git_pinned",
    "git_current",
    "mutants",
)
LANES = {
    "floor": (
        "2.55.0",
        "/usr/local/bin/git",
        "ed0fff62c12b907f23517b7031d21fecb922db48e480b5b6445f1b63e6cd605c",
    ),
    "pinned": (
        "2.56.1",
        "/usr/local/bin/git",
        "5e5e3011e49615233e043a21066d7392d62e097e1e27bdd6905edafe94ce0ed7",
    ),
    "current": (
        "2.98.0",
        "/usr/bin/git",
        "f672a973ee8a4ac91d3be6d8ef5fee4949afb3336434ef83040a66b7efeaa2ec",
    ),
}
IMAGE = "sha256:b7d424781c0e8b5b2897f0c57cb69a15675cc2bbd260be24dce6e0672914830e"
PHASE_REF = "refs/heads/feature/phase-14"
MUTATION_VERIFIER = "mutation-05/reconcile.py"
MUTATION_VERIFIER_DIGEST = (
    "c3ef75f09f62ae96efaf38c03e14ecfdf4aa87d60ebf30276f3bc94f899fe24b"
)
MUTATION_CLUSTERS = {
    "matcher": ("matcher",),
    "scope": ("scope",),
    "personal": ("personal",),
    "guard_range": ("guard-core", "guard-git"),
}
PROBES = {
    "fixed-path": "hermeticity::hermetic_git_is_at_least_2_55",
    "rust": "signing::sync_merge_signed::rust",
    "oracle": "signing::sync_merge_signed::oracle",
    "hook": "contract::installed_hooks_coexist_during_commit_push_and_cut",
    "forwarded": "contract::rm_removes_a_landed_branch_through_a_pass_through_git",
}
HARNESS = "wsx::harness"
SIGNING = "signing::sync_merge_signed::rust"
REGISTRY = "registry::rust_sides_not_enabled"
FIXED_CONTROLS = {
    "scenario::fixed_case_differing_on_oracle_passes",
    "scenario::fixed_record_drift_fails_on_oracle",
    "scenario::fixed_record_reordering_expected_refs_fails_on_oracle",
    "scenario::fixed_record_using_unchanged_for_listed_refs_fails_on_oracle",
}
NEXTEST_RUN = (
    "==> cargo nextest run --locked --workspace --no-fail-fast --no-tests=fail"
)
TRACE_STRING = r'"(?:[^"\\]|\\.)*"'
TRACE_EXEC = re.compile(
    rf"^\s*(\d+)\s+execve\(({TRACE_STRING}), \[({TRACE_STRING})(.*?)\], "
    r"(?:0x[0-9a-f]+|NULL).*?\) = 0$"
)
SCOPE = "Phase 15 owns cutover and oracle retirement. DevFlow adoption of operations with unresolved silent loss remains an operator decision."


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def git(repo, *argv):
    return subprocess.check_output(["git", "-C", str(repo), *argv])


def full_commit(repo, value):
    object_format = git(repo, "rev-parse", "--show-object-format").decode().strip()
    length = {"sha1": 40, "sha256": 64}[object_format]
    require(
        isinstance(value, str) and re.fullmatch(rf"[a-f0-9]{{{length}}}", value),
        "candidate must be a full Git object ID",
    )
    actual = git(
        repo, "rev-parse", "--verify", "--end-of-options", f"{value}^{{commit}}"
    )
    require(
        actual.decode().strip() == value, "candidate must resolve to its own commit"
    )
    return value


def source_tree(repo, commit):
    return b"".join(
        line
        for line in git(repo, "ls-tree", "-r", "--full-tree", commit).splitlines(
            keepends=True
        )
        if not line.split(b"\t", 1)[1].startswith(b".planning/")
    )


def digest(data):
    return hashlib.sha256(data).hexdigest()


def contained(root, filename):
    relative = Path(filename)
    require(
        not relative.is_absolute() and ".." not in relative.parts,
        "artifact escapes evidence directory",
    )
    path = (root / relative).resolve()
    require(path.is_relative_to(root), "artifact escapes evidence directory")
    require(path.is_file(), f"missing evidence attachment: {filename}")
    return path


def attachment(root, receipt, expected):
    require(
        isinstance(receipt, dict) and set(receipt) == {"path", "sha256"},
        "missing evidence attachment",
    )
    path = contained(root, receipt["path"])
    require(
        receipt["path"] == expected and path == (root / expected).resolve(),
        f"unexpected evidence attachment: {receipt['path']}",
    )
    data = path.read_bytes()
    require(digest(data) == receipt["sha256"], f"evidence digest mismatch: {expected}")
    return data


def source_scenarios(repo, candidate):
    def read(file):
        return git(repo, "show", f"{candidate}:tests/harness/{file}.rs").decode()

    modules = re.findall(r"\bharness_modules!\(\s*([a-z_,\s]+)\s*\);", read("main"))
    require(len(modules) == 1, "registered scenario module inventory unavailable")
    expected = set()
    for module in re.findall(r"[a-z_]+", modules[0]):
        blocks = re.findall(
            r"^scenarios!\s*\{(.*?)^\}", read(module), re.MULTILINE | re.DOTALL
        )
        require(len(blocks) == 1, f"{module}: missing scenario registration")
        for line in blocks[0].strip().splitlines():
            if not line.strip() or line.lstrip().startswith("//"):
                continue
            row = re.fullmatch(
                r"\s*(\w+):\s*(oracle|rust_only),\s*rust_enabled;\s*", line
            )
            require(row, f"{module}: unrecognized or disabled scenario registration")
            name, kind = row.groups()
            for side in ("rust", "oracle") if kind == "oracle" else ("rust",):
                identity = f"{module}::{name}::{side}"
                require(
                    identity not in expected,
                    f"duplicate registered scenario {identity}",
                )
                expected.add(identity)
    require(SIGNING in expected, "missing signed Rust scenario")
    return expected


def selected_tests(inventory):
    selected = {
        (binary, name)
        for binary, suite in inventory["rust-suites"].items()
        for name, testcase in suite.get("testcases", {}).items()
        if testcase["ignored"] is False
        and testcase["filter-match"]["status"] == "matches"
    }
    require(selected, "empty selected nextest inventory")
    return selected


def executed_tests(junit, selected):
    document = ET.fromstring(junit)
    require(
        document.tag == "testsuites"
        and all(document.get(key) == "0" for key in ("failures", "errors", "skipped")),
        "JUnit contains invalid or unsuccessful results",
    )
    observed = Counter()
    for case in document.findall(".//testcase"):
        require(
            not any(
                case.find(tag) is not None for tag in ("failure", "error", "skipped")
            ),
            "JUnit shows an unsuccessful selected test",
        )
        observed[(case.attrib["classname"], case.attrib["name"])] += 1
    require(
        set(observed) == selected
        and all(count == 1 for count in observed.values())
        and int(document.attrib["tests"]) == len(observed),
        "JUnit selected identity mismatch",
    )
    return set(observed)


def zero_disabled(output):
    require(
        re.findall(r"^\s*Rust side not enabled \((\d+)\):\s*$", output, re.MULTILINE)
        == ["0"],
        "missing exact zero-disabled registry report",
    )


def verify_git_trace(trace, name, probe, executable, allowed, harness):
    target = Path(harness).parent.parent.parent / "tmp"
    waiting = {}
    wrappers = set()
    saw_git = False
    for line in trace.splitlines():
        if not re.match(
            r"^\s*\d+\s+(?:execve(?:at)?\(|<\.\.\. execve(?:at)? resumed>)", line
        ):
            continue
        require(
            "<unfinished ...>" not in line,
            f"{name}/{probe} contains an incomplete execution record",
        )
        if not line.endswith(" = 0"):
            continue
        event = TRACE_EXEC.fullmatch(line)
        require(
            event is not None,
            f"{name}/{probe} contains an unbound successful execution",
        )
        pid, path, argv0, arguments = event.groups()
        path, argv0 = ast.literal_eval(path), ast.literal_eval(argv0)
        if pid in waiting:
            require(
                path == executable and arguments == waiting.pop(pid),
                f"{name}/{probe} wrapper did not forward unchanged arguments to the measured Git",
            )
        if path == executable:
            saw_git = True
        if path in allowed:
            continue
        roles = (Path(path).name, Path(argv0).name)
        if not any(role == "git" or role.startswith("git-") for role in roles):
            continue
        wrapper = Path(path)
        fixture = wrapper.parent.parent
        require(
            probe == "forwarded"
            and wrapper.name == "git"
            and wrapper.parent.name == "wrapper-bin"
            and fixture.parent == target
            and re.fullmatch(
                r"harness-contract-rm_pass_through_git-[A-Za-z0-9]+", fixture.name
            ),
            f"{name}/{probe} reached an unexpected Git executable: {path}",
        )
        # The fixture uses exec, so its next successful execution must replace the
        # wrapper in the same process rather than merely running Git elsewhere.
        require(
            all(
                isinstance(arg, str)
                for arg in ast.literal_eval(f"[{argv0!r}{arguments}]")
            ),
            f"{name}/{probe} did not record complete wrapper arguments",
        )
        waiting[pid] = arguments
        wrappers.add(path)
    require(not waiting, f"{name}/{probe} wrapper did not forward to the measured Git")
    require(saw_git, f"{name}/{probe} never executed the expected Git")
    require(
        probe != "forwarded" or len(wrappers) == 1,
        f"{name} PATH replacement did not identify a unique forwarding wrapper",
    )


def verify_lane(root, folder, candidate, name, lane, scenarios):
    version, executable, fingerprint = LANES[name]
    require(lane["version"] == version, f"incorrect {name} Git version")
    require(
        lane["git_path"] == executable and lane["git_sha256"] == fingerprint,
        f"{name} Git executable identity mismatch",
    )
    require(
        lane["image"] == (None if name == "current" else IMAGE),
        f"{name} image mismatch",
    )

    def data(key, suffix):
        return attachment(root, lane["evidence"][key], f"{folder}/{suffix}")

    require(
        data("revision", f"{name}-tested-revision").decode().strip() == candidate,
        f"{name} measured a different candidate",
    )
    for tag in ("before", "after"):
        require(
            data(tag, f"{name}-{tag}.status") == b"",
            f"{name} measured a dirty checkout",
        )
    require(
        data("suite_exit", f"{name}-all.exit").strip() == b"0"
        and data("job_exit", f"{name}-job.exit").strip() == b"0",
        f"{name} command failed",
    )
    argv = data("suite_argv", f"{name}-all.argv").decode().rstrip("\0").split("\0")
    expected = {
        "current": ["scripts/check.sh", "all"],
        "pinned": ["scripts/check-in-container.sh", "all"],
        "floor": ["bash", str(root / folder / "run-floor.sh")],
    }[name]
    require(
        argv == expected and lane["argv"] == expected, f"wrong {name} suite invocation"
    )
    log = data("suite_log", f"{name}-all.log").decode()
    markers = (
        "==> cargo fmt --check",
        "==> cargo clippy --locked --workspace --all-targets -- -D warnings",
        "==> check.sh: all OK",
    )
    require(
        all(marker in log for marker in markers), f"incomplete {name} release commands"
    )
    invocations = [
        argv
        for argv in map(str.split, log.splitlines())
        if argv[:4] == ["==>", "cargo", "nextest", "run"]
    ]
    require(
        invocations == [NEXTEST_RUN.split()],
        f"{name} requires exactly one unfiltered nextest invocation",
    )
    zero_disabled(log)
    observations = f"{name}-observations"
    if name == "current":
        toolchain = data("toolchain", "current-toolchain.log").decode()
        require(
            f"tested revision {candidate}" in toolchain
            and "pre-run porcelain entries: 0" in toolchain
            and "cargo-nextest 0.9.148 OK" in toolchain
            and "cargo-deny 0.20.2 OK" in toolchain
            and re.search(
                r"^/[^\n]+/toolchains/1\.99\.1-[^\n]+/bin/cargo$",
                toolchain,
                re.MULTILINE,
            ),
            "native pinned toolchain and actual Cargo provenance missing",
        )
    elif name == "pinned":
        require(
            data("image_id", "pinned-image-id.log").decode().strip() == IMAGE,
            "pinned container image digest mismatch",
        )
    inventory = json.loads(data("inventory", f"{observations}/inventory.json"))
    selected = selected_tests(inventory)
    ran = executed_tests(data("junit", f"{observations}/junit.xml"), selected)
    require(
        re.findall(
            r"^\s*Summary \[[^\]]+\] (\d+) tests run: (\d+) passed", log, re.MULTILINE
        )
        == [(str(len(ran)), str(len(ran)))],
        f"{name} suite log and JUnit disagree",
    )
    require(lane["passed"] == len(ran), f"{name} recorded test count mismatch")
    observed_scenarios = {
        test
        for binary, test in ran
        if binary == HARNESS and test.endswith(("::rust", "::oracle"))
    }
    require(
        observed_scenarios == scenarios,
        f"{name} missing or extra registered scenario side",
    )
    require(
        {
            (HARNESS, test)
            for test in FIXED_CONTROLS
            | {REGISTRY, "registry::every_scenario_is_well_formed"}
        }
        <= ran,
        f"{name} missing registry or fixed-oracle controls",
    )

    provenance = data("git", f"{observations}/git-provenance.log").decode().splitlines()
    helpers = (
        "/usr/libexec/git-core" if name == "current" else "/usr/local/libexec/git-core"
    )
    allowed = {
        executable,
        *(
            f"{helpers}/{helper}"
            for helper in ("git", "git-receive-pack", "git-upload-pack")
        ),
    }
    require(
        {
            f"outer={executable}",
            f"child={executable}",
            f"git version {version}",
            helpers,
        }
        <= set(provenance),
        f"{name} missing Git provenance",
    )
    for path in allowed:
        observed = {line for line in provenance if line.partition("  ")[2] == path}
        require(
            observed == {f"{fingerprint}  {path}"},
            f"{name} Git helper fingerprint mismatch: {path}",
        )
    require(
        f"hermetic git: git version {version}"
        in data("fixed_stdout", f"{observations}/fixed-path.log").decode().splitlines(),
        f"{name} fixture fixed PATH version mismatch",
    )
    for probe, test in PROBES.items():
        stdout = data(f"{probe}_stdout", f"{observations}/{probe}.log").decode()
        require(
            f"test {test} ... ok" in stdout.splitlines()
            and re.search(
                r"^test result: ok\. 1 passed; 0 failed; 0 ignored;",
                stdout,
                re.MULTILINE,
            ),
            f"{name}/{probe} fixture did not pass",
        )
        trace = data(f"{probe}_trace", f"{observations}/{probe}.trace").decode()
        verify_git_trace(
            trace,
            name,
            probe,
            executable,
            allowed,
            inventory["rust-suites"][HARNESS]["binary-path"],
        )
    return len(ran)


def verify_mutations(repo, root, candidate, check):
    evidence = check["evidence"]
    raw = json.loads(attachment(root, evidence["receipt"], "mutations-final.json"))
    verifier = attachment(root, evidence["verifier"], MUTATION_VERIFIER)
    require(
        digest(verifier) == MUTATION_VERIFIER_DIGEST,
        "mutation verifier digest mismatch",
    )
    locations = json.loads(
        attachment(root, evidence["shards"], "mutation-05/final-shard-directories.json")
    )
    equivalences = json.loads(
        attachment(root, evidence["equivalence"], "mutation-05/equivalences.json")
    )
    # The mutation runner excludes workspace-only agent policy as well as planning files.
    mutation_inputs = b"".join(
        line
        for line in source_tree(repo, candidate).splitlines(keepends=True)
        if not line.endswith(b"\tAGENTS.md\n")
    )
    require(
        raw["tested_revision"] == candidate
        and raw["source_input_tree_sha256"] == digest(mutation_inputs),
        "stale mutation tested inputs",
    )
    required_shards = {
        shard for shards in MUTATION_CLUSTERS.values() for shard in shards
    }
    require(
        set(locations) == required_shards
        and all(
            location == f"mutation-05/{shard}-{candidate[:12]}"
            for shard, location in locations.items()
        ),
        "mutation shard scope mismatch",
    )
    clusters = {row["id"]: row for row in raw["clusters"]}
    require(
        set(clusters) == set(MUTATION_CLUSTERS)
        and len(clusters) == len(raw["clusters"]),
        "mutation cluster identity mismatch",
    )
    seen = set()
    survivors = set()
    measured_totals = Counter()
    for name, names in MUTATION_CLUSTERS.items():
        rows = []
        for shard in names:
            location = locations[shard]
            contained(root, f"{location}/source.sha")
            # Pass the digest-checked validator bytes, rather than reopening the script.
            observed = json.loads(
                subprocess.check_output(
                    [
                        sys.executable,
                        "-",
                        "--repo",
                        str(repo),
                        "--candidate",
                        candidate,
                        "--evidence",
                        str(root),
                        "--only",
                        shard,
                        "--directories",
                        str(root / "mutation-05/final-shard-directories.json"),
                        "--equivalences",
                        str(root / "mutation-05/equivalences.json"),
                    ],
                    input=verifier,
                )
            )
            identities = observed["identities"]
            require(
                not seen.intersection(identities),
                "duplicate executed mutation identity",
            )
            seen.update(identities)
            survivors.update(
                identity
                for identity, row in identities.items()
                if row["status"] == "missed"
            )
            rows.append(observed)
        cluster = clusters[name]
        require(
            cluster["shards"] == rows,
            "mutation receipt disagrees with raw shard outcomes",
        )
        totals = {
            key: sum(row[key] for row in rows)
            for key in ("listed", "caught", "unviable", "missed", "timeouts")
        }
        require(
            all(cluster[key] == value for key, value in totals.items()),
            "mutation totals mismatch",
        )
        measured_totals.update(totals)
    require(
        seen
        and measured_totals["timeouts"] == 0
        and survivors == set(equivalences)
        and measured_totals["listed"] == len(seen)
        and raw["unexplained_survivors"] == 0
        and raw["controls_passed"] is True,
        "mutation outcomes or equivalence scope incomplete",
    )
    require(
        dict(measured_totals) == check["counts"], "reported mutation totals mismatch"
    )
    return measured_totals


def verification_argv(root, folder, candidate):
    return {
        "fmt": ["cargo", "fmt", "--check"],
        "clippy": [
            "cargo",
            "clippy",
            "--locked",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
        "deny": ["scripts/check.sh", "deps"],
        "oracle": ["scripts/check.sh", "test", "-E", f"test(={REGISTRY})"],
        **{
            f"git_{lane}": [
                "bash",
                str(root / folder / "run-lane.sh"),
                lane,
                str(root / folder),
            ]
            for lane in LANES
        },
        "mutants": [
            "python3",
            MUTATION_VERIFIER,
            "--candidate",
            candidate,
            "--directories",
            "mutation-05/final-shard-directories.json",
            "--equivalences",
            "mutation-05/equivalences.json",
        ],
    }


def report_block(candidate, counts, scenarios, mutants):
    rust = sum(side.endswith("::rust") for side in scenarios)
    oracle = len(scenarios) - rust
    return "\n".join(
        [
            "<!-- phase14-gates:start -->",
            f"Measured candidate `{candidate}`.",
            "",
            "| Check | Measured result |",
            "| --- | --- |",
            "| Formatting | Passed |",
            "| Clippy | Passed |",
            "| Dependency checks | Passed |",
            f"| Scenarios | {rust} Rust, {oracle} oracle, 0 disabled Rust sides |",
            *(
                f"| Git {LANES[name][0]} ({name}) | {counts[name]:,} tests passed |"
                for name in LANES
            ),
            (
                f"| Scoped mutation | {mutants['listed']} listed and executed, {mutants['caught']} caught, "
                f"{mutants['unviable']} compiler-unviable, {mutants['missed']} equivalent, 0 timeouts |"
            ),
            "<!-- phase14-gates:end -->",
        ]
    )


def verify(args, receipt_path):
    repo = args.repo.resolve()
    root = args.evidence_dir.resolve()
    candidate = full_commit(repo, args.candidate)
    receipt = json.loads(receipt_path.read_bytes())
    require(receipt.get("tested_revision") == candidate, "receipt candidate mismatch")
    descriptor = json.loads(contained(root, "final-candidate.json").read_bytes())
    require(
        descriptor["WSX_PHASE14_CANDIDATE"] == candidate
        and descriptor["authorized_phase_ref"] == PHASE_REF,
        "independent candidate descriptor mismatch",
    )
    require(receipt.get("ready") is True, "release is blocked")
    checks = receipt["checks"]
    require(
        isinstance(checks, list)
        and len(checks) == len(CHECKS)
        and all(isinstance(check, dict) for check in checks)
        and Counter(check.get("id") for check in checks) == Counter(CHECKS),
        "required check identities mismatch",
    )
    checks = {check["id"]: check for check in checks}
    folder = f"final-06-{candidate}"
    fingerprint = source_tree(repo, candidate)
    require(
        receipt["tested_inputs_sha256"] == digest(fingerprint)
        and attachment(root, receipt["tested_inputs"], f"{folder}/test-inputs.git-tree")
        == fingerprint
        and source_tree(
            repo, git(repo, "rev-parse", "--verify", PHASE_REF).decode().strip()
        )
        == fingerprint,
        "stale tested inputs",
    )
    expected_argv = verification_argv(root, folder, candidate)
    for name, check in checks.items():
        require(
            check.get("tested_revision") == candidate, f"{name}: stale measured commit"
        )
        require(
            check.get("status") == "pass"
            and type(check.get("exit")) is int
            and check["exit"] == 0,
            f"{name}: verification exit is not zero",
        )
        require(
            check.get("argv") == expected_argv[name],
            f"{name}: wrong verification invocation",
        )
        require(
            isinstance(check.get("evidence"), dict) and check["evidence"],
            f"{name}: missing evidence",
        )

    scenarios = source_scenarios(repo, candidate)
    counts = {}
    for name in LANES:
        check = checks[f"git_{name}"]
        counts[name] = verify_lane(
            root,
            folder,
            candidate,
            name,
            {**check["lane"], "evidence": check["evidence"]},
            scenarios,
        )
    platform = receipt["platform"]
    image = attachment(
        root, platform["image_parity"], f"{folder}/image-parity.log"
    ).decode()
    require(
        "image parity OK: mcr.microsoft.com/devcontainers/rust:2.1.7-1-trixie" in image,
        "tracked CI image parity missing",
    )
    require(
        "git version 2.55.0"
        in attachment(root, platform["devflow_test_git"], "devflow-ci-git-probe.log")
        .decode()
        .splitlines(),
        "DevFlow pinned CI Git observation missing",
    )
    wrong_floor = attachment(
        root, platform["floor_control"], f"{folder}/floor-version-control.log"
    ).decode()
    require(
        wrong_floor.splitlines()
        == ["observed Git 2.56.1", "required Git 2.55.0", "exact gate exit 1"],
        "exact minimum Git control missing",
    )
    for name in ("fmt", "clippy"):
        candidate_evidence = checks[name]["evidence"]
        require(
            attachment(
                root, candidate_evidence["exit"], f"{folder}/current-all.exit"
            ).strip()
            == b"0"
            and attachment(
                root,
                candidate_evidence["revision"],
                f"{folder}/current-tested-revision",
            )
            .decode()
            .strip()
            == candidate,
            f"{name}: candidate suite exit or revision mismatch",
        )
        raw = attachment(
            root, candidate_evidence["log"], f"{folder}/current-all.log"
        ).decode()
        require(
            f"==> {' '.join(expected_argv[name])}" in raw,
            f"{name}: candidate command not observed",
        )
    deps = checks["deny"]["evidence"]
    require(
        attachment(root, deps["revision"], f"{folder}/deny-tested-revision")
        .decode()
        .strip()
        == candidate,
        "deny: measured a different candidate",
    )
    require(
        attachment(root, deps["exit"], f"{folder}/deny.exit").strip() == b"0",
        "deny: actual exit is not zero",
    )
    deny = attachment(root, deps["log"], f"{folder}/deny.log").decode()
    require(
        "==> cargo deny --locked check" in deny
        and "advisories ok, bans ok, licenses ok, sources ok" in deny,
        "deny: no complete dependency verdict",
    )
    oracle = checks["oracle"]["evidence"]
    registry = attachment(
        root, oracle["registry"], f"{folder}/registry-selected.log"
    ).decode()
    require(
        attachment(root, oracle["exit"], f"{folder}/current-job.exit").strip() == b"0"
        and f"-E test(={REGISTRY})" in registry
        and "1 test run: 1 passed" in registry,
        "oracle: disabled-side selector invocation or exit missing",
    )
    zero_disabled(registry)
    require(
        checks["oracle"]["scenario_ids"] == sorted(scenarios),
        "recorded scenario identity mismatch",
    )
    mutants = verify_mutations(repo, root, candidate, checks["mutants"])
    report = args.report.read_text()
    require(
        report.count("<!-- phase14-gates:start -->") == 1
        and report.count("<!-- phase14-gates:end -->") == 1
        and report_block(candidate, counts, scenarios, mutants) in report
        and SCOPE in report,
        "release report does not match observed evidence and adoption scope",
    )
    return candidate, counts, scenarios, mutants


def lane_controls(args, check):
    root = args.evidence_dir.resolve()
    folder = f"final-06-{args.candidate}"
    scenarios = source_scenarios(args.repo, args.candidate)
    lane = {**check["lane"], "evidence": check["evidence"]}
    invocation = NEXTEST_RUN.encode()
    git_digest = LANES["pinned"][2].encode()

    def change_forwarded_argument(data):
        return re.sub(
            rb'(^([0-9]+)\s+execve\("[^"\n]+/wrapper-bin/git", \["git", "--version"\][^\n]+ = 0\n'
            rb'\2\s+execve\("/usr/local/bin/git", \["/usr/local/bin/git", )"--version"',
            rb'\g<1>"--exec-path"',
            data,
            count=1,
            flags=re.MULTILINE,
        )

    changes = (
        (
            "filtered full suite log",
            "suite_log",
            "unfiltered nextest invocation",
            lambda data: data.replace(
                invocation,
                invocation + b" -E test(=registry::rust_sides_not_enabled)",
                1,
            ),
        ),
        (
            "duplicate full suite invocation",
            "suite_log",
            "unfiltered nextest invocation",
            lambda data: data + b"\n" + invocation + b"\n",
        ),
        (
            "alternate Git in fixture trace",
            "rust_trace",
            "unexpected Git executable: /opt/alternate/bin/git",
            lambda data: (
                data
                + b'999999 execve("/opt/alternate/bin/git", ["git", "--version"], NULL) = 0\n'
            ),
        ),
        (
            "alternate executable with a Git role",
            "rust_trace",
            "unexpected Git executable: /opt/alternate/bin/tool",
            lambda data: (
                data
                + b'999999 execve("/opt/alternate/bin/tool", ["git-upload-pack"], NULL) = 0\n'
            ),
        ),
        (
            "unbound descriptor execution in fixture trace",
            "rust_trace",
            "unbound successful execution",
            lambda data: (
                data + b'999999 execveat(3, "", ["git"], NULL, AT_EMPTY_PATH) = 0\n'
            ),
        ),
        (
            "wrong Git helper digest",
            "git",
            "Git helper fingerprint mismatch: /usr/local/libexec/git-core/git-upload-pack",
            lambda data: data.replace(
                git_digest + b"  /usr/local/libexec/git-core/git-upload-pack",
                b"0" * 64 + b"  /usr/local/libexec/git-core/git-upload-pack",
                1,
            ),
        ),
        (
            "changed forwarding wrapper arguments",
            "forwarded_trace",
            "wrapper did not forward unchanged arguments",
            change_forwarded_argument,
        ),
    )
    with tempfile.TemporaryDirectory(prefix="wsx-release-lane-controls-") as scratch:
        copied = Path(scratch)
        for ref in lane["evidence"].values():
            data = attachment(root, ref, ref["path"])
            target = copied / ref["path"]
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data)
        verify_lane(copied, folder, args.candidate, "pinned", lane, scenarios)
        for label, field, reason, alter in changes:
            altered = copy.deepcopy(lane)
            ref = altered["evidence"][field]
            target = copied / ref["path"]
            original = target.read_bytes()
            data = alter(original)
            require(data != original, f"{label}: control did not alter the evidence")
            target.write_bytes(data)
            ref["sha256"] = digest(data)
            try:
                verify_lane(
                    copied, folder, args.candidate, "pinned", altered, scenarios
                )
            except ValueError as error:
                require(
                    reason in str(error),
                    f"{label}: rejected for a different reason: {error}",
                )
            else:
                raise ValueError(f"{label}: altered evidence passed")
            finally:
                target.write_bytes(original)
            print(f"{label}: rejected ({reason})")


def controls(args, receipt_path):
    verify(args, receipt_path)
    original = json.loads(receipt_path.read_bytes())
    wrong_commit = git(args.repo, "rev-parse", f"{args.candidate}^").decode().strip()

    def check(payload, name):
        return next(row for row in payload["checks"] if row["id"] == name)

    lane_controls(args, check(original, "git_pinned"))
    variants = {
        "valid wrong Git commit": (
            "receipt candidate mismatch",
            lambda p: p.update(tested_revision=wrong_commit),
        ),
        "blocked release": ("release is blocked", lambda p: p.update(ready=False)),
        "stale measured commit": (
            "stale measured commit",
            lambda p: check(p, "deny").update(tested_revision=wrong_commit),
        ),
        "wrong command": (
            "wrong verification invocation",
            lambda p: check(p, "clippy")["argv"].pop(),
        ),
        "nonzero exit": (
            "verification exit is not zero",
            lambda p: check(p, "deny").update(exit=100),
        ),
        "missing evidence": (
            "missing evidence",
            lambda p: check(p, "fmt").update(evidence={}),
        ),
        "bad digest": (
            "evidence digest mismatch",
            lambda p: check(p, "fmt")["evidence"]["log"].update(sha256="0" * 64),
        ),
        "artifact escape": (
            "artifact escapes evidence directory",
            lambda p: check(p, "fmt")["evidence"]["log"].update(path="../outside"),
        ),
        "wrong minimum Git": (
            "incorrect floor Git version",
            lambda p: check(p, "git_floor")["lane"].update(version="2.56.1"),
        ),
        "wrong Git binary digest": (
            "current Git executable identity mismatch",
            lambda p: check(p, "git_current")["lane"].update(git_sha256="0" * 64),
        ),
        "stale inputs": (
            "stale tested inputs",
            lambda p: p.update(tested_inputs_sha256="1" * 64),
        ),
        "dropped scenario": (
            "recorded scenario identity mismatch",
            lambda p: check(p, "oracle")["scenario_ids"].pop(),
        ),
        "wrong mutation scope": (
            "unexpected evidence attachment",
            lambda p: check(p, "mutants")["evidence"]["shards"].update(
                path="mutation-05/recorded-shard-directories.json"
            ),
        ),
    }
    for index, name in enumerate(CHECKS):
        variants[f"missing {name}"] = (
            "required check identities mismatch",
            lambda p, name=name: p["checks"].remove(check(p, name)),
        )
        variants[f"duplicate {name}"] = (
            "required check identities mismatch",
            lambda p, name=name, other=CHECKS[index - 1]: check(p, name).update(
                id=other
            ),
        )
    with tempfile.TemporaryDirectory(prefix="wsx-release-controls-") as directory:
        copy_path = Path(directory) / "final.json"
        report_path = Path(directory) / "14-RELEASE-GATES.md"

        def reject(name, message, changed_report):
            result = subprocess.run(
                [
                    sys.executable,
                    __file__,
                    "verify",
                    "--report",
                    str(changed_report),
                    "--evidence-dir",
                    str(args.evidence_dir),
                    "--repo",
                    str(args.repo),
                    "--candidate",
                    args.candidate,
                    "--receipt",
                    str(copy_path),
                ],
                capture_output=True,
                text=True,
                check=False,
            )
            require(
                result.returncode == 1 and message in result.stderr,
                f"{name}: control was accepted or rejected for a different reason: {result.stderr.strip()}",
            )
            print(f"{name}: rejected ({message})")

        for name, (message, alter) in list(variants.items()) + [
            ("fabricated green", ("receipt candidate mismatch", None))
        ]:
            payload = copy.deepcopy(original)
            if alter is None:
                payload = {
                    "tested_revision": "not-a-real-candidate-but-long-enough-to-look-valid",
                    "ready": True,
                    "checks": [{"id": id_, "status": True} for id_ in CHECKS],
                }
            else:
                alter(payload)
            copy_path.write_text(json.dumps(payload))
            reject(name, message, args.report)
        copy_path.write_text(json.dumps(original))
        report_path.write_text(
            args.report.read_text().replace(
                "| Formatting | Passed |", "| Formatting | Pending |", 1
            )
        )
        reject("altered report result", "release report does not match", report_path)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("verify", "verify-controls"))
    parser.add_argument("--report", type=Path, required=True)
    parser.add_argument("--evidence-dir", type=Path, required=True)
    parser.add_argument("--repo", type=Path, required=True)
    parser.add_argument("--candidate", required=True)
    parser.add_argument("--receipt", type=Path, help=argparse.SUPPRESS)
    args = parser.parse_args()
    receipt = args.receipt or args.evidence_dir / "final.json"
    try:
        if args.mode == "verify-controls":
            controls(args, receipt)
        else:
            candidate, counts, scenarios, mutants = verify(args, receipt)
            print(
                f"{candidate}: verified {sum(counts.values())} test runs, {len(scenarios)} scenario sides per lane "
                f"and {mutants['listed']} selected mutations"
            )
    except (
        OSError,
        ValueError,
        KeyError,
        TypeError,
        subprocess.CalledProcessError,
        ET.ParseError,
        SyntaxError,
    ) as error:
        print(f"release evidence rejected: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
