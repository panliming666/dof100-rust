//! fd72 worn-part clone appearance. This is a visual reference; it does not
//! move, copy, qualify or grant the donor item or any of its attributes.
use crate::store::{CharacterRecord, StoreError};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, sync::OnceLock};

const KEY: &str = "worn_clone_visuals";
const SOURCE: &str = "fd72e69992bcdf9cf46257469944832420df8a28";
const HASH: &str = "7564124edef16c51392f036d2fbad294b2adeb03cb541718d785ff74c771ac39";

#[cfg(test)]
#[path = "clone_visual/store_tests.rs"]
mod store_tests;

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Clone {
    item: i64,
    part: i32,
    jobs: u16,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    schema: u8,
    source_commit: String,
    profile: String,
    clones: Vec<Clone>,
    worn_ranges: Vec<[i64; 3]>,
}
/// R: equivalent of Serve100 LocalAvatarCloneCatalog.Parse. Exported with
/// AradForge from the Q growth client: intersect equipment.lst with exact
/// [item category] "clear avatar" and the eight wearable avatar types.
/// No names, icons or grade heuristics. Includes all original fd72 clones.
fn clear_ids() -> &'static [i64] {
    static IDS: OnceLock<Vec<i64>> = OnceLock::new();
    IDS.get_or_init(|| {
        serde_json::from_str(include_str!("clone_r.json")).expect("R clear avatar IDs")
    })
}
// AradForge, S archive (unchanged in T). Intersect the 2029 registered
// [weapon avatar] models with the exact [item category] "clear avatar"
// token. Some of these weapons are stored in the coat directory.
const CLEAR_WEAPONS: [i64; 101] = [
    101501732, 101501832, 101501857, 101501870, 101501891, 101501919, 101501951, 116600466,
    401500112, 401500152, 401500184, 401500194, 401500210, 401500230, 401500236, 401500254,
    401500268, 401600052, 401600053, 401600054, 401600055, 401600056, 401600057, 402600043,
    402600044, 402600045, 402600046, 402600047, 402600048, 403600042, 403600043, 403600044,
    403600045, 403600046, 403600047, 404600043, 404600044, 404600045, 404600046, 404600047,
    404600048, 405600042, 405600043, 405600044, 405600045, 405600046, 405600047, 406600047,
    406600048, 406600049, 406600050, 406600051, 406600052, 407600043, 407600044, 407600045,
    407600046, 407600047, 407600048, 408600044, 408600045, 408600046, 408600047, 408600048,
    408600049, 409600079, 409600080, 409600081, 409600082, 409600083, 409600084, 412600251,
    412600252, 412600253, 412600254, 412600255, 412600256, 413600073, 413600074, 413600075,
    413600076, 413600077, 413600078, 414600067, 414600068, 414600069, 414600070, 414600071,
    414600072, 415600068, 415600069, 415600070, 415600071, 415600072, 415600073, 416600056,
    416600057, 416600058, 416600059, 416600060, 416600061,
];

fn supported(part: i32) -> bool {
    (0..8).contains(&part) || part == 10 && crate::campaign86::s_profile()
}

fn visual_part(job: u8, part: i32, item: i64) -> bool {
    crate::skill_switch_projection::SkillSwitchCatalog::pinned()
        .is_ok_and(|c| c.visual_part(item, part, job))
}

