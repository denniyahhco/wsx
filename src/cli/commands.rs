//! The command table: every command `wsx` accepts, as data only.
//!
//! Nothing here names another module of the crate, so a test crate can
//! include this file with `#[path]` and read the same table the binary
//! parses argv against: the contract tests compare it with the documented
//! commands and their schemas.

/// Which command a `CommandSpec` names; the dispatcher matches on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandId {
    /// `wsx check`: the divergence check (DIV-01).
    Check,
    /// `wsx pre-push`: the pre-push guard git runs as a hook (GUARD-01).
    PrePush,
    /// `wsx sync`: merge the integration branch into the workspace branch (WSYNC-01).
    Sync,
    /// `wsx new`: create a branch and its worktree from the workspace tip (WTREE-01).
    New,
    /// `wsx update`: merge the workspace branch into a started branch (WTREE-03).
    Update,
    /// `wsx land`: merge a finished branch into the workspace branch (WTREE-06).
    Land,
    /// `wsx rm`: remove a landed branch with its worktree and record (WTREE-04).
    Rm,
    /// `wsx cut`: replay a source branch onto the integration branch.
    Cut,
    /// `wsx pre-commit`: the commit guard git runs as a hook (GUARD-05).
    PreCommit,
    /// `wsx install-hooks`: register wsx's hooks in the repository's config (HOOK-01).
    InstallHooks,
    /// `wsx init`: preview, and with --apply write, a new workspace's manifest and settings (INIT-01..03).
    Init,
    /// `wsx status`: the resolved branches, remotes, counts and divergence (STAT-01).
    Status,
    /// `wsx doctor`: what is wrong with the repository's setup, with its fix (STAT-02).
    Doctor,
}

/// The flag of `wsx new` that skips the sync it runs first.
pub const NO_SYNC_FLAG: &str = "--no-sync";

/// The flag of `wsx rm` that removes a branch whose work would be lost, and
/// of `wsx cut` that replaces an existing PR branch keeping a backup ref.
pub const FORCE_FLAG: &str = "--force";

/// The flag of `wsx cut` that replays only committed changes from a dirty source.
pub const ALLOW_DIRTY_FLAG: &str = "--allow-dirty";

/// The flag of `wsx cut` that selects commits by scope.
pub const SCOPE_FLAG: &str = "--scope";

/// The flag of `wsx install-hooks` that removes the registration instead.
pub const UNINSTALL_FLAG: &str = "--uninstall";

/// The flag of `wsx cut` that leaves out commits fidelity check 1 finds
/// unlanded, recording its reason beside each (D-06).
pub const ALLOW_INCOMPLETE_FLAG: &str = "--allow-incomplete";

/// The flag of `wsx init` naming the workspace branch, in place of
/// `wsx.sourceBranch` or the one candidate branch.
pub const WORKSPACE_FLAG: &str = "--workspace";

/// The flag of `wsx init` naming the integration branch, in place of
/// `wsx.baseRef` or the integration chain.
pub const BASE_REF_FLAG: &str = "--base-ref";

/// The flag of `wsx init` naming the base remote, in place of
/// `wsx.baseRemote` or `origin`.
pub const BASE_REMOTE_FLAG: &str = "--base-remote";

/// The flag of `wsx init` naming the push remote, in place of
/// `wsx.pushRemote` or `origin`.
pub const PUSH_REMOTE_FLAG: &str = "--push-remote";

/// The repeatable flag of `wsx init` declaring a workspace-only path (an
/// `only` manifest line).
pub const ONLY_FLAG: &str = "--only";

/// The repeatable flag of `wsx init` declaring a shared path the workspace
/// changes or deletes (a `modified` manifest line).
pub const MODIFIED_FLAG: &str = "--modified";

/// The repeatable flag of `wsx init` naming a preset of well-known
/// personal names to propose as `only` entries (`agents`, `gsd`).
pub const PRESET_FLAG: &str = "--preset";

/// The flag of `wsx init` naming a file that holds a complete edited
/// proposal, given instead of `--only`, `--modified` and `--preset`.
pub const MANIFEST_FLAG: &str = "--manifest";

/// The flag of `wsx init` that previews and writes nothing, the default.
pub const DRY_RUN_FLAG: &str = "--dry-run";

/// The flag of `wsx init` that writes the manifest and the settings the
/// preview shows; it cannot be combined with `--dry-run` (D-01).
pub const APPLY_FLAG: &str = "--apply";

/// The flag of `wsx init` that accepts the manifest already on the
/// workspace tip, which this run did not write, so a run with no
/// declaration flag may write the missing keys (D-31). A plain boolean:
/// the tool never prompts, and the flag is the acceptance.
pub const ACCEPT_EXISTING_MANIFEST_FLAG: &str = "--accept-existing-manifest";

