//! The forms doctor's findings take in output. The object of a conflicting
//! hook record is also the one `wsx install-hooks` refuses with.

use crate::git;
use crate::json::{self, Value};

/// One record that blocks the hook registration: its key, where git read it
/// and why it blocks. Its value is never shown; `HookRecord` does not hold it.
pub(crate) fn record_json(record: &git::HookRecord) -> Value {
    Value::Object(vec![
        ("key", json::bytes(&record.key)),
        ("scope", json::bytes(&record.scope)),
        ("origin", json::bytes(&record.origin)),
        ("conflict", Value::Str(record.conflict.name().to_owned())),
    ])
}
