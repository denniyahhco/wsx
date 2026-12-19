//! `wsx init --apply` (INIT-03): the preview recomputed from scratch, with
//! no state saved from an earlier run (D-12), then the refusals that keep
//! anything from being written: on a tip without a manifest, unclassified
//! paths and invalid declarations (D-11); on either tip, a key record that
//! blocks the write, or the config's lock while some key is to be written
//! (D-13).
//!
//! Every git child runs through src/git: this module builds no git argv.

use std::path::Path;

use super::{Classification, KeyState, Mode, Outcome, Refusal, Report, Request, UsageProblem};
use crate::git::{Git, KeyRecord, Repo};
use crate::model;

/// Runs `wsx init --apply` in `repo` from `cwd`.
pub(crate) fn apply(
    repo: &Repo,
    git: &Git,
    cwd: &Path,
    request: &Request,
) -> Result<Result<Report, UsageProblem>, model::Error> {
    let mut report = match super::preview(repo, git, request)? {
        Ok(report) => report,
        Err(problem) => return Ok(Err(problem)),
    };
    report.mode = Mode::Apply;
    report.next = None;
    if matches!(report.outcome, Outcome::Refused(_)) {
        return Ok(Ok(report));
    }
    if let Some(refusal) = refusal(git, cwd, &report)? {
        report.outcome = Outcome::Refused(refusal);
    }
    Ok(Ok(report))
}

/// The keys of `report` that resolve to a value, each with that value: the
/// keys the config is judged for.
fn resolved_keys(report: &Report) -> Vec<(&'static str, Vec<u8>)> {
    report
        .keys
        .iter()
        .filter_map(|key| key.value.clone().map(|value| (key.key, value)))
        .collect()
}

/// The refusal `report` earns before anything is written, in order: on a
/// tip without a manifest, unclassified paths, then invalid declarations
/// (on a tip with a valid manifest, the paths it leaves unclassified are
/// information); then a blocking record of a key init would write; then
/// the config's lock, only when some key is to be written.
fn refusal(git: &Git, cwd: &Path, report: &Report) -> Result<Option<Refusal>, model::Error> {
    if report.existing_manifest.is_none() {
        let paths: Vec<Vec<u8>> = report
            .differences
            .iter()
            .filter(|difference| difference.classification == Classification::Unclassified)
            .map(|difference| difference.path.clone())
            .collect();
        if !paths.is_empty() {
            return Ok(Some(Refusal::UnclassifiedPaths { paths }));
        }
        if !report.invalid.is_empty() {
            return Ok(Some(Refusal::InvalidDeclaration {
                invalid: report.invalid.clone(),
            }));
        }
    }
    let scan = git.classify_workspace_keys(cwd, &resolved_keys(report))?;
    // The preview's Conflict reads the same config; should the two reads
    // disagree, every record of a key the preview saw conflict still blocks.
    let conflicting: Vec<String> = report
        .keys
        .iter()
        .filter(|key| key.state == KeyState::Conflict)
        .map(|key| key.key.to_ascii_lowercase())
        .collect();
    let records: Vec<KeyRecord> = scan
        .records
        .iter()
        .filter(|record| {
            record.conflict.is_some()
                || conflicting
                    .iter()
                    .any(|key| key.as_bytes() == record.key.as_slice())
        })
        .cloned()
        .collect();
    if !records.is_empty() || !conflicting.is_empty() {
        return Ok(Some(Refusal::ConfigConflict { records }));
    }
    let writes = report.keys.iter().any(|key| key.state == KeyState::Write);
    if writes && let Some(lock) = scan.locked {
        return Ok(Some(Refusal::ConfigLocked { lock }));
    }
    Ok(None)
}
