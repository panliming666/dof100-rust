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
    /// Explicit, isolated HoneyTime short-progress profile; claims stay closed.
    pub honey_enabled: bool,
    /// Exact isolated operator profile for a read-only existing contract.
    pub privilege_read_only: bool,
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
        crate::activity_control::ActivitySnapshot::parse(json)?;
        let snapshot: Snapshot = serde_json::from_str(json).map_err(|_| {
            std::io::Error::new(std::io::ErrorKind::InvalidData, "invalid activity file")
        })?;
        if snapshot.master_enabled && snapshot.events.iter().any(|e| e.id == 313 && e.enabled) {
            // Source dates are rotation anchors, not extra eligibility
            // switches. Accept only the explicit standalone Honey profile.
            if !snapshot.events.iter().any(|e| e.id == 2403 && !e.enabled)
                || snapshot.events.iter().any(|e| e.enabled && e.id != 313)
            {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "invalid or unsupported Honey-only activity profile",
                ));
            }
            return Ok(Self {
                revision: snapshot.revision,
                honey_enabled: true,
                ..Self::default()
            });
        }
        if snapshot.master_enabled
            && snapshot
                .events
                .iter()
                .any(|e| matches!(e.id, 389 | 2208) && e.enabled)
        {
            Self::from_json(json)
        } else {
            Ok(Self {
                revision: snapshot.revision,
                enabled: false,
                weekly_enabled: false,
                weekly_start_day: None,
                honey_enabled: false,
                // An ordinary source master switch may have 2484 enabled by
                // default. Never activate the read-only projection unless
                // the operator explicitly isolates it and turns both the
                // purchase entry and implicit GoldenDust entry off.
                privilege_read_only: snapshot.master_enabled
                    && snapshot.events.iter().any(|e| e.id == 2484 && e.enabled)
                    && snapshot.events.iter().any(|e| e.id == 2483 && !e.enabled)
                    && snapshot.events.iter().any(|e| e.id == 2403 && !e.enabled)
                    && snapshot.events.iter().all(|e| !e.enabled || e.id == 2484),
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
            honey_enabled: false,
            privilege_read_only: false,
        })
    }
    pub fn visibility(&self) -> std::io::Result<Vec<u8>> {
        self.visibility_for_roster(false)
    }
    /// A read-only account-specific roster view never enables the generic
    /// activity packet or an unimplemented selected-character action.
    pub(crate) fn visibility_for_roster(&self, owned: bool) -> std::io::Result<Vec<u8>> {
        let mut ids = vec![414u16, 462, 482, 2449];
        if self.enabled {
            ids.extend([312, 389]);
        }
        if self.weekly_enabled {
            ids.push(2208);
        }
        if self.honey_enabled {
            ids.push(313);
        }
        if self.privilege_read_only && owned {
            ids.push(2484);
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
