//! A115: exact fixed fd72 original default ElfSong lobby N2149 read only.
//! The source default ephemeral projection is not a run, a placement,
//! research eligibility, a reward or persistent book mutation.
use crate::festival::NativeFestivalCatalog;
use serde_json::Value;

/// Dedicated source default-only read projection, never a gameplay
/// activity or generic visibility bit. Explicit local profile only.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ElfSongDefaultProfile {
    #[default]
    Unsupported,
    Closed,
    Active,
}
impl ElfSongDefaultProfile {
    pub(crate) fn from_snapshot(raw: &crate::activity_control::ActivitySnapshot) -> Self {
        let Some(entry) = raw.events.iter().find(|e| e.id == 4180) else {
            return Self::Unsupported;
        };
        if entry.start_utc.is_some()
            || entry.end_utc.is_some()
            || !raw.events.iter().any(|e| e.id == 2403 && !e.enabled)
            || raw.events.iter().any(|e| e.enabled && e.id != 4180)
        {
            return Self::Unsupported;
        }
        match (raw.master_enabled, entry.enabled) {
            (false, false) => Self::Closed,
            (true, true) => Self::Active,
            _ => Self::Unsupported,
        }
    }
}

// First six fields of the 87 fixed rows of FestivalRules.Research in
// fd72 ElfActivities.Pvf.cs: node, parent, rounds, kind, tag, variant.
// The price and item columns are deliberately absent: no research action.
const RESEARCH: [[i16; 6]; 87] = [
    [100, -1, 1, 0, 0, 2],
    [101, 100, 2, 0, 0, 3],
    [102, 100, 2, 0, 0, 4],
    [103, -1, 1, 0, 1, 2],
    [104, 103, 2, 0, 1, 3],
    [105, 103, 2, 0, 1, 4],
    [106, -1, 1, 0, 2, 2],
    [107, 106, 2, 0, 2, 3],
    [108, 106, 2, 0, 2, 4],
    [109, -1, 1, 0, 3, 2],
    [110, 109, 2, 0, 3, 3],
    [111, 109, 2, 0, 3, 4],
    [200, -1, 1, 0, 4, 2],
    [201, 200, 1, 0, 5, 1],
    [202, 201, 1, 0, 5, 2],
    [203, 202, 2, 0, 5, 3],
    [204, 202, 2, 0, 4, 3],
    [205, 200, 1, 0, 6, 1],
    [206, 205, 1, 0, 6, 2],
    [207, 206, 2, 0, 6, 3],
    [208, 206, 2, 0, 6, 4],
    [209, 200, 2, 0, 7, 1],
    [210, 209, 2, 0, 7, 2],
    [211, 210, 3, 0, 7, 3],
    [212, 210, 3, 0, 7, 4],
    [300, -1, 1, 0, 8, 2],
    [301, 300, 2, 0, 8, 3],
    [302, 300, 2, 0, 8, 4],
    [303, -1, 1, 0, 9, 2],
    [304, 303, 2, 0, 9, 3],
    [305, 303, 2, 0, 9, 4],
    [306, -1, 1, 0, 10, 2],
    [307, 306, 2, 0, 10, 3],
    [308, 306, 2, 0, 10, 4],
    [400, -1, 0, 1, 0, 1],
    [401, 400, 1, 1, 0, 2],
    [402, 401, 1, 1, 0, 3],
    [403, 402, 2, 1, 0, 4],
    [404, 402, 2, 1, 0, 5],
    [405, -1, 1, 1, 1, 1],
    [406, 405, 1, 1, 1, 2],
    [407, 406, 1, 1, 1, 3],
    [408, 407, 2, 1, 1, 4],
    [409, 407, 2, 1, 1, 5],
    [410, -1, 1, 1, 2, 1],
    [411, 410, 1, 1, 2, 2],
    [412, 411, 1, 1, 2, 3],
    [413, 412, 2, 1, 2, 4],
    [414, 412, 2, 1, 2, 5],
    [500, -1, 0, 1, 3, 1],
    [501, 500, 1, 1, 3, 2],
    [502, 501, 1, 1, 3, 3],
    [503, 502, 2, 1, 3, 4],
    [504, 502, 2, 1, 3, 5],
    [505, -1, 1, 1, 4, 1],
    [506, 505, 1, 1, 4, 2],
    [507, 506, 1, 1, 4, 3],
    [508, 507, 2, 1, 4, 4],
    [509, 507, 2, 1, 4, 5],
    [510, -1, 1, 1, 5, 1],
    [511, 510, 1, 1, 5, 2],
    [512, 511, 1, 1, 5, 3],
    [513, 512, 2, 1, 5, 4],
    [514, 512, 2, 1, 5, 5],
    [600, -1, 1, 1, 6, 1],
    [601, 600, 2, 1, 6, 2],
    [602, 601, 2, 1, 6, 3],
    [603, 602, 3, 1, 6, 4],
    [604, 602, 3, 1, 6, 5],
    [605, -1, 1, 1, 7, 1],
    [606, 605, 2, 1, 7, 2],
    [607, 606, 2, 1, 7, 3],
    [608, 607, 3, 1, 7, 4],
    [609, 607, 3, 1, 7, 5],
    [610, -1, 1, 1, 8, 1],
    [611, 610, 2, 1, 8, 2],
    [612, 611, 2, 1, 8, 3],
    [613, 612, 3, 1, 8, 4],
    [614, 612, 3, 1, 8, 5],
    [700, -1, 0, 0, 0, 1],
    [701, -1, 0, 0, 1, 1],
    [702, -1, 0, 0, 2, 1],
    [703, -1, 0, 0, 3, 1],
    [704, -1, 0, 0, 8, 1],
    [705, -1, 0, 0, 9, 1],
    [706, -1, 0, 0, 10, 1],
    [707, -1, 0, 0, 4, 1],
];

