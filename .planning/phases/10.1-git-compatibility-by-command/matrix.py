#!/usr/bin/env python3
"""Validate phase 10.1 observations and run exact project test selectors."""

import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess


TRACER = "check::no_gsd_repo::rust"
STOCK = {"debian": "2.47.", "ubuntu": "2.43."}
REPLAY = {
    "contract::a_plain_commit_runs_the_rewriting_hook",
    "contract::cut_keeps_the_message_under_a_rewriting_prepare_commit_msg_hook",
    "contract::cut_runs_no_replay_hooks_from_the_hooks_directory",
    "contract::cut_runs_no_replay_hooks_defined_in_configuration",
    "contract::cut_publish_still_runs_the_reference_transaction_hook",
}
STOCK_SCENARIOS = {
    TRACER,
    "check::self_test::rust",
    "contract::check_json_staleness_after_a_fetch",
    "guard::self_test::rust",
    "guard::no_gsd_repo::rust",
    "guard::unfetched_remote_object_refuses::rust",
    "sync::already_up_to_date::rust",
    "sync::sync_from_feature_worktree::rust",
    "sync::conflict_from_feature_worktree::rust",
    "sync::tests::sync_after_an_override_restores_the_carry_over",
    "contract::new_creates_the_branch_its_worktree_and_its_record",
    "contract::new_ignores_leftover_cut_worktrees",
    "contract::new_with_no_sync_fetches_and_merges_nothing",
    "worktree::update_no_gsd_repo::rust",
    "worktree::update_fast_forwards_in_a_no_gsd_repo::rust",
    "worktree::land_no_gsd_repo::rust",
    "contract::rm_removes_a_landed_branch_its_worktree_and_its_record",
    "contract::rm_refuses_a_dirty_worktree",
    "contract::rm_refuses_a_locked_worktree_even_with_force",
    "cut::no_gsd_repo::rust",
    "contract::cut_follows_an_upstream_rename_of_a_shared_file",
    "contract::cut_refuses_a_conflicting_commit_and_creates_nothing",
    "contract::cut_force_writes_the_backup_in_the_publish_transaction",
    "contract::cut_strips_personal_paths_from_a_mixed_commit",
    "contract::cut_drops_a_personal_only_commit",
    "contract::cut_refuses_a_rename_from_a_personal_path",
    "contract::cut_refuses_a_copy_of_an_unchanged_personal_file",
    "contract::cut_keeps_a_path_that_only_shares_a_prefix_with_a_personal_path",
    "contract::cut_repair_replays_a_file_change_with_an_empty_message",
    "contract::cut_with_scope_matches_raw_commit_bytes_despite_log_encoding",
    "contract::cut_succeeds_when_a_merge_driver_resolves_the_conflict",
    "contract::cut_whose_second_commit_fails_to_sign_exits_6_and_creates_nothing",
    "contract::cut_repair_recovers_a_missing_publication_acknowledgment",
    "contract::cut_repair_refuses_a_different_branch_tip_after_losing_the_acknowledgment",
    "git::merge::tests::merge_tree_returns_the_clean_merge_tree",
    "git::merge::tests::merge_tree_preserves_a_conflicted_path_with_a_newline",
    "git::merge::tests::fetch_moves_the_tracking_ref_after_a_force_push",
    "git::merge::tests::fetch_returns_the_tip_when_already_up_to_date",
    "git::trees::tests::lookup_paths_reads_a_path_holding_a_newline",
} | (REPLAY - {"contract::cut_runs_no_replay_hooks_defined_in_configuration"})
STOCK_PROBES = {
    "promisor_fence",
    "same_tip_reflog",
    "traditional_default_hook",
    "traditional_configured_path_hook",
    "configured_hook_control",
    "traditional_pre_push",
    "new_no_sync",
    "sync_record_recovery",
    "new_record_recovery",
}
STOCK_FIXTURES = {
    "contract::cut_preserves_author_and_creates_a_verifiable_ssh_signature",
    "cut::tests::a_cut_that_loses_the_publish_race_refuses_naming_the_branch",
    "git::objects::tests::empty_file_entry_is_an_empty_blob",
    "git::objects::tests::symlink_entry_is_not_a_blob",
    "git::objects::tests::directory_entry_is_not_a_blob",
    "git::objects::tests::gitlink_whose_commit_is_absent_is_not_a_blob",
}
EXPERIMENT_BUILDS = ("lowered", "fence", "objectmode", "lookup", "fixture", "git")
RUNTIME_COMMANDS = {
    "check",
    "pre-push",
    "sync",
    "new",
    "new --no-sync",
    "update",
    "land",
    "rm",
    "cut",
}
CUT_SHIPPING_TESTS = (
    {name for name in STOCK_SCENARIOS if name.startswith(("cut::", "contract::cut_"))}
    | REPLAY
    | {
        "cut::tests::a_cut_that_loses_the_publish_race_refuses_naming_the_branch",
        "signing::cut_replay_signed::rust",
        "contract::cut_lists_commits_in_replay_order",
    }
)
GENERAL_SHIPPING_TESTS = STOCK_SCENARIOS - CUT_SHIPPING_TESTS | {
    "sync::tests::printed_override_unblocks_a_rollback_to_the_recorded_tip",
}
DECISION_ROWS = {
    "read-adapter-scope",
    "check",
    "pre-push",
    "sync",
    "new",
    "new --no-sync",
    "update",
    "land",
    "rm",
    "cut",
    "install-hooks",
}