impl Catalog {
    fn pinned() -> Result<&'static Self, StoreError> {
        static DATA: OnceLock<Option<Catalog>> = OnceLock::new();
        DATA.get_or_init(|| {
            let bytes = include_bytes!("../resources/native-entry/clone-visual-fd72.json");
            if format!("{:x}", Sha256::digest(bytes)) != HASH {
                return None;
            }
            let data: Self = serde_json::from_slice(bytes).ok()?;
            if data.schema != 1
                || data.source_commit != SOURCE
                || data.profile != "isolated-original-factory-no-mod-overrides"
                || data.clones.is_empty()
                || data.worn_ranges.is_empty()
                || data.clones.iter().any(|entry| {
                    entry.item <= 0 || !(0..8).contains(&entry.part) || entry.jobs == 0
                })
                || data
                    .clones
                    .windows(2)
                    .any(|pair| pair[0].item >= pair[1].item)
                || data.worn_ranges.iter().any(|range| {
                    range[0] <= 0 || range[0] > range[1] || !(0..8).contains(&range[2])
                })
                || data
                    .worn_ranges
                    .windows(2)
                    .any(|pair| pair[0][1] >= pair[1][0])
            {
                return None;
            }
            Some(data)
        })
        .as_ref()
        .ok_or(StoreError::InvalidRecord)
    }
    fn clone_part(&self, job: u8, part: i32, item: i64) -> bool {
        if crate::campaign86::r_profile() {
            let ids = if part == 10 && crate::campaign86::s_profile() {
                &CLEAR_WEAPONS[..]
            } else {
                clear_ids()
            };
            return ids.binary_search(&item).is_ok() && visual_part(job, part, item);
        }
        job < 16
            && self
                .clones
                .binary_search_by_key(&item, |entry| entry.item)
                .ok()
                .is_some_and(|index| {
                    let entry = &self.clones[index];
                    entry.part == part && entry.jobs & (1 << job) != 0
                })
    }
    fn donor_part(&self, job: u8, part: i32, item: i64) -> bool {
        if item <= 0 || item >= i64::from(u32::MAX) || self.clone_part(job, part, item) {
            return false;
        }
        if crate::campaign86::r_profile() {
            return visual_part(job, part, item);
        }
        let index = self.worn_ranges.partition_point(|range| range[0] <= item);
        index > 0 && {
            let range = self.worn_ranges[index - 1];
            item <= range[1] && range[2] == i64::from(part)
        }
    }
}

/// Original getter order includes the literal key check before JSON parsing.
/// Invalid references return zero; malformed JSON reached by a real clone is
/// an error, matching the original reader rather than repairing the record.
pub fn visual(row: &CharacterRecord, part: i32, worn: i64) -> Result<u32, StoreError> {
    if !supported(part) || !row.state_json.contains(KEY) {
        return Ok(0);
    }
    let catalog = Catalog::pinned()?;
    if !catalog.clone_part(row.job, part, worn) {
        return Ok(0);
    }
    let root: Value =
        serde_json::from_str(&row.state_json).map_err(|_| StoreError::InvalidRecord)?;
    if root.is_null() {
        return Ok(0);
    }
    let root = root.as_object().ok_or(StoreError::InvalidRecord)?;
    let Some(pair) = root
        .get(KEY)
        .and_then(Value::as_object)
        .and_then(|slots| slots.get(&part.to_string()))
        .and_then(Value::as_array)
        .filter(|pair| pair.len() == 2)
    else {
        return Ok(0);
    };
    let Some(donor) = pair[1].as_u64().and_then(|value| u32::try_from(value).ok()) else {
        return Ok(0);
    };
    if pair[0].as_i64() == Some(worn) && catalog.donor_part(row.job, part, i64::from(donor)) {
        Ok(donor)
    } else {
        Ok(0)
    }
}