fn initial_done(row: &[i16; 6]) -> bool {
    row[2] == 0 && row[1] < 0
}

// Fixed source Defense03.Variant: the same max selector for a known set
// of completed research rows. This is display arithmetic, not a research
// decision or a placement permission.
fn max_variant(kind: i16, tag: i16, completed: impl Fn(&[i16; 6]) -> bool) -> i32 {
    RESEARCH
        .iter()
        .filter(|row| row[3] == kind && row[4] == tag && completed(row))
        .map(|row| i32::from(row[5]))
        .max()
        .unwrap_or(0)
}

fn initial_variant(kind: i16, tag: i16) -> i32 {
    max_variant(kind, tag, initial_done)
}

// Detached complete observations only. No derivation or validation of
// research progression, eligibility, or actual runtime state. An unknown
// catalog node is outside this source projection rather than defaulting it.
#[cfg(test)]
fn observed_variant(kind: i16, tag: i16, completed: Option<&[i16]>) -> Option<i32> {
    let completed = completed?;
    let known_group = match kind {
        0 => (0..11).contains(&tag),
        1 => (0..9).contains(&tag),
        _ => false,
    };
    if !known_group
        || completed
            .iter()
            .any(|node| !RESEARCH.iter().any(|row| row[0] == *node))
    {
        return None;
    }
    Some(max_variant(kind, tag, |row| completed.contains(&row[0])))
}

fn initial_research_state(row: &[i16; 6]) -> i32 {
    if initial_done(row) {
        return 4;
    }
    if row[1] >= 0
        && !RESEARCH
            .iter()
            .any(|parent| parent[0] == row[1] && initial_done(parent))
    {
        return 1;
    }
    // Only initial Done is populated. No Learning, no selection or paid
    // research. Preserve the source same-parent/kind/tag sibling exclusion.
    if row[1] >= 0
        && RESEARCH.iter().any(|other| {
            other[0] != row[0]
                && other[1] == row[1]
                && other[3] == row[3]
                && other[4] == row[4]
                && initial_done(other)
        })
    {
        return 1;
    }
    2
}

