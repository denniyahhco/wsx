//! The Rust adapter: runs the `wsx` binary cargo built for this test run.
//!
//! Every Rust side is disabled in phase 2, so these command lines are best
//! guesses. The phase that enables a Rust side (5-10) revises the line for its
//! action in the same commit. Phase 5 enabled check, whose line is final.
//! Sync's adapter runs `wsx sync` as phase 7 built it.
//!
//! Phase 6 drives pre-push through a real `git push --dry-run` with a
//! config-based pre-push hook (SC1): git hands the hook its two arguments and
//! the ref lines on stdin, as it will in a user's repository. The hook is a
//! wrapper that runs the built `wsx pre-push` and records wsx's exit code,
//! because git push exits 1 for any hook failure, so its own exit cannot
//! show which code wsx gave.

use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use crate::action::{Action, PushUpdate};
use crate::env::{Env, ScenarioDirs, command, hermetic_env, inherited_env};
use crate::fixture::{Fixture, RepoConfig, WORK};
use crate::oracle::{ActionRun, AdapterError, spawn_and_wait};

/// The `wsx` binary under test.
const WSX: &str = env!("CARGO_BIN_EXE_wsx");

/// The wsx command `action` runs: the first word of its command line, as the
/// command table names it.
pub fn command_word(action: &Action) -> &'static str {
    match action {
        Action::Sync { .. } => "sync",
        Action::NewWorktree { .. } => "new",
        Action::Cut { .. } => "cut",
        Action::Check { .. } => "check",
        Action::PrePush { .. } => "pre-push",
        Action::UpdateWorktree { .. } => "update",
        Action::LandWorktree { .. } => "land",
        Action::RemoveWorktree { .. } => "rm",
        Action::PreCommit { .. } => "pre-commit",
        Action::InstallHooks { .. } => "install-hooks",
        Action::Init { .. } => "init",
        Action::Status { .. } => "status",
        Action::Doctor { .. } => "doctor",
    }
}

/// The wsx arguments for `action`. A pre-push guard gets the remote's URL as
/// git gives it to a hook, so `fixture` is consulted for it.
pub fn wsx_argv(action: &Action, fixture: &Fixture) -> Result<Vec<OsString>, String> {
    let mut argv: Vec<OsString> = vec![command_word(action).into()];
    let mut push = |arg: &str| argv.push(arg.into());
    match action {
        Action::Sync { .. }
        | Action::Check { .. }
        | Action::PreCommit { .. }
        | Action::Status { .. }
        | Action::Doctor { .. } => {}
        Action::NewWorktree {
            branch, no_sync, ..
        } => {
            push(branch);
            if *no_sync {
                push("--no-sync");
            }
        }
        Action::Cut {
            scope,
            allow_dirty,
            force,
            allow_incomplete,
            pr_branch,
            ..
        } => {
            if let Some(scope) = scope {
                push("--scope");
                push(scope);
            }
            if *allow_dirty {
                push("--allow-dirty");
            }
            if *force {
                push("--force");
            }
            if let Some(reason) = allow_incomplete {
                push("--allow-incomplete");
                push(reason);
            }
            if let Some(pr_branch) = pr_branch {
                push(pr_branch);
            }
        }
        Action::PrePush { remote, .. } => {
            push(remote);
            let input = action
                .push_input(fixture)?
                .ok_or("a pre-push action has push input")?;
            argv.push(input.url);
        }
        Action::UpdateWorktree { branch, .. } | Action::LandWorktree { branch, .. } => push(branch),
        Action::RemoveWorktree { branch, force, .. } => {
            push(branch);
            if *force {
                push("--force");
            }
        }
        Action::InstallHooks { uninstall, .. } => {
            if *uninstall {
                push("--uninstall");
            }
        }
        Action::Init { args, .. } => {
            for arg in args {
                push(arg);
            }
        }
    }
    Ok(argv)
}

