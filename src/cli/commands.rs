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
    },
    CommandSpec {
        id: CommandId::PrePush,
        name: "pre-push",
        schema_version: 1,
        operands: &["remote", "url"],
        optional_operand: None,
        value_flags: &[],
        flags: &[],
    },
    CommandSpec {
        id: CommandId::Sync,
        name: "sync",
        schema_version: 1,
        operands: &[],
        optional_operand: None,
        value_flags: &[],
        flags: &[],
    },
    CommandSpec {
        id: CommandId::New,
        name: "new",
        schema_version: 1,
        operands: &["branch"],
        optional_operand: None,
        value_flags: &[],
        flags: &[NO_SYNC_FLAG],
    },
    CommandSpec {
        id: CommandId::Update,
        name: "update",
        schema_version: 1,
        operands: &["branch"],
        optional_operand: None,
        value_flags: &[],
        flags: &[],
    },
    CommandSpec {
        id: CommandId::Land,
        name: "land",
        schema_version: 1,
        operands: &["branch"],
        optional_operand: None,
        value_flags: &[],
        flags: &[],
    },
    CommandSpec {
        id: CommandId::Rm,
        name: "rm",
        schema_version: 2,
        operands: &["branch"],
        optional_operand: None,
        value_flags: &[],
        flags: &[FORCE_FLAG],
    },
    CommandSpec {
        id: CommandId::Cut,
        name: "cut",
        schema_version: 2,
        operands: &[],
        optional_operand: Some("pr-branch"),
        value_flags: &[(SCOPE_FLAG, "scope"), (ALLOW_INCOMPLETE_FLAG, "reason")],
        flags: &[ALLOW_DIRTY_FLAG, FORCE_FLAG],
    },
    CommandSpec {
        id: CommandId::PreCommit,
        name: "pre-commit",
        schema_version: 1,
        operands: &[],
        optional_operand: None,
        value_flags: &[],
        flags: &[],
    },
    CommandSpec {
        id: CommandId::InstallHooks,
        name: "install-hooks",
        schema_version: 1,
        operands: &[],
        optional_operand: None,
        value_flags: &[],
        flags: &[UNINSTALL_FLAG],
    },
];