/// Called after the original wear/equipment and tint changes, before switch
/// references. A clone inherits its outgoing donor, or the outgoing clone's
/// valid donor. Unequip/non-clone/empty donor clears only the requested part.
pub fn exchange(
    before: &CharacterRecord,
    state: &str,
    part: i32,
    incoming: i64,
    outgoing: i64,
) -> Result<String, StoreError> {
    if !supported(part) {
        return Ok(state.to_owned());
    }
    let catalog = Catalog::pinned()?;
    let donor = if catalog.clone_part(before.job, part, incoming) {
        if catalog.donor_part(before.job, part, outgoing) {
            u32::try_from(outgoing).map_err(|_| StoreError::InvalidRecord)?
        } else {
            visual(before, part, outgoing)?
        }
    } else {
        0
    };
    if donor == 0 && !state.contains(KEY) {
        return Ok(state.to_owned());
    }
    let mut root: Value = serde_json::from_str(state).map_err(|_| StoreError::InvalidRecord)?;
    let root_object = root.as_object_mut().ok_or(StoreError::InvalidRecord)?;
    let slots = root_object
        .entry(KEY.to_owned())
        .or_insert_with(|| Value::Object(Map::new()));
    if !slots.is_object() {
        *slots = Value::Object(Map::new());
    }
    let slots = slots.as_object_mut().ok_or(StoreError::InvalidRecord)?;
    if donor == 0 {
        slots.shift_remove(&part.to_string());
    } else {
        slots.insert(part.to_string(), json!([incoming, donor]));
    }
    if slots.is_empty() {
        root_object.shift_remove(KEY);
    }
    crate::source_state_json::state(&root)
}

/// LocalEquipmentPackets.NativeActorFields reserves two bytes after
/// durability, before the linked template. The native Mode1 dye block
/// starts at +34 and expiry is at +39. Mode0 remains a separate +12 row.
pub(crate) fn actor_link_offset() -> usize {
    if crate::campaign86::s_profile() {
        14
    } else {
        12
    }
}
/// Serve100 LocalEquipmentPackets.NativeActorRow and AvatarSuffix carry
/// the linked template separately from the wearer's option and durability.
pub(crate) fn detailed_link(
    row: &CharacterRecord,
    part: u8,
    worn: u32,
) -> Result<[u8; 4], StoreError> {
    if !crate::campaign86::r_profile() || !supported(i32::from(part)) {
        return Ok([0; 4]);
    }
    Ok(visual(row, i32::from(part), i64::from(worn))?.to_le_bytes())
}