/// Runs `wsx` for `action` in its checkout; a pre-push guard runs as the
/// hook of a real `git push --dry-run` (`push_through_git`).
pub fn run(action: &Action, fixture: &Fixture, env: &Env) -> Result<ActionRun, AdapterError> {
    if let Action::PrePush {
        checkout,
        remote,
        updates,
    } = action
    {
        return push_through_git(checkout, remote, updates, fixture, env)
            .map_err(AdapterError::Spawn);
    }
    let argv = wsx_argv(action, fixture).map_err(AdapterError::Spawn)?;
    let input = action.push_input(fixture).map_err(AdapterError::Spawn)?;
    let mut child = command(WSX, &fixture.checkout(action.checkout()), env);
    child
        .args(&argv)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if input.is_some() {
        child.stdin(Stdio::piped());
    }
    spawn_and_wait(
        child,
        input.as_ref().map(|input| input.stdin.as_slice()),
        "wsx",
    )
}

/// The hook wrapper, beside the scenario's checkouts and outside every one of
/// them, so no checkout git lists holds it; the fixed name lets a fixture
/// step install the hook in local config itself.
const WRAPPER: &str = "hook/pre-push-wrapper";

/// The file the wrapper writes wsx's exit code to.
const RECORD: &str = "hook/pre-push-exit";

/// The config key naming the guard's hook command, and the one naming its
/// event, as Phase 11 will write them.
const HOOK_COMMAND_KEY: &str = "hook.wsxguard.command";
const HOOK_EVENT_KEY: &str = "hook.wsxguard.event";

/// The hook command for `fixture`: the wrapper's path, single-quoted for the
/// shell git runs a configured hook command through.
pub fn hook_command(fixture: &Fixture) -> Result<String, String> {
    quoted(&fixture.root.join(WRAPPER))
}

/// `path` single-quoted for sh, refusing a path that holds a single quote.
fn quoted(path: &Path) -> Result<String, String> {
    let text = path
        .to_str()
        .ok_or_else(|| format!("{} is not UTF-8", path.display()))?;
    if text.contains('\'') {
        return Err(format!("{text} holds a single quote"));
    }
    Ok(format!("'{text}'"))
}

/// Writes the executable wrapper that runs the built `wsx pre-push` with
/// git's arguments and stdin, records its exit code in `record` and exits
/// with it; returns the record's path, any stale record removed first.
fn write_wrapper(fixture: &Fixture) -> Result<PathBuf, String> {
    let wrapper = fixture.root.join(WRAPPER);
    let record = fixture.root.join(RECORD);
    let dir = wrapper.parent().ok_or("the wrapper has a directory")?;
    fs::create_dir_all(dir).map_err(|err| format!("create {}: {err}", dir.display()))?;
    if record.exists() {
        fs::remove_file(&record).map_err(|err| format!("remove {}: {err}", record.display()))?;
    }
    let script = format!(
        "#!/bin/sh\n{wsx} pre-push \"$@\"\ncode=$?\nprintf '%s\\n' \"$code\" > {record}\nexit \"$code\"\n",
        wsx = quoted(Path::new(WSX))?,
        record = quoted(&record)?,
    );
    fs::write(&wrapper, script).map_err(|err| format!("write {}: {err}", wrapper.display()))?;
    fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o755))
        .map_err(|err| format!("chmod {}: {err}", wrapper.display()))?;
    Ok(record)
}

/// Whether `git config --get hook.wsxguard.command` answers in `checkout`
/// under `env`: the hook is installed in config, as a fixture step can do.
fn hook_installed(checkout: &Path, env: &Env) -> Result<bool, String> {
    let output = command("git", checkout, env)
        .args(["config", "--get", HOOK_COMMAND_KEY])
        .output()
        .map_err(|err| format!("spawn git config --get {HOOK_COMMAND_KEY}: {err}"))?;
    Ok(output.status.success())
}

