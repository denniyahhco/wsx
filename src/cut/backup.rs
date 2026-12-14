//! The backup ref a forced cut writes at the PR branch's old tip (D-03):
//! `refs/wsx/backup/<pr-branch>@<YYYYMMDDTHHMMSSZ>`, the stamp in UTC and
//! ISO 8601 basic format, with `-2`, `-3` and so on appended while the name
//! is taken or nests with a taken name. wsx never prunes or deletes one.

use std::time::SystemTime;

use crate::git::epoch_seconds;

use super::lies_inside;

/// The namespace of every backup ref a forced cut writes.
pub(crate) const BACKUP_PREFIX: &[u8] = b"refs/wsx/backup/";

const SECONDS_PER_DAY: i64 = 86_400;

/// `now` as UTC basic ISO 8601 to the whole second, `YYYYMMDDTHHMMSSZ`.
pub(super) fn stamp(now: SystemTime) -> String {
    let seconds = epoch_seconds(now);
    let (year, month, day) = civil_from_days(seconds.div_euclid(SECONDS_PER_DAY));
    let time = seconds.rem_euclid(SECONDS_PER_DAY);
    format!(
        "{year:04}{month:02}{day:02}T{:02}{:02}{:02}Z",
        time / 3600,
        time % 3600 / 60,
        time % 60
    )
}

/// The proleptic Gregorian date `days` after 1970-01-01: the inverse of
/// days-from-civil (Howard Hinnant's `civil_from_days`), on whole 400-year
/// eras of 146097 days.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let shifted = days.saturating_add(719_468);
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 {
        month_from_march + 3
    } else {
        month_from_march - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// The first free backup name for `pr_branch` at `stamp`: the plain name,
/// then `-2`, `-3` and so on, skipping a name that equals a `taken` ref or
/// has one inside it. A name that lies inside a taken ref stays inside it
/// whatever the suffix, which adds no `/`, so that name is returned as it
/// is and the transaction's `create` refuses it. That `create` also
/// enforces absence, so a race lost after this read fails the publish and
/// never overwrites a backup.
pub(super) fn backup_name(pr_branch: &[u8], stamp: &str, taken: &[Vec<u8>]) -> Vec<u8> {
    let plain = [BACKUP_PREFIX, pr_branch, b"@", stamp.as_bytes()].concat();
    if taken.iter().any(|reference| lies_inside(&plain, reference)) {
        return plain;
    }
    let free = |name: &[u8]| {
        !taken
            .iter()
            .any(|reference| reference == name || lies_inside(reference, name))
    };
    if free(&plain) {
        return plain;
    }
    for suffix in 2_u64.. {
        let name = [plain.as_slice(), format!("-{suffix}").as_bytes()].concat();
        if free(&name) {
            return name;
        }
    }
    unreachable!("a forced cut cannot find every backup name taken")
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use super::{backup_name, stamp};

    const STAMP: &str = "20261213T120000Z";

    fn at(seconds: u64) -> String {
        stamp(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds))
    }

    fn name(tail: &str) -> Vec<u8> {
        format!("refs/wsx/backup/feature/x@{tail}").into_bytes()
    }

    #[test]
    fn stamp_matches_utc_vectors() {
        assert_eq!(at(0), "19700101T000000Z");
        assert_eq!(at(951_782_400), "20000229T000000Z");
        assert_eq!(at(1_797_163_200), STAMP);
        assert_eq!(at(4_107_542_399), "21000228T235959Z");
    }

    #[test]
    fn a_free_name_is_the_plain_name() {
        let taken = [
            name("20261213T115959Z"),
            b"refs/wsx/backup/feature/y@S".to_vec(),
        ];
        assert_eq!(backup_name(b"feature/x", STAMP, &taken), name(STAMP));
    }

    #[test]
    fn a_taken_name_gets_the_next_suffix() {
        assert_eq!(
            backup_name(b"feature/x", STAMP, &[name(STAMP)]),
            name(&format!("{STAMP}-2"))
        );
        assert_eq!(
            backup_name(
                b"feature/x",
                STAMP,
                &[name(STAMP), name(&format!("{STAMP}-2"))]
            ),
            name(&format!("{STAMP}-3"))
        );
    }

    #[test]
    fn a_nested_name_is_skipped() {
        // A taken ref inside the name, as a PR branch `feature/x@S/old`
        // backed up earlier leaves.
        assert_eq!(
            backup_name(b"feature/x", STAMP, &[name(&format!("{STAMP}/old"))]),
            name(&format!("{STAMP}-2"))
        );
        assert_eq!(
            backup_name(
                b"feature/x",
                STAMP,
                &[
                    name(&format!("{STAMP}/old")),
                    name(&format!("{STAMP}-2/old"))
                ]
            ),
            name(&format!("{STAMP}-3"))
        );
    }

    #[test]
    fn a_name_inside_a_taken_ref_is_left_to_the_transaction() {
        // No suffix gets a name out of a taken ref it lies inside: the loop
        // ends at once with the plain name, which the create then refuses.
        let outer = name(STAMP);
        assert_eq!(
            backup_name(format!("feature/x@{STAMP}/y").as_bytes(), STAMP, &[outer]),
            name(&format!("{STAMP}/y@{STAMP}"))
        );
    }
}
