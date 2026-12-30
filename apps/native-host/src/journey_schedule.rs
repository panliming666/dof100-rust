//! Read-only Journey-only activity profile. Other active events require their
//! own source implementations and cannot be silently exposed by this profile.
use flate2::{Compression, write::ZlibEncoder};
use serde::Deserialize;
use std::{collections::BTreeSet, io::Write};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct JourneySchedule {
    pub revision: i64,
    pub enabled: bool,
    pub weekly_enabled: bool,
    pub weekly_start_day: Option<i32>,
    /// Classic C1956 is a distinct implemented entry, not a Journey unlock.
    pub classic_enabled: bool,
    /// Exact isolated operator profile for a read-only existing contract.
    pub privilege_read_only: bool,
    /// Existing isolated operator switch for N1340 only; never visible in N108.
    pub(crate) assault_gift_read_only: bool,
    /// Explicit isolated default GoldenDust N1565; no general visibility or gameplay.
    pub(crate) golden_dust_read_only: bool,
    /// Explicit isolated default Destiny N2055 after actual C4 only.
    pub(crate) destiny_default_read_only: bool,
    /// Exact isolated 615 status-only profile and explicit valid closed baseline.
    pub(crate) jar_shop_default_read_only: bool,
    pub(crate) jar_shop_default_closed: bool,
    pub(crate) panda_first_chance: bool,
    /// Exact isolated current-owner Jar03 read-only pulse; no general N108.
    pub(crate) jar_progress_default_read_only: bool,
    pub(crate) jar_progress_default_closed: bool,
    pub(crate) jar_progress_start: Option<(i64, u32)>,
    /// Isolated source2615 owner status and first same-day login only.
    pub(crate) weekly_mission_active: bool,
    pub(crate) weekly_mission_closed: bool,
    /// Isolated source2107 negative feedback only, never entry/visibility.
    pub(crate) growth_refusal_profile: crate::growth_gate_denial::RefusalProfile,
    /// Isolated original 4182 first same-day own fact/default panel only.
    pub(crate) world_tree_isolated_active: bool,
    pub(crate) world_tree_isolated_closed: bool,
    /// Explicit isolated original 601 current-owner default entry only.
    pub(crate) pixel_isolated_active: bool,
    pub(crate) pixel_isolated_closed: bool,
    /// Exact isolated source 2535 current-owner no-input refusal only, never generic visibility.
    pub(crate) miang_refusal_profile: crate::miang_no_input_refusal::MiangRefusalProfile,
    /// Fixed current-own Lv1 history denial only, never visibility or race eligibility.
    pub(crate) knight_history_profile: crate::knight_history_denial::KnightHistoryProfile,
    /// Isolated source 4180 default panel only, never generic visibility or entry.
    pub(crate) elf_song_default_profile: crate::elf_song_default_display::ElfSongDefaultProfile,
    /// Isolated source 2370 default panel only, never generic visibility or claim.
    pub(crate) flower_default_profile: crate::flower_default_display::FlowerDefaultProfile,
    /// Isolated source 313 first-tier owner clock; never generic N108.
    pub(crate) honey_first_profile: crate::honey_first_claim::HoneyProfileKind,
    /// Isolated original 4181 current default panel / ordinary wrong-town refusal only.
    /// Never participates in generic N108 or positive activity admission.
    pub(crate) jewel_refusal_profile: crate::jewel_wrong_town_refusal::JewelRefusalProfile,
    /// Explicit isolated original 10003 public portal row at actual ready only.
    /// Never used by generic visibility, admission, or any activity action.
    pub(crate) portal_isolated_active: bool,
    pub(crate) portal_isolated_closed: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Snapshot {
    revision: i64,
    master_enabled: bool,
    events: Vec<Event>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Event {
    id: u16,
    name: String,
    enabled: bool,
    #[serde(default)]
    start_utc: Option<String>,
    #[serde(default)]
    end_utc: Option<String>,
}
impl JourneySchedule {
    /// Existing shared activity file may be a skin-coupon-only profile. In
    /// that case Journey is off and the original coupon path is untouched.
    /// If Journey is requested, require its strictly supported profile.
    pub fn from_shared_json(json: &str) -> std::io::Result<Self> {
        let validated = crate::activity_control::ActivitySnapshot::parse(json)?;
        let snapshot: Snapshot = serde_json::from_str(json).map_err(|_| {
            std::io::Error::new(std::io::ErrorKind::InvalidData, "invalid activity file")
        })?;
        if snapshot.master_enabled
            && snapshot
                .events
                .iter()
                .any(|e| matches!(e.id, 389 | 2208) && e.enabled)
        {
            Self::from_json(json)
        } else {
            let jar_progress_default_read_only = snapshot.master_enabled
                && snapshot.events.iter().any(|e| e.id == 143 && e.enabled)
                && snapshot.events.iter().any(|e| e.id == 2403 && !e.enabled)
                && snapshot.events.iter().all(|e| !e.enabled || e.id == 143);
            let jar_progress_start = if jar_progress_default_read_only {
                snapshot
                    .events
                    .iter()
                    .find(|e| e.id == 143)
                    .and_then(|e| e.start_utc.as_deref())
                    .and_then(parse_offset)
            } else {
                None
            };
            Ok(Self {
                revision: snapshot.revision,
                enabled: false,
                weekly_enabled: false,
                weekly_start_day: None,
                classic_enabled: snapshot.master_enabled
                    && snapshot.events.iter().any(|e| e.id == 2636 && e.enabled),
                // An ordinary source master switch may have 2484 enabled by
                // default. Never activate the read-only projection unless
                // the operator explicitly isolates it and turns both the
                // purchase entry and implicit GoldenDust entry off.
                privilege_read_only: snapshot.master_enabled
                    && snapshot.events.iter().any(|e| e.id == 2484 && e.enabled)
                    && snapshot.events.iter().any(|e| e.id == 2483 && !e.enabled)
                    && snapshot.events.iter().any(|e| e.id == 2403 && !e.enabled)
                    && snapshot.events.iter().all(|e| !e.enabled || e.id == 2484),
                // Only an explicit isolated source profile is eligible for
                // the owner-only status packet. No claim or visibility gate.
                assault_gift_read_only: snapshot.master_enabled
                    && snapshot.events.iter().any(|e| e.id == 320 && e.enabled)
                    && snapshot.events.iter().any(|e| e.id == 2403 && !e.enabled)
                    && snapshot.events.iter().all(|e| !e.enabled || e.id == 320),
                // Default GoldenDust is enabled in the source catalogue, but
                // the native status-only path requires an explicit isolated
                // operator profile. Absent or mixed entries stay closed.
                golden_dust_read_only: snapshot.master_enabled
                    && snapshot.events.iter().any(|e| e.id == 2403 && e.enabled)
                    && snapshot.events.iter().all(|e| !e.enabled || e.id == 2403),
                // Source visibility for this dedicated current-owner
                // default read only. Never enter any general activity gate.
                destiny_default_read_only: snapshot.master_enabled
                    && snapshot.events.iter().any(|e| e.id == 4171 && e.enabled)
                    && snapshot.events.iter().any(|e| e.id == 2403 && !e.enabled)
                    && snapshot.events.iter().all(|e| !e.enabled || e.id == 4171),
                jar_shop_default_read_only: snapshot.master_enabled
                    && snapshot.events.iter().any(|e| e.id == 615 && e.enabled)
                    && snapshot.events.iter().any(|e| e.id == 2403 && !e.enabled)
                    && snapshot.events.iter().all(|e| !e.enabled || e.id == 615),
                panda_first_chance: snapshot.master_enabled
                    && snapshot.events.iter().any(|e| {
                        e.id == 2637 && e.enabled && e.start_utc.is_none() && e.end_utc.is_none()
                    })
                    && snapshot.events.iter().any(|e| e.id == 2403 && !e.enabled)
                    && snapshot.events.iter().all(|e| !e.enabled || e.id == 2637),
                jar_shop_default_closed: snapshot.events.iter().any(|e| e.id == 615 && !e.enabled)
                    && snapshot.events.iter().any(|e| e.id == 2403 && !e.enabled)
                    && snapshot.events.iter().all(|e| !e.enabled),
                jar_progress_default_read_only,
                jar_progress_default_closed: snapshot
                    .events
                    .iter()
                    .any(|e| e.id == 143 && !e.enabled)
                    && snapshot.events.iter().any(|e| e.id == 2403 && !e.enabled)
                    && snapshot.events.iter().all(|e| !e.enabled),
                jar_progress_start,
                weekly_mission_active: snapshot.master_enabled
                    && snapshot.events.iter().any(|e| e.id == 2615 && e.enabled)
                    && snapshot.events.iter().any(|e| e.id == 2403 && !e.enabled)
                    && snapshot.events.iter().all(|e| !e.enabled || e.id == 2615),
                weekly_mission_closed: snapshot.events.iter().any(|e| e.id == 2615 && !e.enabled)
                    && snapshot.events.iter().any(|e| e.id == 2403 && !e.enabled)
                    && snapshot.events.iter().all(|e| !e.enabled),
                growth_refusal_profile: crate::growth_gate_denial::RefusalProfile::from_snapshot(
                    &validated,
                ),
                miang_refusal_profile:
                    crate::miang_no_input_refusal::MiangRefusalProfile::from_snapshot(&validated),
                knight_history_profile:
                    crate::knight_history_denial::KnightHistoryProfile::from_snapshot(&validated),
                elf_song_default_profile:
                    crate::elf_song_default_display::ElfSongDefaultProfile::from_snapshot(
                        &validated,
                    ),
                flower_default_profile:
                    crate::flower_default_display::FlowerDefaultProfile::from_snapshot(&validated),
                honey_first_profile: crate::honey_first_claim::HoneyProfileKind::from_snapshot(
                    &validated,
                ),
                jewel_refusal_profile:
                    crate::jewel_wrong_town_refusal::JewelRefusalProfile::from_snapshot(&validated),
                world_tree_isolated_active: snapshot.master_enabled
                    && snapshot.events.iter().any(|e| {
                        e.id == 4182 && e.enabled && e.start_utc.is_none() && e.end_utc.is_none()
                    })
                    && snapshot.events.iter().any(|e| e.id == 2403 && !e.enabled)
                    && snapshot.events.iter().all(|e| !e.enabled || e.id == 4182),
                pixel_isolated_active: snapshot.master_enabled
                    && snapshot.events.iter().any(|e| {
                        e.id == 601 && e.enabled && e.start_utc.is_none() && e.end_utc.is_none()
                    })
                    && snapshot.events.iter().any(|e| e.id == 2403 && !e.enabled)
                    && snapshot.events.iter().all(|e| !e.enabled || e.id == 601),
                pixel_isolated_closed: !snapshot.master_enabled
                    && snapshot.events.iter().any(|e| {
                        e.id == 601 && !e.enabled && e.start_utc.is_none() && e.end_utc.is_none()
                    })
                    && snapshot.events.iter().any(|e| e.id == 2403 && !e.enabled)
                    && snapshot.events.iter().all(|e| !e.enabled),
                portal_isolated_active: snapshot.master_enabled
                    && snapshot.events.iter().any(|e| {
                        e.id == 10003 && e.enabled && e.start_utc.is_none() && e.end_utc.is_none()
                    })
                    && snapshot.events.iter().any(|e| e.id == 2403 && !e.enabled)
                    && snapshot.events.iter().all(|e| !e.enabled || e.id == 10003),
                // Source #586 closes the master while retaining Enabled on
                // portal 10003. Both exact closed raw flag shapes are valid;
                // only the factory-disabled one may establish the initial
                // dedicated closed C4 baseline in the private owner bridge.
                portal_isolated_closed: !snapshot.master_enabled
                    && snapshot
                        .events
                        .iter()
                        .any(|e| e.id == 10003 && e.start_utc.is_none() && e.end_utc.is_none())
                    && snapshot.events.iter().any(|e| e.id == 2403 && !e.enabled)
                    && snapshot.events.iter().all(|e| !e.enabled || e.id == 10003),
                world_tree_isolated_closed: !snapshot.master_enabled
                    && snapshot.events.iter().any(|e| {
                        e.id == 4182 && !e.enabled && e.start_utc.is_none() && e.end_utc.is_none()
                    })
                    && snapshot.events.iter().any(|e| e.id == 2403 && !e.enabled)
                    && snapshot.events.iter().all(|e| !e.enabled),
            })
        }
    }
    pub fn from_json(json: &str) -> std::io::Result<Self> {
        let invalid = || {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "invalid or unsupported Journey-only activity profile",
            )
        };
        let snapshot: Snapshot = serde_json::from_str(json).map_err(|_| invalid())?;
        let mut ids = BTreeSet::new();
        if snapshot.revision < 0
            || snapshot.events.len() > 256
            || snapshot.events.iter().any(|e| {
                e.id == 0
                    || e.name.trim().is_empty()
                    || e.name.encode_utf16().count() > 80
                    || !ids.insert(e.id)
            })
        {
            return Err(invalid());
        }
        // The source inserts GoldenDust=enabled when 2403 is absent. Never
        // advertise a narrower list than a real explicitly enabled profile.
        if snapshot.master_enabled
            && (!ids.contains(&2403)
                || snapshot
                    .events
                    .iter()
                    .any(|e| e.enabled && !matches!(e.id, 312 | 389 | 2208)))
        {
            return Err(invalid());
        }
        let weekly = snapshot.events.iter().find(|e| e.id == 2208);
        let weekly_enabled = snapshot.master_enabled && weekly.is_some_and(|e| e.enabled);
        if weekly_enabled && snapshot.events.iter().any(|e| e.id == 389 && e.enabled) {
            return Err(invalid());
        }
        let parse = |v: Option<&String>| v.map(|v| parse_offset(v).ok_or_else(invalid)).transpose();
        let start = parse(weekly.and_then(|e| e.start_utc.as_ref()))?;
        let end = parse(weekly.and_then(|e| e.end_utc.as_ref()))?;
        if matches!((start,end),(Some(a),Some(b)) if a>=b) {
            return Err(invalid());
        }
        let weekly_start_day = start
            .map(|(sec, _)| crate::journey::service_day(sec).map_err(|_| invalid()))
            .transpose()?;
        Ok(Self {
            revision: snapshot.revision,
            enabled: snapshot.master_enabled
                && snapshot.events.iter().any(|e| e.id == 389 && e.enabled),
            weekly_enabled,
            weekly_start_day,
            classic_enabled: false,
            privilege_read_only: false,
            assault_gift_read_only: false,
            golden_dust_read_only: false,
            destiny_default_read_only: false,
            jar_shop_default_read_only: false,
            jar_shop_default_closed: false,
            panda_first_chance: false,
            jar_progress_default_read_only: false,
            jar_progress_default_closed: false,
            jar_progress_start: None,
            weekly_mission_active: false,
            weekly_mission_closed: false,
            growth_refusal_profile: crate::growth_gate_denial::RefusalProfile::Unsupported,
            world_tree_isolated_active: false,
            world_tree_isolated_closed: false,
            pixel_isolated_active: false,
            pixel_isolated_closed: false,
            miang_refusal_profile: crate::miang_no_input_refusal::MiangRefusalProfile::Unsupported,
            knight_history_profile: crate::knight_history_denial::KnightHistoryProfile::Unsupported,
            elf_song_default_profile:
                crate::elf_song_default_display::ElfSongDefaultProfile::Unsupported,
            flower_default_profile:
                crate::flower_default_display::FlowerDefaultProfile::Unsupported,
            honey_first_profile: crate::honey_first_claim::HoneyProfileKind::Unsupported,
            jewel_refusal_profile:
                crate::jewel_wrong_town_refusal::JewelRefusalProfile::Unsupported,
            portal_isolated_active: false,
            portal_isolated_closed: false,
        })
    }
    pub(crate) fn weekly_mission_profile(
        &self,
    ) -> crate::weekly_mission_default_lifecycle::WeeklyDefaultProfile {
        use crate::weekly_mission_default_lifecycle::WeeklyDefaultProfile;
        if self.weekly_mission_active {
            WeeklyDefaultProfile::Active {
                revision: self.revision,
            }
        } else if self.weekly_mission_closed {
            WeeklyDefaultProfile::Closed
        } else {
            WeeklyDefaultProfile::Unsupported
        }
    }
    pub fn visibility(&self) -> std::io::Result<Vec<u8>> {
        self.visibility_for_roster(false)
    }
    /// A read-only account-specific roster view never enables the generic
    /// activity packet or an unimplemented selected-character action.
    pub(crate) fn visibility_for_roster(&self, owned: bool) -> std::io::Result<Vec<u8>> {
        self.visibility_with(owned, false, false)
    }
    pub(crate) fn panda_visibility(&self) -> std::io::Result<Vec<u8>> {
        self.visibility_with(false, self.panda_first_chance, false)
    }
    /// Only the dedicated actual current-owner Pixel selected/ready caller.
    pub(crate) fn pixel_visibility(&self) -> std::io::Result<Vec<u8>> {
        self.visibility_with(false, false, self.pixel_isolated_active)
    }
    fn visibility_with(&self, owned: bool, panda: bool, pixel: bool) -> std::io::Result<Vec<u8>> {
        let mut ids = vec![414u16, 462, 482, 2449];
        if self.enabled {
            ids.extend([312, 389]);
        }
        if self.weekly_enabled {
            ids.push(2208);
        }
        if self.classic_enabled {
            ids.push(2636);
        }
        if self.privilege_read_only && owned {
            ids.push(2484);
        }
        if panda {
            ids.push(2637);
        }
        if pixel {
            ids.push(601);
        }
        ids.sort_unstable();
        let mut raw = Vec::new();
        raw.extend((ids.len() as u16).to_le_bytes());
        for id in ids {
            raw.extend(id.to_le_bytes());
            raw.push(1);
            raw.extend([0; 12]);
        }
        raw.push(0);
        let mut compressor = ZlibEncoder::new(Vec::new(), Compression::default());
        compressor.write_all(&raw)?;
        compressor.finish()
    }
}

// Parse the canonical .NET DateTimeOffset JSON representation, including its
// UTC offset and optional fractional seconds. The stored dates are rotation
// anchors, not additional activity switches in the pinned source.
pub(crate) fn parse_offset(value: &str) -> Option<(i64, u32)> {
    let bytes = value.as_bytes();
    let n = |a: usize, b: usize| {
        let digits = value.get(a..b)?;
        if !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        digits.parse::<i64>().ok()
    };
    if bytes.len() < 20
        || bytes.get(4) != Some(&b'-')
        || bytes.get(7) != Some(&b'-')
        || bytes.get(10) != Some(&b'T')
        || bytes.get(13) != Some(&b':')
        || bytes.get(16) != Some(&b':')
    {
        return None;
    }
    let (year, month, day, hour, minute, second) = (
        n(0, 4)?,
        n(5, 7)?,
        n(8, 10)?,
        n(11, 13)?,
        n(14, 16)?,
        n(17, 19)?,
    );
    if !(1..=9999).contains(&year)
        || !(1..=12).contains(&month)
        || hour > 23
        || minute > 59
        || second > 59
    {
        return None;
    }
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let months = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if day < 1 || day > months[(month - 1) as usize] {
        return None;
    }
    let mut pos = 19;
    let mut frac = 0;
    if bytes.get(pos) == Some(&b'.') {
        pos += 1;
        let first = pos;
        while bytes.get(pos).is_some_and(u8::is_ascii_digit) {
            pos += 1
        }
        if pos == first || pos - first > 7 {
            return None;
        }
        frac = value.get(first..pos)?.parse::<u32>().ok()? * 10u32.pow((7 + first - pos) as u32);
    }
    let offset = match bytes.get(pos) {
        Some(b'Z') if bytes.len() == pos + 1 => 0,
        Some(sign @ (b'+' | b'-'))
            if bytes.len() == pos + 6 && bytes.get(pos + 3) == Some(&b':') =>
        {
            let h = n(pos + 1, pos + 3)?;
            let m = n(pos + 4, pos + 6)?;
            if h > 14 || m > 59 || h == 14 && m != 0 {
                return None;
            }
            (h * 3600 + m * 60) * if *sign == b'+' { 1 } else { -1 }
        }
        _ => return None,
    };
    let y = year - 1;
    let days = y * 365 + y / 4 - y / 100
        + y / 400
        + months[..(month - 1) as usize].iter().sum::<i64>()
        + day
        - 1
        - 719162;
    Some((
        days * 86400 + hour * 3600 + minute * 60 + second - offset,
        frac,
    ))
}

/// Detached comparison with the original .NET DateTimeOffset field reader.
/// This is not the active activity configuration parser. No caller may
/// interpret an observed timestamp as an enabled event or an entitlement.
#[cfg(test)]
fn observe_explicit_offset_metadata(value: &str) -> Option<(i64, u32)> {
    let bytes = value.as_bytes();
    let normalized;
    let candidate = if bytes.get(19) == Some(&b'.') {
        let end = bytes[20..]
            .iter()
            .position(|b| !b.is_ascii_digit())
            .map_or(bytes.len(), |index| index + 20);
        let digits = end - 20;
        if digits > 16 {
            return None;
        }
        if digits > 7 {
            normalized = format!("{}{}", value.get(..27)?, value.get(end..)?);
            normalized.as_str()
        } else {
            value
        }
    } else {
        value
    };
    let (unix, ticks) = parse_offset(candidate)?;
    // DateTimeOffset represents UTC year 1 to 9999 inclusive. Local civil
    // date validity alone is insufficient when an explicit offset crosses
    // either UTC boundary.
    (-62_135_596_800..=253_402_300_799)
        .contains(&unix)
        .then_some((unix, ticks))
}

#[cfg(test)]
mod explicit_offset_metadata_tests {
    use super::*;

    #[test]
    fn original_explicit_offset_metadata_boundaries() {
        let baseline = observe_explicit_offset_metadata("2026-01-01T12:34:56.1234567+08:00")
            .expect("seven fractional digits");
        assert_eq!(baseline.1, 1_234_567);
        for value in [
            "2026-01-01T12:34:56.12345678+08:00",
            "2026-01-01T12:34:56.1234567890123456+08:00",
            "2026-01-01T04:34:56.123456789Z",
        ] {
            assert_eq!(observe_explicit_offset_metadata(value), Some(baseline));
        }
        for value in [
            "2026-01-01T12:34:56.12345678901234567+08:00",
            "0001-01-01T00:00:00+14:00",
            "9999-12-31T23:59:59-14:00",
        ] {
            assert_eq!(observe_explicit_offset_metadata(value), None);
        }
        for value in ["0001-01-01T14:00:00+14:00", "0001-01-01T00:00:00Z"] {
            assert_eq!(
                observe_explicit_offset_metadata(value),
                Some((-62_135_596_800, 0))
            );
        }
        for value in [
            "9999-12-31T09:59:59.9999999-14:00",
            "9999-12-31T23:59:59.9999999Z",
        ] {
            assert_eq!(
                observe_explicit_offset_metadata(value),
                Some((253_402_300_799, 9_999_999))
            );
        }
        // Keeping the active parser unchanged is intentional: detached
        // acceptance is not permission to load an activity profile.
        assert!(parse_offset("2026-01-01T12:34:56.12345678+08:00").is_none());
    }
}

#[cfg(test)]
mod world_tree_isolated_profile_tests {
    use super::*;
    use serde_json::{Value, json};

    fn profile(master: bool, events: Vec<Value>) -> JourneySchedule {
        JourneySchedule::from_shared_json(
            &json!({"Revision":1,"MasterEnabled":master,"Events":events}).to_string(),
        )
        .unwrap()
    }

    #[test]
    fn world_tree_isolated_profiles_do_not_expand_visibility() {
        let tree = |enabled| json!({"Id":4182,"Name":"Tree","Enabled":enabled});
        let dust = |enabled| json!({"Id":2403,"Name":"Dust","Enabled":enabled});
        let closed = profile(false, vec![tree(false), dust(false)]);
        let active = profile(true, vec![tree(true), dust(false)]);
        assert!(closed.world_tree_isolated_closed && !closed.world_tree_isolated_active);
        assert!(active.world_tree_isolated_active && !active.world_tree_isolated_closed);
        assert_eq!(closed.visibility().unwrap(), active.visibility().unwrap());
        assert_eq!(
            active.growth_refusal_profile,
            crate::growth_gate_denial::RefusalProfile::Unsupported
        );
        let timed =
            json!({"Id":4182,"Name":"Tree","Enabled":true,"StartUtc":"2026-01-01T00:00:00Z"});
        for denied in [
            profile(true, vec![tree(true)]),
            profile(true, vec![tree(true), dust(true)]),
            profile(
                true,
                vec![
                    tree(true),
                    dust(false),
                    json!({"Id":320,"Name":"Gift","Enabled":true}),
                ],
            ),
            profile(true, vec![timed, dust(false)]),
            profile(false, vec![tree(true), dust(false)]),
            profile(true, vec![tree(false), dust(false)]),
        ] {
            assert!(!denied.world_tree_isolated_active && !denied.world_tree_isolated_closed);
        }
    }
}

#[cfg(test)]
mod pixel_isolated_profile_tests {
    use super::*;
    use serde_json::{Value, json};
    fn profile(master: bool, events: Vec<Value>) -> JourneySchedule {
        JourneySchedule::from_shared_json(
            &json!({"Revision":1,"MasterEnabled":master,"Events":events}).to_string(),
        )
        .unwrap()
    }
    #[test]
    fn pixel_metadata_isolated_only_and_not_generic_visibility() {
        let pixel = |enabled| json!({"Id":601,"Name":"Pixel","Enabled":enabled});
        let dust = |enabled| json!({"Id":2403,"Name":"Dust","Enabled":enabled});
        let closed = profile(false, vec![pixel(false), dust(false)]);
        let active = profile(true, vec![pixel(true), dust(false)]);
        assert!(closed.pixel_isolated_closed && !closed.pixel_isolated_active);
        assert!(active.pixel_isolated_active && !active.pixel_isolated_closed);
        assert_eq!(closed.visibility().unwrap(), active.visibility().unwrap());
        assert_ne!(
            active.visibility().unwrap(),
            active.pixel_visibility().unwrap()
        );
        for denied in [
            profile(true, vec![pixel(true)]),
            profile(true, vec![pixel(true), dust(true)]),
            profile(
                true,
                vec![
                    pixel(true),
                    dust(false),
                    json!({"Id":4182,"Name":"Tree","Enabled":true}),
                ],
            ),
            profile(
                true,
                vec![
                    json!({"Id":601,"Name":"Pixel","Enabled":true,"StartUtc":"2026-01-01T00:00:00Z"}),
                    dust(false),
                ],
            ),
            profile(false, vec![pixel(true), dust(false)]),
        ] {
            assert!(!denied.pixel_isolated_active && !denied.pixel_isolated_closed);
        }
    }
}

#[cfg(test)]
mod panda_isolated_profile_tests {
    use super::*;

    #[test]
    fn panda_requires_explicit_disabled_implicit_golden_dust() {
        fn profile(dust: Option<bool>) -> JourneySchedule {
            let mut events = vec![serde_json::json!({"Id":2637,"Name":"Panda","Enabled":true})];
            if let Some(enabled) = dust {
                events.push(serde_json::json!({"Id":2403,"Name":"GoldenDust","Enabled":enabled}));
            }
            JourneySchedule::from_shared_json(
                &serde_json::json!({"Revision":1,"MasterEnabled":true,"Events":events}).to_string(),
            )
            .unwrap()
        }
        assert!(profile(Some(false)).panda_first_chance);
        assert!(!profile(None).panda_first_chance);
        assert!(!profile(Some(true)).panda_first_chance);
    }
}
