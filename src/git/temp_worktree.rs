//! Temporary detached worktrees below the common dir, for a command that
//! must commit on a branch no worktree has checked out (`wsx cut` replays
//! there; `wsx init` commits its manifest there, D-14).
//!
//! Each command owns one root directory under the common dir (`wsx/cut`,
//! `wsx/init`). A temporary worktree is `<root>/<pid>-<index>`, reserved by
//! an owner lock `<root>/<pid>-<index>.lock` that is created exclusively and
//! held (`flock`) for the worktree's life, then registered with
//! `git worktree add --detach`. It is removed with `git worktree remove
//! --force` when the command finishes or the value drops, a panic included.
//!
//! `sweep_leftovers` removes what a killed run left under one root: only
//! registered worktrees and directories immediately under that root, only
//! when their owner lock can be taken, and only through `git worktree
//! remove --force`. Nothing here runs `git worktree prune`: read-only
//! commands never prune. A sweep of one root never looks at another.
//!
//! This module prints nothing: a caller passes a `Warn` callback that
//! reports a failure the caller chooses to survive.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fmt::Display;
use std::fs;
use std::io::ErrorKind;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use super::quote::c_quote;
use super::repo::Repo;
use super::spawn::Git;
use super::{Error, ObjectId};

/// How a caller reports a failure it survives: the action that failed, the
/// path it failed on, and the error.
pub type Warn = fn(&str, &Path, &dyn Display);

/// Sweeps the leftovers under `root`: registered worktrees and directories
/// immediately under it (never `cwd`, never a `.lock` file), each removed
/// only when its owner lock can be taken, a registered one through `git
/// worktree remove --force` from `cwd`. Returns how many were removed; every
/// failure is reported through `warn` and skipped, never returned.
pub fn sweep_leftovers(repo: &Repo, git: &Git, cwd: &Path, root: &Path, warn: Warn) -> u32 {
    let listed = match repo.worktree_list(git) {
        Ok(listed) => listed,
        Err(error) => {
            warn("sweep", root, &error);
            return 0;
        }
    };
    let mut candidates: BTreeSet<_> = listed
        .into_iter()
        .filter(|tree| tree.path.parent() == Some(root) && tree.path != cwd)
        .map(|tree| tree.path)
        .collect();
    match fs::read_dir(root) {
        Ok(entries) => {
            for entry in entries {
                let path = match entry {
                    Ok(entry) => entry.path(),
                    Err(error) => {
                        warn("sweep", root, &error);
                        continue;
                    }
                };
                if path != cwd && path.extension() != Some(OsStr::new("lock")) {
                    match path.symlink_metadata() {
                        Ok(metadata) if metadata.is_dir() => {
                            candidates.insert(path);
                        }
                        Ok(_) => {}
                        Err(error) if error.kind() == ErrorKind::NotFound => {}
                        Err(error) => warn("sweep", &path, &error),
                    }
                }
            }
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => warn("sweep", root, &error),
    }
    if candidates.is_empty() {
        return 0;
    }
    if let Err(error) = fs::create_dir_all(root) {
        warn("sweep", root, &error);
        return 0;
    }
    let mut removed = 0;
    for path in candidates {
        match sweep_worktree(repo, git, cwd, &path) {
            Ok(swept) => removed += u32::from(swept),
            Err(error) => warn("sweep", &path, &error),
        }
    }
    removed
}

/// Removes the leftover `path` when its owner lock can be taken: `Ok(false)`
/// when another process holds it, or when nothing was there to remove.
fn sweep_worktree(repo: &Repo, git: &Git, cwd: &Path, path: &Path) -> Result<bool, Error> {
    let lock = lock_path(path);
    // Claim a legacy candidate without a lock file through the same pathname.
    let file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock)
        .map_err(|source| io_error("open owner lock", &lock, source))?;
    let Some(owner) = OwnerLock::acquire(lock, file)? else {
        return Ok(false);
    };
    // The directory scan may have raced with an owner or another sweeper.
    let registered = repo
        .worktree_list(git)?
        .iter()
        .any(|tree| tree.path == path);
    if registered {
        repo.worktree_remove(git, cwd, path, true)?;
    }
    let removed = remove_directory(path)? || registered;
    owner.remove()?;
    Ok(removed)
}

/// Removes the directory `path` and everything in it; `Ok(false)` when it
/// did not exist.
fn remove_directory(path: &Path) -> Result<bool, Error> {
    match fs::remove_dir_all(path) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(source) => Err(io_error("remove worktree directory", path, source)),
    }
}