/// The action env for the push: unchanged when the hook is installed in
/// config, else `env` plus the GIT_CONFIG_COUNT pairs that install it for
/// this push only. An env that already holds GIT_CONFIG_COUNT is refused
/// then, since the adapter's pairs would replace it.
fn push_env(fixture: &Fixture, checkout: &Path, env: &Env) -> Result<Env, String> {
    if hook_installed(checkout, env)? {
        return Ok(env.clone());
    }
    if env.iter().any(|(key, _)| key == "GIT_CONFIG_COUNT") {
        return Err(
            "the action env holds GIT_CONFIG_COUNT, which the hook pairs would replace; \
                    install the hook in local config instead"
                .to_owned(),
        );
    }
    let mut env = env.clone();
    for (key, value) in [
        ("GIT_CONFIG_COUNT", "2".to_owned()),
        ("GIT_CONFIG_KEY_0", HOOK_COMMAND_KEY.to_owned()),
        ("GIT_CONFIG_VALUE_0", hook_command(fixture)?),
        ("GIT_CONFIG_KEY_1", HOOK_EVENT_KEY.to_owned()),
        ("GIT_CONFIG_VALUE_1", "pre-push".to_owned()),
    ] {
        env.push((key.into(), value.into()));
    }
    Ok(env)
}

/// Runs one `git push --dry-run <remote>` from `checkout` carrying a forced
/// refspec `+<local>:<remote>` for every update, or `:<remote>` for a delete
/// (an empty local ref), in order, so the hook reads
/// the whole list in one run and the one record holds that run's exit. The
/// run's exit is wsx's, from the record; its stdout and stderr are git push's,
/// which carry the hook's. A missing record, or a push exit that disagrees
/// with it in zero-ness, is an error naming both.
fn push_through_git(
    checkout: &str,
    remote: &str,
    updates: &[PushUpdate],
    fixture: &Fixture,
    env: &Env,
) -> Result<ActionRun, String> {
    let record = write_wrapper(fixture)?;
    let dir = fixture.checkout(checkout);
    let env = push_env(fixture, &dir, env)?;
    let mut child = command("git", &dir, &env);
    child.args(["push", "--dry-run", remote]);
    for PushUpdate {
        local_ref,
        remote_ref,
    } in updates
    {
        if local_ref.is_empty() {
            child.arg(format!(":{remote_ref}"));
        } else {
            child.arg(format!("+{local_ref}:{remote_ref}"));
        }
    }
    child.stdout(Stdio::piped()).stderr(Stdio::piped());
    let run = spawn_and_wait(child, None, "git push").map_err(|err| err.to_string())?;
    let recorded = match fs::read_to_string(&record) {
        Ok(text) => text
            .trim_end()
            .parse::<i32>()
            .map_err(|err| format!("the hook record {text:?} is not an exit code: {err}"))?,
        Err(err) => {
            return Err(format!(
                "git push exited {:?} but the hook wrote no record ({}: {err}); stderr: {}",
                run.exit,
                record.display(),
                String::from_utf8_lossy(&run.stderr).trim_end()
            ));
        }
    };
    if (run.exit == Some(0)) != (recorded == 0) {
        return Err(format!(
            "git push exited {:?} but wsx exited {recorded}; stderr: {}",
            run.exit,
            String::from_utf8_lossy(&run.stderr).trim_end()
        ));
    }
    Ok(ActionRun {
        exit: Some(recorded),
        ..run
    })
}

fn strings(argv: Vec<OsString>) -> Vec<String> {
    argv.into_iter()
        .map(|arg| arg.into_string().expect("argv is UTF-8"))
        .collect()
}