def nextest_argv(selector):
    return ["scripts/check.sh", "test", "-E", f"test(={selector})"]


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def valid_digest(value):
    return isinstance(value, str) and re.fullmatch(r"[0-9a-f]{64}", value)


def valid_lane(lane, prefix, provenance):
    return (
        lane.get("version", "").startswith(prefix)
        and lane["provenance"] == provenance
        and bool(lane["identity"])
        and lane["resolved_path"].startswith("/")
        and lane["exec_path"].startswith("/")
        and valid_digest(lane["binary_sha256"])
        and valid_digest(lane["helpers_sha256"])
    )


def validate_rows(data):
    rows = {}
    errors = []
    for row in data["observations"]:
        key = row["lane"], row["build"], row["scenario"]
        if key in rows:
            errors.append(f"duplicate observation: {key}")
        rows[key] = row
        if (
            row["lane"] not in data["lanes"]
            or row["id"] != "/".join(key)
            or not row["argv"]
            or not row["assertions"]
            or type(row["exit"]) is not int
            or not row["excerpt"]
            or sha256(row["excerpt"].encode()) != row["excerpt_sha256"]
        ):
            errors.append(f"incomplete observation: {key}")
        if row["outcome"] not in {"pass", "blocker", "observed", "verified-refusal"}:
            errors.append(f"invalid outcome: {key}")
        if row["kind"] == "selector":
            build = data["builds"][row["build"]]
            if (
                row["argv"] != nextest_argv(row["scenario"])
                or row["selected"] != 1
                or not re.fullmatch(r"[0-9a-f]{40}", build["source_head"])
                or not valid_digest(build["binary_sha256"])
                or "diff" not in build
                or row["outcome"] not in {"pass", "blocker", "verified-refusal"}
                or (row["exit"] == 0) != (row["outcome"] == "pass")
                or (row["outcome"] == "blocker" and not row.get("failure"))
            ):
                errors.append(f"invalid selector result: {key}")
    return rows, errors