/// `Error::Io` naming `operation` and `path`, C-quoted.
fn io_error(operation: &str, path: &Path, source: std::io::Error) -> Error {
    Error::Io {
        what: format!(
            "{operation} {}",
            String::from_utf8_lossy(&c_quote(path.as_os_str().as_bytes()))
        ),
        source,
    }
}

/// The owner lock of the worktree `worktree`: its path with `.lock`
/// appended.
fn lock_path(worktree: &Path) -> PathBuf {
    let mut lock = worktree.as_os_str().to_os_string();
    lock.push(".lock");
    PathBuf::from(lock)
}

/// A held owner lock: the open, `flock`ed file at `path`, whose inode is
/// still the one named there.
pub struct OwnerLock {
    path: PathBuf,
    _file: fs::File,
}

impl OwnerLock {
    /// Takes the lock on `file`, opened at `path`: `None` when another
    /// process holds it, or when `path` no longer names `file`.
    fn acquire(path: PathBuf, file: fs::File) -> Result<Option<Self>, Error> {
        match file.try_lock() {
            Ok(()) => {}
            Err(fs::TryLockError::WouldBlock) => return Ok(None),
            Err(fs::TryLockError::Error(source)) => {
                return Err(io_error("take owner lock", &path, source));
            }
        }

        // A previous holder can unlink the lock before it closes the handle.
        // The acquired inode must still be the one named next to the worktree.
        let opened = file
            .metadata()
            .map_err(|source| io_error("read owner lock", &path, source))?;
        let linked = match path.symlink_metadata() {
            Ok(linked) => linked,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(source) => return Err(io_error("inspect owner lock", &path, source)),
        };
        Ok(
            (opened.dev() == linked.dev() && opened.ino() == linked.ino())
                .then_some(Self { path, _file: file }),
        )
    }

    /// Unlinks the lock file, then releases the lock as the handle closes.
    fn remove(self) -> Result<(), Error> {
        fs::remove_file(&self.path)
            .map_err(|source| io_error("remove owner lock", &self.path, source))
    }
}

/// A detached worktree under a command's root, removed when finished or
/// dropped.
pub struct TempWorktree<'a> {
    repo: &'a Repo,
    git: &'a Git,
    cwd: &'a Path,
    path: PathBuf,
    owner: Option<OwnerLock>,
    warn: Warn,
}

impl<'a> TempWorktree<'a> {
    /// Reserves the first free `<root>/<pid>-<index>` with a held owner lock
    /// and adds a detached worktree there at `base`, from `cwd`. `warn`
    /// reports a removal that fails when the value drops unfinished.
    pub fn create(
        repo: &'a Repo,
        git: &'a Git,
        cwd: &'a Path,
        root: &Path,
        base: &ObjectId,
        warn: Warn,
    ) -> Result<Self, Error> {
        fs::create_dir_all(root)
            .map_err(|source| io_error("create worktree root", root, source))?;
        let pid = std::process::id();
        for index in 0_u64.. {
            let path = root.join(format!("{pid}-{index}"));
            match path.symlink_metadata() {
                Ok(_) => continue,
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                Err(source) => return Err(io_error("inspect worktree path", &path, source)),
            }
            let lock = lock_path(&path);
            let file = match fs::File::create_new(&lock) {
                Ok(file) => file,
                Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
                Err(source) => return Err(io_error("create owner lock", &lock, source)),
            };
            let Some(owner) = OwnerLock::acquire(lock, file)? else {
                continue;
            };
            let temp = Self {
                repo,
                git,
                cwd,
                path,
                owner: Some(owner),
                warn,
            };
            repo.worktree_add_detached(git, cwd, &temp.path, base)?;
            return Ok(temp);
        }
        unreachable!("a command cannot use every temporary worktree name")
    }

    /// The worktree's path.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Removes the worktree and releases its owner lock.
    pub fn finish(mut self) -> Result<(), Error> {
        self.remove()
    }

    fn remove(&mut self) -> Result<(), Error> {
        if let Err(error) = self
            .repo
            .worktree_remove_replay(self.git, self.cwd, &self.path)
        {
            // An unsuccessful add can leave the name unregistered.
            let Ok(listed) = self.repo.worktree_list(self.git) else {
                return Err(error);
            };
            if listed.iter().any(|tree| tree.path == self.path) {
                return Err(error);
            }
            remove_directory(&self.path)?;
        }
        self.owner
            .take()
            .expect("the worktree lock is held")
            .remove()
    }
}

impl Drop for TempWorktree<'_> {
    fn drop(&mut self) {
        if self.owner.is_some()
            && let Err(error) = self.remove()
        {
            (self.warn)("remove the temporary worktree", &self.path, &error);
        }
    }
}