/// One command: its id, the word that runs it, its JSON schema version, the
/// operands it takes and its flags.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommandSpec {
    /// What the dispatcher runs.
    pub id: CommandId,
    /// The argv word that selects the command.
    pub name: &'static str,
    /// The version of the command's JSON output schema.
    pub schema_version: u32,
    /// The names of the operands the command takes, in order, as usage
    /// shows them; every one is required.
    pub operands: &'static [&'static str],
    /// The optional trailing operand's name, as usage shows it.
    pub optional_operand: Option<&'static str>,
    /// Flags that consume the next argument, with their usage value names.
    pub value_flags: &'static [(&'static str, &'static str)],
    /// The flags the command takes besides `--json`; each at most once.
    pub flags: &'static [&'static str],
    /// The value flags that may be given more than once, each value kept in
    /// argv order; every other flag at most once.
    pub repeatable: &'static [&'static str],
}

/// Every command, in the order usage lists them.
pub const COMMANDS: &[CommandSpec] = &[
    CommandSpec {
        id: CommandId::Check,
        name: "check",
        schema_version: 1,
        operands: &[],
        optional_operand: None,
        value_flags: &[],
        flags: &[],
        repeatable: &[],
    },
    CommandSpec {
        id: CommandId::PrePush,
        name: "pre-push",
        schema_version: 1,
        operands: &["remote", "url"],
        optional_operand: None,
        value_flags: &[],
        flags: &[],
        repeatable: &[],
    },
    CommandSpec {
        id: CommandId::Sync,
        name: "sync",
        schema_version: 1,
        operands: &[],
        optional_operand: None,
        value_flags: &[],
        flags: &[],
        repeatable: &[],
    },
    CommandSpec {
        id: CommandId::New,
        name: "new",
        schema_version: 1,
        operands: &["branch"],
        optional_operand: None,
        value_flags: &[],
        flags: &[NO_SYNC_FLAG],
        repeatable: &[],
    },
    CommandSpec {
        id: CommandId::Update,
        name: "update",
        schema_version: 1,
        operands: &["branch"],
        optional_operand: None,
        value_flags: &[],
        flags: &[],
        repeatable: &[],
    },
    CommandSpec {
        id: CommandId::Land,
        name: "land",
        schema_version: 1,
        operands: &["branch"],
        optional_operand: None,
        value_flags: &[],
        flags: &[],
        repeatable: &[],
    },
    CommandSpec {
        id: CommandId::Rm,
        name: "rm",
        schema_version: 2,
        operands: &["branch"],
        optional_operand: None,
        value_flags: &[],
        flags: &[FORCE_FLAG],
        repeatable: &[],
    },
    CommandSpec {
        id: CommandId::Cut,
        name: "cut",
        schema_version: 2,
        operands: &[],
        optional_operand: Some("pr-branch"),
        value_flags: &[(SCOPE_FLAG, "scope"), (ALLOW_INCOMPLETE_FLAG, "reason")],
        flags: &[ALLOW_DIRTY_FLAG, FORCE_FLAG],
        repeatable: &[],
    },
    CommandSpec {
        id: CommandId::PreCommit,
        name: "pre-commit",
        schema_version: 1,
        operands: &[],
        optional_operand: None,
        value_flags: &[],
        flags: &[],
        repeatable: &[],
    },
    CommandSpec {
        id: CommandId::InstallHooks,
        name: "install-hooks",
        schema_version: 1,
        operands: &[],
        optional_operand: None,
        value_flags: &[],
        flags: &[UNINSTALL_FLAG],
        repeatable: &[],
    },
    CommandSpec {
        id: CommandId::Init,
        name: "init",
        schema_version: 1,
        operands: &[],
        optional_operand: None,
        value_flags: &[
            (WORKSPACE_FLAG, "branch"),
            (BASE_REF_FLAG, "branch"),
            (BASE_REMOTE_FLAG, "remote"),
            (PUSH_REMOTE_FLAG, "remote"),
            (ONLY_FLAG, "path"),
            (MODIFIED_FLAG, "path"),
            (PRESET_FLAG, "name"),
            (MANIFEST_FLAG, "file"),
        ],
        flags: &[DRY_RUN_FLAG, APPLY_FLAG, ACCEPT_EXISTING_MANIFEST_FLAG],
        repeatable: &[ONLY_FLAG, MODIFIED_FLAG, PRESET_FLAG],
    },
    CommandSpec {
        id: CommandId::Status,
        name: "status",
        schema_version: 1,
        operands: &[],
        optional_operand: None,
        value_flags: &[],
        flags: &[],
        repeatable: &[],
    },
    CommandSpec {
        id: CommandId::Doctor,
        name: "doctor",
        schema_version: 1,
        operands: &[],
        optional_operand: None,
        value_flags: &[],
        flags: &[],
        repeatable: &[],
    },
];