def validate_baseline(data, stage):
    rows, errors = validate_rows(data)
    host = rows.get(("host", "baseline", TRACER), {})
    if not host or host["outcome"] != "pass":
        errors.append("missing passing host tracer")
    if not valid_lane(data["lanes"].get("host", {}), "2.56.", "host-package"):
        errors.append("missing real Git 2.56 host identity")
    for name, prefix in STOCK.items():
        lane = data["lanes"].get(name)
        if not lane or not valid_lane(lane, prefix, "authenticated-distro-package"):
            errors.append(f"missing real stock identity: {name}")
            continue
        if not lane.get("image_digest") or not lane.get("package_version"):
            errors.append(f"missing stock package provenance: {name}")
        baseline = rows.get((name, "baseline", TRACER))
        lowered = rows.get((name, "lowered", TRACER))
        if (
            not baseline
            or baseline["outcome"] != "blocker"
            or baseline.get("cli_exit") != 6
        ):
            errors.append(f"missing stock version-gate control: {name}")
        if not lowered:
            errors.append(
                f"missing stock tracer after lowering the version gate: {name}"
            )
        if baseline and lane["version"] not in baseline.get("failure", ""):
            errors.append(f"stock version-gate control used the wrong Git: {name}")
    if stage == "tracer":
        return errors

    for name in STOCK:
        for scenario in sorted(STOCK_SCENARIOS | STOCK_PROBES | STOCK_FIXTURES):
            if not any((name, build, scenario) in rows for build in EXPERIMENT_BUILDS):
                errors.append(f"missing stock baseline observation: {name} {scenario}")
        for scenario in ("traditional_pre_push", "new_no_sync"):
            observation = rows.get((name, "lookup", scenario), {})
            if observation.get("outcome") != "pass":
                errors.append(f"missing passing stock workflow: {name} {scenario}")
        for scenario in ("sync_record_recovery", "new_record_recovery"):
            observation = rows.get((name, "lookup", scenario), {})
            if observation.get("outcome") != "blocker":
                errors.append(f"missing stock recovery blocker: {name} {scenario}")
    for name, prefix, provenance in (
        ("git254", "2.54.", "signed-upstream-release"),
        ("git255", "2.55.", "signed-upstream-release"),
        ("host", "2.56.", "host-package"),
    ):
        lane = data["lanes"].get(name)
        if not lane or not valid_lane(lane, prefix, provenance):
            errors.append(f"missing real replay control: {name}")
        for scenario in sorted(REPLAY | {"configured_hook_control"}):
            if (name, "baseline", scenario) not in rows and (
                name,
                "git",
                scenario,
            ) not in rows:
                errors.append(f"missing replay control: {name} {scenario}")
    for scenario in sorted(STOCK_SCENARIOS | STOCK_FIXTURES | STOCK_PROBES):
        if not any(
            ("host", build, scenario) in rows
            for build in ("baseline", "fixture", "git")
        ):
            errors.append(f"missing matching host observation: {scenario}")
    for scenario in ("sync_record_recovery", "new_record_recovery", "same_tip_reflog"):
        if not any(("git252", build, scenario) in rows for build in ("lookup", "git")):
            errors.append(f"missing Git 2.52 control: {scenario}")
    return errors


def validate_decision(path, data, stage):
    baseline = json.loads(
        (path.parent / "10.1-BASELINE.json").read_text(encoding="utf-8")
    )
    errors = validate_baseline(baseline, "baseline")
    observation_ids = {row["id"] for row in baseline["observations"]}
    actual = set(data["rows"])
    errors.extend(
        f"{name}: missing decision row" for name in sorted(DECISION_ROWS - actual)
    )
    errors.extend(
        f"{name}: unknown decision row" for name in sorted(actual - DECISION_ROWS)
    )
    for name, row in data["rows"].items():
        sources = set(row["observations"])
        if not sources or not sources <= observation_ids:
            errors.append(f"{name}: missing or invalid baseline observations")
        if not row["reason"] or not row["recommendation"]:
            errors.append(f"{name}: missing conclusion or recommendation")
        if row["disposition"] == "decision-required":
            choice = row.get("choice") or {}
            if (
                choice.get("route") not in row["options"]
                or not choice.get("operator")
                or not choice.get("date")
                or choice.get("row_id") != name
            ):
                errors.append(f"{name}: an attributed decision is required")
        elif row["disposition"] not in {"bounded-continue", "measured-refuse"}:
            errors.append(f"{name}: invalid disposition")
    if stage == "decision" and data["route"] not in {"proceed", "approved-replan"}:
        errors.append("missing finalized route")
    if data["route"] == "approved-replan" and not data.get("replan_scope"):
        errors.append("approved replan is missing its scope")
    return errors


