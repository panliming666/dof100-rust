//! Narrow, detached current-owner default Jar03 progress projection.
//! Source fd72 Activities03/GameServer.BrokenJar.cs, MayProgress.cs and
//! ActivityControl.cs. This is not a live event/claim/drop/receipt API.
//! In particular an active selection (entering=true) can write in C#; this
//! helper is only for the proven already-ready owner pulse (used=0, no clear).

#[cfg(test)]
use crate::activity_control::ActivitySnapshot;
use crate::festival::NativeFestivalCatalog;
use serde_json::Value;

#[cfg(test)]
const JAR_EVENT: u16 = 143;
#[cfg(test)]
const PIN: &str = "fd72e69992bcdf9cf46257469944832420df8a28";

/// Source MayPeriod is a historical-anchor rotation, not a start/end gate.
/// The operator snapshot here must be parsed/validated through the existing
/// configuration validator; only the explicitly isolated event is considered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DefaultJarPeriod {
    service_day: i32,
    relative_day: i32,
}

impl DefaultJarPeriod {
    pub(crate) fn service_day(self) -> i32 {
        self.service_day
    }

    /// Compare historical configured anchor from the same trusted validated
    /// activity snapshot. Missing/future start falls back to Unix epoch in
    /// original MayPeriod; the source does not use EndUtc as a switch.
    pub(crate) fn from_validated_anchor(start: Option<(i64, u32)>, now_ms: u64) -> Option<Self> {
        let seconds = i64::try_from(now_ms / 1000).ok()?;
        let ticks = ((now_ms % 1000) * 10_000) as u32;
        let (anchor, anchor_ticks) = start
            .filter(|from| *from <= (seconds, ticks))
            .unwrap_or((0, 0));
        let elapsed_ticks = i128::from(seconds) * 10_000_000 + i128::from(ticks)
            - (i128::from(anchor) * 10_000_000 + i128::from(anchor_ticks));
        if elapsed_ticks < 0 {
            return None;
        }
        let relative_day = i32::try_from(elapsed_ticks / 864_000_000_000_i128).ok()?;
        let service_day = crate::journey::service_day(seconds).ok()?;
        (service_day > 0).then_some(Self {
            service_day,
            relative_day,
        })
    }
    /// Test-only observation of the exact original private receipt profile
    /// using the same existing parser/validated historical start as host.
    #[cfg(test)]
    fn observe(raw_profile: &str, now_ms: u64) -> Option<Self> {
        let snapshot = ActivitySnapshot::parse(raw_profile).ok()?;
        if !snapshot.enabled(JAR_EVENT)
            || !snapshot.events.iter().any(|e| e.id == 2403 && !e.enabled)
            || snapshot
                .events
                .iter()
                .any(|e| e.enabled && e.id != JAR_EVENT)
        {
            return None;
        }
        let start = snapshot
            .events
            .iter()
            .find(|e| e.id == JAR_EVENT)?
            .start_utc
            .as_deref()
            .and_then(crate::journey_schedule::parse_offset);
        Self::from_validated_anchor(start, now_ms)
    }
}

