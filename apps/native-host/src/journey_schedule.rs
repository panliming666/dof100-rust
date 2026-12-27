//! Read-only Journey-only activity profile. Other active events require their
//! own source implementations and cannot be silently exposed by this profile.
use flate2::{Compression, write::ZlibEncoder};
use serde::Deserialize;
use std::{collections::BTreeSet, io::Write};

#[derive(Clone, Debug, Default)]
pub struct JourneySchedule {
    pub revision: i64,
    pub enabled: bool,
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
}
impl JourneySchedule {
    /// Existing shared activity file may be a skin-coupon-only profile. In
    /// that case Journey is off and the original coupon path is untouched.
    /// If Journey is requested, require its strictly supported profile.
    pub fn from_shared_json(json: &str) -> std::io::Result<Self> {
        let snapshot: Snapshot = serde_json::from_str(json).map_err(|_| {
            std::io::Error::new(std::io::ErrorKind::InvalidData, "invalid activity file")
        })?;
        if snapshot.master_enabled && snapshot.events.iter().any(|e| e.id == 389 && e.enabled) {
            Self::from_json(json)
        } else {
            Ok(Self {
                revision: snapshot.revision,
                enabled: false,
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
                    .any(|e| e.enabled && !matches!(e.id, 312 | 389)))
        {
            return Err(invalid());
        }
        Ok(Self {
            revision: snapshot.revision,
            enabled: snapshot.master_enabled
                && snapshot.events.iter().any(|e| e.id == 389 && e.enabled),
        })
    }
    pub fn visibility(&self) -> std::io::Result<Vec<u8>> {
        let ids: &[u16] = if self.enabled {
            &[312, 389, 414, 462, 482, 2449]
        } else {
            &[414, 462, 482, 2449]
        };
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
