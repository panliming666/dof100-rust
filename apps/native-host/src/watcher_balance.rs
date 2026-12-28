//! Read-only existing per-character balance (N2086). No award, box use,
//! special entry, activity, or mutation is provided here.
use serde_json::Value;

/// Original CharStore.Guidance.ReadWatcherGauge and normal C4/C42 publication:
/// absent/null is zero; malformed or out-of-range has no notification.
/// Entry admission additionally keeps malformed reserved data fail closed.
pub(crate) fn read(state: &Value) -> Option<i32> {
    state
        .get("watcher_gauge")
        .filter(|value| !value.is_null())
        .map_or(Some(0), Value::as_i64)
        .and_then(|value| i32::try_from(value).ok())
        .filter(|value| (0..=300_000).contains(value))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn original_bounded_own_balance_is_read_only() {
        for (state, expected) in [
            (json!({}), Some(0)),
            (json!({"watcher_gauge": null}), Some(0)),
            (json!({"watcher_gauge": 0}), Some(0)),
            (json!({"watcher_gauge": 1}), Some(1)),
            (json!({"watcher_gauge": 120_000}), Some(120_000)),
            (json!({"watcher_gauge": 300_000}), Some(300_000)),
        ] {
            let before = state.clone();
            assert_eq!(read(&state), expected);
            assert_eq!(state, before);
        }
        assert_eq!(
            read(&json!({"watcher_gauge": 17, "unrelated": 99})),
            Some(17)
        );
        assert_eq!(read(&json!({"watcher_gauge": 21})), Some(21));
    }

    #[test]
    fn malformed_balance_never_becomes_zero_credit() {
        for value in [
            json!(-1),
            json!(300_001),
            json!(2_147_483_648i64),
            json!(u64::MAX),
            json!(1.5),
            json!("1"),
            json!(true),
            json!([]),
            json!({}),
        ] {
            assert_eq!(read(&json!({"watcher_gauge": value})), None);
        }
    }
}