/// Call only for the actual authenticated selected owner, current ready
/// ordinary role and proven isolated period. The host must verify ownership,
/// current activity generation and role readiness before/after reading.
/// No fallback is valid if the physical document is unavailable.
/// The default Lv1 proof has no N488 hint; higher-level hint behavior is
/// deliberately not claimed by this body-only narrow helper.
pub(crate) fn default_owner_body(
    document: Option<&Value>,
    owner: &str,
    level: i32,
    period: DefaultJarPeriod,
) -> Option<[u8; 41]> {
    if owner.is_empty()
        || !(1..17).contains(&level)
        || period.service_day <= 0
        || period.relative_day < 0
    {
        return None;
    }
    let saved = match document {
        Some(document) => match document.as_object()?.get("Festivals") {
            Some(festivals) => festivals.as_object()?.get(owner),
            None => None,
        },
        None => None,
    };
    let catalog = NativeFestivalCatalog::pinned().ok()?;
    let account = catalog.normalize_account(saved).ok()?;
    catalog.require_supported(&account).ok()?;
    let default = catalog.normalize_account(None).ok()?;
    let jar = account.get("Jar03")?;
    if default.get("Jar03") != Some(jar)
        || jar.get("Day")?.as_i64()? > i64::from(period.service_day)
    {
        return None;
    }
    // At(service_day) is transient for the proven pulse and leaves every
    // progress/cap/claim field at source default zero. Never persist it.
    use dof100_domain::native_jar_numeric_display::{
        ObservedJarDisplayCounts, observed_jar_numeric_rows,
    };
    let observed = |key| {
        jar.get(key)?
            .as_i64()
            .and_then(|value| i32::try_from(value).ok())
    };
    let rows = observed_jar_numeric_rows(ObservedJarDisplayCounts {
        today: observed("Today"),
        this_week: observed("ThisWeek"),
        fatigue: observed("Fatigue"),
        total: observed("Total"),
        fatigue_week: observed("FatigueWeek"),
    })?;
    let mut data = [0; 41];
    data[0] = 4;
    for (index, row) in rows.into_iter().enumerate() {
        let offset = 1 + index * 10;
        data[offset] = row.id;
        data[offset + 1..offset + 5].copy_from_slice(&row.progress.to_le_bytes());
        // The existing exact default guard still fixes the original
        // marker to zero: do not interpret domain counts as a claim fact.
        data[offset + 6..offset + 10].copy_from_slice(&row.weekly_count.to_le_bytes());
    }
    Some(data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;
    use serde_json::json;
    use sha2::{Digest, Sha256};

    const NOW_MS: u64 = 1_798_598_400_123; // fixed unit vector only, never host time

    fn profile(master: bool, enabled: bool, other: bool) -> Value {
        json!({"Revision":1,"MasterEnabled":master,"Events":[
            {"Id":143,"Name":"Jar","Enabled":enabled},
            {"Id":2637,"Name":"Panda","Enabled":other},
            {"Id":2403,"Name":"Dust","Enabled":false}
        ]})
    }

    fn expected() -> [u8; 41] {
        let mut body = [0; 41];
        body[0] = 4;
        for id in 1..=4 {
            body[1 + (id - 1) * 10] = id as u8;
        }
        body
    }

    #[test]
    fn period_isolated_source_master_and_historical_anchor_only() {
        let raw = profile(true, true, false);
        let period = DefaultJarPeriod::observe(&raw.to_string(), NOW_MS).unwrap();
        assert_eq!(period.relative_day, (NOW_MS / 86_400_000) as i32);
        assert_eq!(
            period.service_day,
            crate::journey::service_day((NOW_MS / 1000) as i64).unwrap()
        );
        let mut historical = raw.clone();
        historical["Events"][0]["StartUtc"] = json!("1970-01-01T00:00:00.1230000+00:00");
        historical["Events"][0]["EndUtc"] = json!("1970-01-02T00:00:00+00:00");
        assert_eq!(
            DefaultJarPeriod::observe(&historical.to_string(), NOW_MS)
                .unwrap()
                .relative_day,
            ((NOW_MS - 123) / 86_400_000) as i32
        );
        let mut future = raw.clone();
        future["Events"][0]["StartUtc"] = json!("2100-01-01T00:00:00+00:00");
        assert_eq!(
            DefaultJarPeriod::observe(&future.to_string(), NOW_MS),
            Some(period)
        );
        for bad in [
            profile(false, true, false),
            profile(true, false, false),
            profile(true, true, true),
            json!({"Revision":1,"MasterEnabled":true,"Events":[{"Id":143,"Name":"Jar","Enabled":true},{"Id":143,"Name":"dup","Enabled":false}]}),
            json!({"Revision":1,"MasterEnabled":true,"Events":[{"Id":143,"Name":"Jar","Enabled":true,"StartUtc":"invalid"}]}),
        ] {
            assert_eq!(DefaultJarPeriod::observe(&bad.to_string(), NOW_MS), None);
        }
    }

    #[test]
    fn default_owner_typed_book_and_no_other_owner_or_nondefault_admission() {
        let period =
            DefaultJarPeriod::observe(&profile(true, true, false).to_string(), NOW_MS).unwrap();
        assert_eq!(
            default_owner_body(None, "owner", 1, period),
            Some(expected())
        );
        for document in [
            json!({}),
            json!({"Festivals":{}}),
            json!({"Festivals":{"other":{"Jar03":{"Today":3}}}}),
            json!({"Festivals":{"owner":{"Jar03":{"Day":0,"Today":0,"ThisWeek":0,"FatigueWeek":0,"Fatigue":0,"Total":0,"Claimed":0,"Recipients":null,"Entry":0,"Character":0}}}}),
        ] {
            let old = document.clone();
            assert_eq!(
                default_owner_body(Some(&document), "owner", 1, period),
                Some(expected())
            );
            assert_eq!(old, document);
        }
        for document in [
            json!([]),
            json!({"Festivals":null}),
            json!({"Festivals":[]}),
            json!({"Festivals":{"owner":null}}),
            json!({"Festivals":{"owner":{"Jar03":null}}}),
            json!({"Festivals":{"owner":{"Jar03":{"Today":"0"}}}}),
            json!({"Festivals":{"owner":{"Jar03":{"Today":1}}}}),
            json!({"Festivals":{"owner":{"Jar03":{"Day":period.service_day+1}}}}),
            json!({"Festivals":{"owner":{"Jar03":{"FatigueWeek":1}}}}),
            json!({"Festivals":{"owner":{"Jar03":{"Entry":1}}}}),
            json!({"Festivals":{"owner":{"Jar03":{"Character":1}}}}),
            json!({"Festivals":{"owner":{"Jar03":{"Recipients":[]}}}}),
            json!({"Festivals":{"owner":{"JarPickups":{"Received":[1]}}}}),
            json!({"Festivals":{"owner":{"Flower03":{"Proper":1}}}}),
        ] {
            let old = document.clone();
            assert_eq!(
                default_owner_body(Some(&document), "owner", 1, period),
                None
            );
            assert_eq!(old, document);
        }
        assert_eq!(default_owner_body(None, "", 1, period), None);
        assert_eq!(default_owner_body(None, "owner", 0, period), None);
        assert_eq!(default_owner_body(None, "owner", 17, period), None);
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct SourcePulse {
        label: String,
        profile: Value,
        observed_ms: u64,
        service_day: i32,
        relative_day: i32,
        body: Option<Vec<u8>>,
        no_write: bool,
        no_fragment: bool,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct SourceReceipt {
        source_commit: String,
        rust_commit: String,
        scope: String,
        actual_source_tcp: bool,
        authentic_ready_owner: bool,
        role_level: i32,
        pulses: Vec<SourcePulse>,
    }

    /// Only the same run's actual original source evidence, never a
    /// synthetic prior receipt or imported owner book. This is detached
    /// projection parity, not native TCP or PRD closure.
    #[test]
    #[ignore]
    fn actual_original_default_ready_pulse_projection() {
        let path =
            std::env::var("CSHARP_JAR_PROGRESS_PULSE_JSON").expect("private actual source receipt");
        let bytes = std::fs::read(path).expect("private source receipt");
        assert!(bytes.len() <= 200_000);
        assert_eq!(
            format!("{:x}", Sha256::digest(&bytes)),
            std::env::var("CSHARP_JAR_PROGRESS_PULSE_SHA256").expect("actual receipt checksum")
        );
        let receipt: SourceReceipt =
            serde_json::from_slice(&bytes).expect("actual source receipt shape");
        assert_eq!(receipt.source_commit, PIN);
        assert_eq!(
            receipt.rust_commit,
            std::env::var("RUST_COMMIT").expect("same candidate")
        );
        assert_eq!(receipt.scope, "original-owned-jar-default-ready-read-only");
        assert!(receipt.actual_source_tcp && receipt.authentic_ready_owner);
        assert_eq!(receipt.role_level, 1);
        let labels = [
            ("closed-pulse", false, false),
            ("enabled-pulse", true, true),
            ("repeat-pulse", true, false),
            ("same-active-revision", true, false),
            ("closed-again-pulse", false, false),
            ("reopened-pulse", true, true),
            ("final-close-pulse", false, false),
        ];
        assert_eq!(receipt.pulses.len(), labels.len());
        let prior = &receipt.pulses[2].profile;
        let same_active = &receipt.pulses[3].profile;
        let mut expected_profile = prior.clone();
        expected_profile["Revision"] = serde_json::json!(prior["Revision"].as_i64().unwrap() + 1);
        assert_eq!(same_active, &expected_profile);
        assert_eq!(receipt.pulses[2].service_day, receipt.pulses[3].service_day);
        for (pulse, (label, enabled, emitted)) in receipt.pulses.iter().zip(labels) {
            assert_eq!(pulse.label, label);
            assert!(pulse.no_write && pulse.no_fragment);
            assert_eq!(
                pulse.service_day,
                crate::journey::service_day((pulse.observed_ms / 1000) as i64).unwrap()
            );
            let period = DefaultJarPeriod::observe(&pulse.profile.to_string(), pulse.observed_ms);
            assert_eq!(period.is_some(), enabled);
            if let Some(period) = period {
                assert_eq!(period.relative_day, pulse.relative_day);
                assert_eq!(period.service_day, pulse.service_day);
                let body = default_owner_body(
                    None,
                    "native-projection-test-owner",
                    receipt.role_level,
                    period,
                )
                .unwrap();
                if emitted {
                    assert_eq!(pulse.body.as_deref(), Some(body.as_slice()));
                    assert_eq!(body, expected());
                } else {
                    assert!(pulse.body.is_none());
                }
            } else {
                assert_eq!(pulse.relative_day, -1);
                assert!(pulse.body.is_none());
            }
        }
    }

    #[test]
    fn source_numeric_projection_keeps_default_reader_and_nondefault_refusal() {
        use dof100_domain::native_jar_numeric_display::{
            ObservedJarDisplayCounts, observed_jar_numeric_rows,
        };
        let period =
            DefaultJarPeriod::observe(&profile(true, true, false).to_string(), NOW_MS).unwrap();
        let actual = default_owner_body(None, "owner", 1, period).unwrap();
        assert_eq!(actual, expected());
        // A source numeric observation does not widen the actual reader.
        // Synthetic independent values only; no event or state update.
        let observed = observed_jar_numeric_rows(ObservedJarDisplayCounts {
            today: Some(2),
            this_week: Some(8),
            fatigue: Some(600),
            total: Some(21),
            fatigue_week: Some(500),
        })
        .unwrap();
        assert_eq!(observed.map(|row| row.progress), [2, 8, 600, 21]);
        assert_eq!(observed.map(|row| row.weekly_count), [0, 0, 500, 0]);
        let nondefault = json!({"Festivals":{"owner":{"Jar03":{
            "Today":2,"ThisWeek":8,"Fatigue":600,"Total":21,"FatigueWeek":500
        }}}});
        let before = nondefault.clone();
        assert!(default_owner_body(Some(&nondefault), "owner", 1, period).is_none());
        assert_eq!(nondefault, before);
    }
}