def validate_shipping(path, data):
    decision = json.loads(
        (path.parent / "10.1-DECISION.json").read_text(encoding="utf-8")
    )
    baseline = json.loads(
        (path.parent / "10.1-BASELINE.json").read_text(encoding="utf-8")
    )
    rows, errors = validate_rows(data)
    ci = data.get("checks", {}).get("10.1-committed-ci-all", {})
    if (
        type(ci.get("exit")) is not int
        or ci["exit"] != 0
        or ci.get("log") != "target/gsd/10.1-committed-ci-all.log"
        or not valid_digest(ci.get("sha256"))
    ):
        errors.append("missing successful pinned CI gate")
    if (
        decision.get("route") != "proceed"
        or decision.get("common_minimum") != "2.55"
        or decision.get("command_overrides")
        or decision.get("excluded_intervals")
    ):
        errors.append("shipping matrix must match the approved common Git 2.55 floor")
    build = data["builds"]["shipping"]
    if build["diff"] != "" or not re.fullmatch(r"[0-9a-f]{40}", build["source_head"]):
        errors.append(
            "shipping source must be a recorded revision with no diagnostic diff"
        )
    lanes = {
        "host": ("2.56.", "host-package"),
        "git254": ("2.54.", "signed-upstream-release"),
        "git255": ("2.55.", "signed-upstream-release"),
        **{
            lane: (prefix, "authenticated-distro-package")
            for lane, prefix in STOCK.items()
        },
    }
    for name, (prefix, provenance) in lanes.items():
        if not valid_lane(data["lanes"].get(name, {}), prefix, provenance):
            errors.append(f"missing or invalid shipping Git identity: {name}")
    for name in STOCK:
        lane = data["lanes"].get(name, {})
        recorded = baseline["lanes"][name]
        if any(
            not lane.get(field) or lane[field] != recorded[field]
            for field in ("package_version", "image_digest")
        ):
            errors.append(
                f"incorrect baseline package revision or image digest: {name}"
            )
    control_lane = "git255"
    if "git255-control" in data["lanes"]:
        control_lane = "git255-control"
        control = data["lanes"][control_lane]
        tested = data["lanes"]["git255"]
        if (
            not valid_lane(control, "2.55.", "signed-upstream-release")
            or control.get("version") != tested.get("version")
            or not valid_digest(control.get("source_sha256"))
            or control.get("source_sha256") != tested.get("source_sha256")
        ):
            errors.append("Git 2.55 hook control must use the same signed release")
    for row in rows.values():
        if row["git_sha256"] != data["lanes"][row["lane"]]["binary_sha256"]:
            errors.append(f"wrong Git fingerprint: {row['id']}")
        if row["build"] != "shipping":
            errors.append(f"diagnostic result in shipping evidence: {row['id']}")

    def require(lane, scenario, outcome):
        row = rows.get((lane, "shipping", scenario), {})
        if row.get("outcome") != outcome:
            errors.append(f"missing {outcome} shipping observation: {lane} {scenario}")
        return row

    for scenario in sorted(GENERAL_SHIPPING_TESTS):
        require("git255", scenario, "pass")
    for lane in ("git255", "host"):
        for scenario in sorted(CUT_SHIPPING_TESTS):
            require(lane, scenario, "pass")
    for lane in ("host", control_lane):
        row = require(lane, "configured_hook_control", "pass")
        if row and (
            row["kind"] != "probe"
            or row["exit"] != 0
            or row["argv"]
            != [
                "git",
                "-c",
                "core.hooksPath=/dev/null",
                "hook",
                "run",
                "prepare-commit-msg",
            ]
        ):
            errors.append(f"invalid configured-hook control: {lane}")
    for lane in ("git254", *STOCK):
        for command in sorted(RUNTIME_COMMANDS):
            row = require(lane, f"refuse {command}", "verified-refusal")
            if not row:
                continue
            argv = row["argv"]
            command_name = command.split()[0]
            if (
                row["kind"] != "workflow"
                or argv[:2] != ["wsx", command_name]
                or "--json" not in argv[2:]
                or ("--no-sync" in argv[2:]) != (command == "new --no-sync")
            ):
                errors.append(f"wrong refusal invocation: {row['id']}")
            before = row.get("snapshot_before")
            if (
                row["exit"] != 6
                or row.get("error_kind") != "git_too_old"
                or row.get("required") != "2.55"
                or row.get("found") != data["lanes"][lane]["version"]
                or row.get("git_argv") != [["--version"]]
                or not valid_digest(before)
                or row.get("snapshot_after") != before
            ):
                errors.append(f"invalid refusal snapshot or diagnostic: {row['id']}")
    return errors


def verify(path, stage):
    with path.open(encoding="utf-8") as stream:
        data = json.load(stream)
    if stage in {"decision-ready", "decision"}:
        errors = validate_decision(path, data, stage)
    elif stage == "shipping":
        errors = validate_shipping(path, data)
    else:
        errors = validate_baseline(data, stage)
    if errors:
        print("\n".join(errors))
        return 1
    count = len(data.get("observations", data.get("rows", {})))
    print(f"{stage} verified ({count} records)")
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    actions = parser.add_subparsers(dest="action", required=True)
    checker = actions.add_parser("verify")
    checker.add_argument("path", type=Path)
    checker.add_argument(
        "--stage",
        choices=("tracer", "baseline", "decision-ready", "decision", "shipping"),
        required=True,
    )
    runner = actions.add_parser("run")
    runner.add_argument("selector")
    args = parser.parse_args()
    if args.action == "run":
        return subprocess.run(nextest_argv(args.selector), check=False).returncode
    try:
        return verify(args.path, args.stage)
    except (OSError, ValueError, KeyError, TypeError, AttributeError) as error:
        parser.exit(1, f"invalid evidence: {error}\n")


if __name__ == "__main__":
    raise SystemExit(main())