/// The source's mode-0 summary overlay runs before aura/pet/dye insertions.
/// Zero references leave the template bytes unchanged. The R profile also
/// writes the same appearance into the separate detailed actor layout.
pub fn overlay_summary(
    row: &CharacterRecord,
    avatars: &BTreeMap<u8, u32>,
    packet: &mut [u8],
) -> Result<(), StoreError> {
    if packet.len() < 151 {
        return Err(StoreError::InvalidRecord);
    }
    let name_length = u32::from_le_bytes(
        packet[147..151]
            .try_into()
            .map_err(|_| StoreError::InvalidRecord)?,
    ) as usize;
    let rows = 151 + name_length + 6;
    if name_length > 128
        || rows + 14 * 25 > packet.len()
        || packet[rows - 1] != 14
        || (0..14).any(|part| packet[rows + part * 25] != part as u8)
    {
        return Err(StoreError::InvalidRecord);
    }
    // Mode0 accepts only the displayed weapon avatar template. Mode1
    // retains the clone ID and the link separately. Slot 12 stays intact.
    if crate::campaign86::s_profile()
        && let Some(&weapon) = avatars.get(&10)
    {
        let donor = visual(row, 10, i64::from(weapon))?;
        if donor != 0 {
            let offset = rows + 10 * 25 + 1;
            packet[offset..offset + 4].copy_from_slice(&donor.to_le_bytes());
        }
    }
    for part in 0..8u8 {
        if let Some(&worn) = avatars.get(&part) {
            let donor = visual(row, i32::from(part), i64::from(worn))?;
            if donor != 0 {
                let offset = rows + usize::from(part) * 25 + 12;
                packet[offset..offset + 4].copy_from_slice(&donor.to_le_bytes());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{Engine, engine::general_purpose::STANDARD};

    #[test]
    fn weapon_clone_catalog_matches_weapon_slot_only() {
        assert!(CLEAR_WEAPONS.windows(2).all(|w| w[0] < w[1]));
        let models = crate::skill_switch_projection::SkillSwitchCatalog::pinned().unwrap();
        for id in CLEAR_WEAPONS {
            assert_eq!(models.avatar_slot(id), Some(10));
            assert!(clear_ids().binary_search(&id).is_err());
        }
    }

    #[test]
    fn starter86_clear_avatars_include_fd72_and_event_grades() {
        let ids = clear_ids();
        assert!(ids.windows(2).all(|p| p[0] > 0 && p[0] < p[1]));
        assert!(
            Catalog::pinned()
                .unwrap()
                .clones
                .iter()
                .all(|r| ids.binary_search(&r.item).is_ok())
        );
        for item in [101500846, 101511003] {
            assert!(ids.binary_search(&item).is_ok());
        }
        for item in [101500807, 101510965] {
            assert!(ids.binary_search(&item).is_err());
        }
    }
    #[test]
    #[ignore = "private R profile"]
    fn starter86_all_clear_avatars_have_valid_job_and_part() {
        assert!(crate::campaign86::r_profile());
        let catalog = Catalog::pinned().unwrap();
        let models = crate::skill_switch_projection::SkillSwitchCatalog::pinned().unwrap();
        let mut coverage = [0u8; 16];
        for &id in clear_ids() {
            let part = models
                .avatar_slot(id)
                .unwrap_or_else(|| panic!("missing avatar model {id}"));
            assert!(part < 8);
            let mut valid = false;
            for (job, mask) in coverage.iter_mut().enumerate() {
                if catalog.clone_part(job as u8, i32::from(part), id) {
                    valid = true;
                    *mask |= 1 << part;
                    assert!(!catalog.donor_part(job as u8, i32::from(part), id));
                }
            }
            assert!(valid, "no eligible job for {id}");
        }
        assert_eq!(coverage, [u8::MAX; 16]);
    }
    #[test]
    #[ignore = "actual fd72 summary then original AvatarTintRows.Scene ordering"]
    fn actual_fd72_clone_visual_dyed_summary_matches_source() {
        let bytes =
            std::fs::read(std::env::var("CSHARP_CLONE_VISUAL_SOURCE_JSON").unwrap()).unwrap();
        assert!(bytes.len() < 67_108_864);
        let source: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(source["SourceCommit"], SOURCE);
        let scenes = source["Scenes"].as_array().unwrap();
        assert_eq!(scenes.len(), 12);
        let mut expanded = 0;
        for case in scenes {
            let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
            let avatars: BTreeMap<u8, u32> =
                serde_json::from_value(case["Avatars"].clone()).unwrap();
            let mut body = STANDARD.decode(case["Before"].as_str().unwrap()).unwrap();
            let original_length = body.len();
            let aura_insert = avatars
                .get(&9)
                .filter(|&&item| item > 0 && item < u32::MAX)
                .map(|_| {
                    let name = u32::from_le_bytes(body[147..151].try_into().unwrap()) as usize;
                    151 + name + 6 + 9 * 25 + 20
                });
            if let Some(at) = aura_insert {
                assert_eq!(body[at..at + 4], [0; 4]);
                body.drain(at..at + 4);
            }
            overlay_summary(&row, &avatars, &mut body).unwrap();
            if let Some(at) = aura_insert {
                body.splice(at..at, [0; 4]);
            }
            crate::avatar_inventory::color_scene(&mut body, &row.state().unwrap()).unwrap();
            assert_eq!(
                body,
                STANDARD.decode(case["Colored"].as_str().unwrap()).unwrap(),
                "full dyed summary {}",
                case["Name"]
            );
            expanded += usize::from(body.len() > original_length);
        }
        assert_eq!(expanded, 2);
        println!(
            "NATIVE_CLONE_VISUAL_FD72_DYED_SUMMARY_PASS scenes=12 expanded=2 mysql=false tcp=false"
        );
    }
}