/// Documents the best-guess wsx command line for every action in one
/// place. The phase that enables an action's Rust side revises its line.
#[test]
fn every_action_maps_to_a_wsx_command() {
    let dirs = ScenarioDirs::new("rust", "every_action").expect("scenario dirs");
    let env = hermetic_env(&inherited_env(), &dirs);
    let fixture = Fixture::new(&dirs, env, RepoConfig::devflow()).expect("devflow fixture");
    let work = || WORK.to_owned();
    let remote_url = dirs.root.join("remotes/origin.git");
    let remote_url = remote_url.to_str().expect("UTF-8 scratch path");
    let cases: Vec<(Action, Vec<&str>)> = vec![
        (Action::Sync { checkout: work() }, vec!["sync"]),
        (
            Action::NewWorktree {
                checkout: work(),
                branch: "feature/x".to_owned(),
                no_sync: false,
            },
            vec!["new", "feature/x"],
        ),
        (
            Action::NewWorktree {
                checkout: work(),
                branch: "feature/x".to_owned(),
                no_sync: true,
            },
            vec!["new", "feature/x", "--no-sync"],
        ),
        (
            Action::Cut {
                checkout: work(),
                scope: None,
                allow_dirty: false,
                force: false,
                allow_incomplete: None,
                pr_branch: None,
            },
            vec!["cut"],
        ),
        (
            Action::Cut {
                checkout: work(),
                scope: Some("02-02".to_owned()),
                allow_dirty: false,
                force: false,
                allow_incomplete: None,
                pr_branch: Some("pr/x".to_owned()),
            },
            vec!["cut", "--scope", "02-02", "pr/x"],
        ),
        (
            Action::Cut {
                checkout: work(),
                scope: None,
                allow_dirty: true,
                force: false,
                allow_incomplete: None,
                pr_branch: None,
            },
            vec!["cut", "--allow-dirty"],
        ),
        (
            Action::Cut {
                checkout: work(),
                scope: Some("02-02".to_owned()),
                allow_dirty: true,
                force: false,
                allow_incomplete: None,
                pr_branch: Some("pr/x".to_owned()),
            },
            vec!["cut", "--scope", "02-02", "--allow-dirty", "pr/x"],
        ),
        (
            Action::Cut {
                checkout: work(),
                scope: None,
                allow_dirty: false,
                force: true,
                allow_incomplete: None,
                pr_branch: None,
            },
            vec!["cut", "--force"],
        ),
        (
            Action::Cut {
                checkout: work(),
                scope: None,
                allow_dirty: false,
                force: false,
                allow_incomplete: Some("docs later".to_owned()),
                pr_branch: None,
            },
            vec!["cut", "--allow-incomplete", "docs later"],
        ),
        (
            Action::Cut {
                checkout: work(),
                scope: Some("02-02".to_owned()),
                allow_dirty: true,
                force: true,
                allow_incomplete: Some("docs later".to_owned()),
                pr_branch: Some("pr/x".to_owned()),
            },
            vec![
                "cut",
                "--scope",
                "02-02",
                "--allow-dirty",
                "--force",
                "--allow-incomplete",
                "docs later",
                "pr/x",
            ],
        ),
        (Action::Check { checkout: work() }, vec!["check"]),
        (Action::PreCommit { checkout: work() }, vec!["pre-commit"]),
        (Action::Status { checkout: work() }, vec!["status"]),
        (Action::Doctor { checkout: work() }, vec!["doctor"]),
        (
            Action::InstallHooks {
                checkout: work(),
                uninstall: false,
            },
            vec!["install-hooks"],
        ),
        (
            Action::InstallHooks {
                checkout: work(),
                uninstall: true,
            },
            vec!["install-hooks", "--uninstall"],
        ),
        (
            Action::Init {
                checkout: work(),
                args: Vec::new(),
            },
            vec!["init"],
        ),
        (
            Action::Init {
                checkout: work(),
                args: vec!["--only".to_owned(), "notes".to_owned()],
            },
            vec!["init", "--only", "notes"],
        ),
        (
            Action::PrePush {
                checkout: work(),
                remote: "origin".to_owned(),
                updates: Vec::new(),
            },
            vec!["pre-push", "origin", remote_url],
        ),
        (
            Action::RemoveWorktree {
                checkout: work(),
                branch: "feature/x".to_owned(),
                force: false,
            },
            vec!["rm", "feature/x"],
        ),
        (
            Action::RemoveWorktree {
                checkout: work(),
                branch: "feature/x".to_owned(),
                force: true,
            },
            vec!["rm", "feature/x", "--force"],
        ),
        (
            Action::UpdateWorktree {
                checkout: work(),
                branch: "feature/x".to_owned(),
            },
            vec!["update", "feature/x"],
        ),
        (
            Action::LandWorktree {
                checkout: work(),
                branch: "feature/x".to_owned(),
            },
            vec!["land", "feature/x"],
        ),
    ];
    for (action, expected) in cases {
        let argv = wsx_argv(&action, &fixture).expect("argv");
        assert_eq!(strings(argv), expected, "wsx command line for {action}");
    }
}
