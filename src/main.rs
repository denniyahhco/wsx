//! wsx: keeps personal files off shared branches while moving work between a
//! workspace branch and its worktrees.
//!
//! The command-line surface grows with later phases' requirements; `cli`
//! parses it against one command table. Exit codes are a versioned contract:
//! docs/exit-codes.md.

use std::process::ExitCode;

mod check;
mod cli;
mod cut;
#[cfg_attr(not(test), expect(dead_code, reason = "first caller in 13-09"))]
mod doctor;
mod exit;
mod git;
mod guard;
mod init;
mod json;
mod model;
mod status;
mod sync;
mod worktree;

fn main() -> ExitCode {
    cli::run(std::env::args_os().skip(1).collect())
}
