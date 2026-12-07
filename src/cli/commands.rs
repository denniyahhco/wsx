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
}

/// One command: its id, the word that runs it, its JSON schema version and
/// the operands it takes.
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
}

/// Every command, in the order usage lists them.
pub const COMMANDS: &[CommandSpec] = &[
    CommandSpec {
        id: CommandId::Check,
        name: "check",
        schema_version: 1,
        operands: &[],
    },
    CommandSpec {
        id: CommandId::PrePush,
        name: "pre-push",
        schema_version: 1,
        operands: &["remote", "url"],
    },
    CommandSpec {
        id: CommandId::Sync,
        name: "sync",
        schema_version: 1,
        operands: &[],
    },
];