fn put_i16(data: &mut [u8; 981], offset: usize, value: i16) {
    data[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn put_i32(data: &mut [u8; 981], offset: usize, value: i32) {
    data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn projection() -> [u8; 981] {
    let mut data = [0u8; 981];
    // ElfDefenseTable.InitialPopulation and FestivalRules.SongDaily.
    data[2] = 4;
    data[4] = 5;
    // Defense03.Projection; only the default transient lobby, no run.
    for i in 0..100 {
        let offset = 7 + i * 7;
        let (node, state) = RESEARCH
            .get(i)
            .map_or((-1, 1), |row| (row[0], initial_research_state(row)));
        put_i16(&mut data, offset, node);
        put_i32(&mut data, offset + 3, state);
    }
    // ElfDefenseTable.Resources [0,25,1,25,2,25,3,25,4,25].
    for i in 0..5 {
        put_i32(&mut data, 707 + 4 * i, 25);
    }
    // Original zero troops/buildings with source initial research variants.
    for (start, kind, size) in [(727, 1, 9), (835, 0, 11)] {
        for tag in 0..size {
            let offset = start + 12 * tag;
            put_i32(&mut data, offset, tag as i32);
            put_i32(&mut data, offset + 8, initial_variant(kind, tag as i16));
        }
    }
    for i in 0..7 {
        put_i16(&mut data, 967 + 2 * i, -1);
    }
    data
}

/// Strictly default existing current owner's book or a naturally absent
/// book, with the actual real service day. The actual caller must validate
/// selected current owner/readiness/visibility before emission. No new Song
/// day or book is stored. Nondefault/active/settlement states remain refused.
pub(crate) fn default_body(
    document: Option<&Value>,
    owner: &str,
    service_day: i32,
) -> Option<[u8; 981]> {
    if owner.is_empty() || service_day < 0 {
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
    for key in ["Song", "Defense", "LeafDay03", "LeafThrough03"] {
        if account.get(key)? != default.get(key)? {
            return None;
        }
    }
    let song = account.get("Song")?;
    let day = i32::try_from(song.get("Day")?.as_i64()?).ok()?;
    let leaf_day = i32::try_from(account.get("LeafDay03")?.as_i64()?).ok()?;
    if day > service_day || leaf_day > service_day {
        return None;
    }
    // Source RollDefense03 returns Song.At(day) before any writes or mail
    // if Play == Guid.Empty; exact default fields already prove that case.
    Some(projection())
}

#[cfg(test)]
mod tests {
    use super::default_body;
    use serde_json::json;
    use sha2::{Digest, Sha256};

    #[test]
    fn exact_source_default_elf_song_lobby_projection_only() {
        let day = 740000;
        let expected = default_body(None, "owner", day).unwrap();
        // Independently derived byte fingerprint from original fixed source
        // fields (not a captured user packet or a seeded play).
        assert_eq!(
            format!("{:x}", Sha256::digest(expected)),
            "27f6d81374ed8bc41fd805a34da1d0e8100a39e52f47492668e942f3fce03015"
        );
        assert_eq!((expected[2], expected[4], expected[6]), (4, 5, 0));
        assert_eq!(&expected[967..], &[255; 14]);
        for doc in [
            json!({}),
            json!({"Festivals": {}}),
            json!({"Festivals":{"other":{"Song":{"Research":50}}}}),
            json!({"Festivals":{"owner":{}}}),
            json!({"Festivals":{"owner":{"Song":{"Day":-1}}}}),
            json!({"Festivals":{"owner":{"Song":{"Revision":0,"Day":-1,"Entries":0,"BonusEntries":0,
                "Research":0,"Play":"00000000-0000-0000-0000-000000000000","Character":0,
                "Cleared":0,"Best":0},"Defense":null,"LeafDay03":-1,"LeafThrough03":0}}}),
        ] {
            let before = doc.clone();
            assert_eq!(default_body(Some(&doc), "owner", day), Some(expected));
            assert_eq!(doc, before);
        }
        assert_eq!(default_body(None, "", day), None);
        assert_eq!(default_body(None, "owner", -1), None);
    }

    #[test]
    fn isolated_default_profile_only() {
        use super::ElfSongDefaultProfile as Profile;
        use crate::activity_control::ActivitySnapshot;
        let mut raw=ActivitySnapshot::parse(r#"{"Revision":1,"MasterEnabled":false,"Events":[{"Id":4180,"Name":"精灵战歌","Enabled":false},{"Id":2403,"Name":"黄金之沙","Enabled":false}]}"#).unwrap();
        assert_eq!(Profile::from_snapshot(&raw), Profile::Closed);
        raw.master_enabled = true;
        raw.events
            .iter_mut()
            .find(|e| e.id == 4180)
            .unwrap()
            .enabled = true;
        assert_eq!(Profile::from_snapshot(&raw), Profile::Active);
        let mut mixed = raw.clone();
        mixed
            .events
            .iter_mut()
            .find(|e| e.id == 2403)
            .unwrap()
            .enabled = true;
        assert_eq!(Profile::from_snapshot(&mixed), Profile::Unsupported);
        let mut absent = raw.clone();
        absent.events.retain(|e| e.id != 2403);
        assert_eq!(Profile::from_snapshot(&absent), Profile::Unsupported);
        raw.events
            .iter_mut()
            .find(|e| e.id == 4180)
            .unwrap()
            .end_utc = Some("2050-01-01T00:00:00Z".into());
        assert_eq!(Profile::from_snapshot(&raw), Profile::Unsupported);
    }

    #[test]
    fn refusal_of_nondefault_active_and_malformed_elf_song_state() {
        let day = 740000;
        for doc in [
            json!([]),
            json!({"Festivals":null}),
            json!({"Festivals":[]}),
            json!({"Festivals":{"owner":null}}),
            json!({"Festivals":{"owner":{"Song":null}}}),
            json!({"Festivals":{"owner":{"Song":[]}}}),
            json!({"Festivals":{"owner":{"Song":{"Day":"-1"}}}}),
            json!({"Festivals":{"owner":{"Song":{"Day":day}}}}),
            json!({"Festivals":{"owner":{"Song":{"Day":day+1}}}}),
            json!({"Festivals":{"owner":{"Song":{"Entries":1}}}}),
            json!({"Festivals":{"owner":{"Song":{"BonusEntries":1}}}}),
            json!({"Festivals":{"owner":{"Song":{"Research":1}}}}),
            json!({"Festivals":{"owner":{"Song":{"Revision":1}}}}),
            json!({"Festivals":{"owner":{"Song":{"Character":1}}}}),
            json!({"Festivals":{"owner":{"Song":{"Cleared":1}}}}),
            json!({"Festivals":{"owner":{"Song":{"Best":1}}}}),
            json!({"Festivals":{"owner":{"Song":{"Play":"00000000-0000-0000-0000-000000000001"}}}}),
            json!({"Festivals":{"owner":{"Song":{"unknown":true}}}}),
            json!({"Festivals":{"owner":{"Defense":{}}}}),
            json!({"Festivals":{"owner":{"LeafDay03":day}}}),
            json!({"Festivals":{"owner":{"LeafThrough03":1}}}),
            json!({"Festivals":{"owner":{"DustCN":{"Prayers":1}}}}),
        ] {
            let before = doc.clone();
            assert_eq!(default_body(Some(&doc), "owner", day), None);
            assert_eq!(doc, before);
        }
    }
}

#[cfg(test)]
mod observed_variant_tests {
    use super::*;

    #[test]
    fn original_variant_max_is_separate_for_each_kind_and_tag() {
        // Detached known catalog rows; neither completion nor placement is
        // performed by this test. Existing parent and child both display max.
        let done = [700, 100, 101, 701, 103, 400, 401, 402, 403, 500];
        assert_eq!(observed_variant(0, 0, Some(&done)), Some(3));
        assert_eq!(observed_variant(0, 1, Some(&done)), Some(2));
        assert_eq!(observed_variant(1, 0, Some(&done)), Some(4));
        assert_eq!(observed_variant(1, 3, Some(&done)), Some(1));
        assert_eq!(observed_variant(0, 5, Some(&done)), Some(0));
        let reversed: Vec<_> = done.into_iter().rev().collect();
        assert_eq!(observed_variant(0, 0, Some(&reversed)), Some(3));
        assert_eq!(observed_variant(0, 0, Some(&[700, 100, 101, 101])), Some(3));
    }

    #[test]
    fn original_initial_variant_is_unchanged_for_every_catalog_group() {
        let done: Vec<_> = RESEARCH
            .iter()
            .filter(|row| initial_done(row))
            .map(|row| row[0])
            .collect();
        assert_eq!(done, [400, 500, 700, 701, 702, 703, 704, 705, 706, 707]);
        for (kind, count) in [(0, 11), (1, 9)] {
            for tag in 0..count {
                assert_eq!(
                    observed_variant(kind, tag, Some(&done)),
                    Some(initial_variant(kind, tag))
                );
            }
        }
    }

    #[test]
    fn absent_or_unsupported_observations_are_not_zero_variants() {
        // Known empty is a mathematical observation, not a real new run.
        assert_eq!(observed_variant(0, 0, Some(&[])), Some(0));
        assert_eq!(observed_variant(0, 0, None), None);
        assert_eq!(observed_variant(0, 0, Some(&[700, -1])), None);
        assert_eq!(observed_variant(0, 11, Some(&[700])), None);
        assert_eq!(observed_variant(1, 9, Some(&[400])), None);
        assert_eq!(observed_variant(2, 0, Some(&[])), None);
    }
}
