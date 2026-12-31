//! A103/A142 first ordinary own Airship initialization only.
//! Original #607 run52703245641 actual C4 current owner with first
//! default Fleet.At and Ship.Add(login). No collect/trade/sail/reward,
//! general activity admission or later-day reset.
//! RNG independently sampled from fixed fd72 source membership pools.
#[path = "airship_first_battle.rs"]
pub(crate) mod battle;
#[path = "airship_first_formation.rs"]
pub(crate) mod formation;
#[path = "airship_first_navigation.rs"]
pub(crate) mod navigation;
#[path = "airship_first_rumor.rs"]
pub(crate) mod rumor;
#[path = "airship_first_trade.rs"]
pub(crate) mod trade;

use crate::{
    festival::NativeFestivalCatalog,
    journey::{NativeJourneyCatalog, service_day},
    store::{CharacterRecord, JourneyDocument, StoreError},
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

// Extracted exact AirMap.Pvf.cs 30 original region row,column pairs,
// membership pool for objects 601 and 701..703 only; no actions/map admission.
const REGIONS: [(i32, i32); 30] = [
    (0, 0),
    (0, 1),
    (0, 2),
    (0, 3),
    (0, 4),
    (0, 5),
    (1, 0),
    (1, 3),
    (1, 4),
    (1, 5),
    (2, 0),
    (2, 1),
    (2, 2),
    (2, 3),
    (2, 4),
    (2, 5),
    (3, 0),
    (3, 3),
    (3, 4),
    (3, 5),
    (4, 0),
    (4, 1),
    (4, 4),
    (4, 5),
    (5, 0),
    (5, 1),
    (5, 2),
    (5, 3),
    (5, 4),
    (5, 5),
];
const BOXES: [i32; 85] = [
    1113, 1837, 2233, 2292, 2501, 2543, 3267, 3742, 3772, 3801, 4045, 4121, 4438, 4617, 4698, 4816,
    5122, 5133, 5564, 5567, 5696, 6465, 6834, 7294, 7556, 8148, 8634, 8802, 9312, 9370, 9659, 9806,
    10204, 10369, 10443, 10802, 11320, 11766, 12196, 12365, 12642, 12681, 12694, 13188, 13583,
    13659, 13751, 14102, 14108, 14704, 15114, 15506, 15512, 16037, 16405, 16505, 16522, 17136,
    17146, 17606, 18284, 18389, 18600, 18658, 19072, 19706, 20136, 20738, 21180, 21402, 21742,
    22631, 23277, 23577, 24297, 25223, 26231, 27115, 27832, 28323, 28565, 29062, 29218, 30061,
    30613,
];
const TREASURES: [[i32; 3]; 3] = [
    [24036, 30068, 30796],
    [6054, 10267, 10633],
    [21399, 21817, 25045],
];
// Ordered fixed SideMissions.Pvf.cs event2557 id,goal. No reward metadata.
const TASKS: [(i32, i32); 45] = [
    (1, 1),
    (2, 5),
    (3, 20),
    (4, 30),
    (5, 5),
    (6, 7),
    (7, 6),
    (8, 1),
    (9, 1),
    (10, 1),
    (11, 1),
    (12, 1),
    (13, 5),
    (14, 9),
    (15, 15),
    (16, 22),
    (17, 45000),
    (18, 90000),
    (19, 180000),
    (20, 300000),
    (21, 500000),
    (22, 1),
    (23, 45),
    (24, 95),
    (25, 3),
    (26, 7),
    (27, 12),
    (28, 1),
    (29, 3),
    (30, 6),
    (31, 2),
    (32, 3),
    (33, 6),
    (34, 1),
    (35, 1),
    (36, 1),
    (37, 50),
    (38, 1),
    (39, 3),
    (40, 7),
    (41, 1),
    (42, 1),
    (43, 1),
    (44, 1),
    (45, 1),
];
const PORTS: [i32; 8] = [301, 302, 303, 304, 305, 306, 307, 308];
pub(crate) const AIRSHIP_BODY_LEN: usize = 0x2139;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

fn digest_valid(digest: &str) -> bool {
    digest.len() == 64
        && digest
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Only fixed own login counters and a SQL-side digest of the complete
/// prior own Adventure fact. Never transport the raw Adventure row.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct FleetLoginFact {
    day: i32,
    days: i64,
    digest: String,
}
impl FleetLoginFact {
    pub(crate) fn from_indexed_store(
        day: i32,
        days: i64,
        digest: String,
    ) -> Result<Self, StoreError> {
        if day <= 0 || days < 1 || !digest_valid(&digest) {
            return Err(invalid());
        }
        Ok(Self { day, days, digest })
    }
}

/// Exact private indexed own physical CAS identity, with SQL-side raw
/// world/account digests instead of account/credential/global payload.
#[derive(Clone, PartialEq)]
pub(crate) struct FleetPhysical {
    revision: i64,
    world_digest: String,
    account_digest: String,
    row: CharacterRecord,
    prior: Option<FleetLoginFact>,
}
impl FleetPhysical {
    pub(crate) fn from_indexed_store(
        revision: i64,
        world_digest: String,
        account_digest: String,
        row: CharacterRecord,
        prior: Option<FleetLoginFact>,
    ) -> Result<Self, StoreError> {
        if revision <= 0
            || !digest_valid(&world_digest)
            || !digest_valid(&account_digest)
            || row.id == 0
            || row.account_id.is_empty()
            || row.slot != 0
            || row.level != 1
            || row.job != 2
            || row.state()?.get("grow_type").and_then(Value::as_u64) != Some(1)
        {
            return Err(invalid());
        }
        Ok(Self {
            revision,
            world_digest,
            account_digest,
            row,
            prior,
        })
    }
    pub(crate) fn revision(&self) -> i64 {
        self.revision
    }
    pub(crate) fn world_digest(&self) -> &str {
        &self.world_digest
    }
    pub(crate) fn account_digest(&self) -> &str {
        &self.account_digest
    }
    pub(crate) fn row(&self) -> &CharacterRecord {
        &self.row
    }
}

/// Exact already-existing same-owner Adventure login fact. The active C4
/// bridge captures this before ordinary C4 can create any new login fact.
pub(crate) fn prior_login_fact(snapshot: &FleetPhysical, day: i32) -> Option<&FleetLoginFact> {
    snapshot
        .prior
        .as_ref()
        .filter(|f| f.day == day && day > 0 && f.days >= 1 && digest_valid(&f.digest))
}

pub(crate) struct FirstFleetScope<'a> {
    snapshot: &'a FleetPhysical,
    row: &'a CharacterRecord,
    day: i32,
    market: i32,
    now: i64,
}
impl<'a> FirstFleetScope<'a> {
    /// Only future existing actual authenticated/selected owner and validated
    /// exclusive 2557 profile can make this scope. The source-tested fixture
    /// had a real prior closed ordinary Adventure login. No general visibility.
    pub(crate) fn checked(
        snapshot: &'a FleetPhysical,
        physical: &'a CharacterRecord,
        trusted_now: i64,
        trusted_market_start: Option<i64>,
        actual_current_owner: bool,
        validated_isolated_2557: bool,
    ) -> Result<Option<Self>, StoreError> {
        if !actual_current_owner
            || !validated_isolated_2557
            || snapshot.revision <= 0
            || physical.id == 0
            || physical.account_id.is_empty()
            || snapshot.row() != physical
            || physical.slot != 0
            || physical.level != 1
            || physical.job != 2
            || physical.state()?.get("grow_type").and_then(Value::as_u64) != Some(1)
            || !(1..=253_402_300_799).contains(&trusted_now)
        {
            return Ok(None);
        }
        let day = service_day(trusted_now)?;
        // AirDate03 uses actual validated StartUtc or the original UnixEpoch.
        let start = trusted_market_start.unwrap_or(0);
        if !(0..=253_402_300_799).contains(&start) {
            return Ok(None);
        }
        let market = day
            .checked_sub(service_day(start)?)
            .ok_or_else(invalid)?
            .rem_euclid(49);
        if prior_login_fact(snapshot, day).is_none() {
            return Ok(None);
        }
        Ok(Some(Self {
            snapshot,
            row: physical,
            day,
            market,
            now: trusted_now,
        }))
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Sites {
    boxes: [i32; 10],
    treasures: [i32; 3],
}
impl Sites {
    fn from_fleet(fleet: &Value) -> Option<Self> {
        let read = |key: &str| -> Option<Vec<i32>> {
            fleet
                .get(key)?
                .as_array()?
                .iter()
                .map(|v| i32::try_from(v.as_i64()?).ok())
                .collect()
        };
        let sites = Self {
            boxes: read("BoxSites")?.try_into().ok()?,
            treasures: read("TreasureSites")?.try_into().ok()?,
        };
        if sites.boxes.iter().copied().collect::<BTreeSet<_>>().len() != 10
            || sites.boxes.iter().any(|site| !BOXES.contains(site))
            || sites
                .treasures
                .iter()
                .zip(TREASURES.iter())
                .any(|(site, pool)| !pool.contains(site))
        {
            return None;
        }
        Some(sites)
    }
    /// Actual independent native entropy, unbiased bounded Fisher-Yates,
    /// no caller-chosen seed or selected result. Fail closed on RNG error.
    fn draw() -> Result<Self, StoreError> {
        fn random(bound: usize) -> Result<usize, StoreError> {
            let bound = u64::try_from(bound).map_err(|_| invalid())?;
            if bound == 0 {
                return Err(invalid());
            }
            let threshold = bound.wrapping_neg() % bound;
            loop {
                let mut bytes = [0; 8];
                getrandom::fill(&mut bytes).map_err(|_| StoreError::Unavailable)?;
                let n = u64::from_le_bytes(bytes);
                if n >= threshold {
                    return Ok((n % bound) as usize);
                }
            }
        }
        let mut boxes = BOXES;
        for i in (1..boxes.len()).rev() {
            let j = random(i + 1)?;
            boxes.swap(i, j);
        }
        let mut treasures = [0; 3];
        for (slot, pool) in treasures.iter_mut().zip(TREASURES.iter()) {
            *slot = pool[random(pool.len())?];
        }
        Ok(Self {
            boxes: boxes[..10].try_into().map_err(|_| invalid())?,
            treasures,
        })
    }
}
fn exact_fleet(default: &Value, day: i32, sites: &Sites) -> Value {
    let mut next = default.clone();
    next["Day"] = json!(day);
    next["Version"] = json!(1);
    next["BoxSites"] = json!(sites.boxes);
    next["TreasureSites"] = json!(sites.treasures);
    next
}
fn exact_side(default: &Value, day: i32) -> Value {
    let mut next = default.clone();
    next["Day"] = json!(day);
    next["Revision"] = json!(1);
    next["LastConnect"] = json!(day);
    next["Today"] = json!({"1":1,"7":1});
    next
}
/// Only the original exact A144 same-day claimed Pixel archive plus the
/// independent initial Fleet/Ship fields. No other event/archive is accepted.
fn cross_pixel_prior(raw: &Value, row: &CharacterRecord, now: i64) -> Result<bool, StoreError> {
    let defaults = NativeFestivalCatalog::pinned()?.normalize_account(None)?;
    let Some(owner) = raw
        .get("Festivals")
        .and_then(|v| v.get(&row.account_id))
        .and_then(Value::as_object)
    else {
        return Ok(false);
    };
    if !owner.contains_key("Air2557") || !owner.contains_key("Ship") {
        return Ok(false);
    }
    let mut prior = raw.clone();
    prior["Festivals"][&row.account_id]["Air2557"] = defaults["Air2557"].clone();
    prior["Festivals"][&row.account_id]["Ship"] = defaults["Ship"].clone();
    Ok(crate::pixel_daily_side_claim::exact_claimed_archive(
        &prior, row, now,
    ))
}
fn cross_image(
    raw: &Value,
    row: &CharacterRecord,
    day: i32,
    now: i64,
) -> Result<Option<Image>, StoreError> {
    if service_day(now)? != day || !cross_pixel_prior(raw, row, now)? {
        return Ok(None);
    }
    let defaults = NativeFestivalCatalog::pinned()?.normalize_account(None)?;
    let owner = &raw["Festivals"][&row.account_id];
    let fleet = &owner["Air2557"];
    let side = &owner["Ship"];
    if fleet == &defaults["Air2557"] && side == &defaults["Ship"] {
        return Ok(Some(Image::Fresh {
            document: raw.clone(),
            owner: owner.clone(),
        }));
    }
    let Some(sites) = Sites::from_fleet(fleet) else {
        return Ok(None);
    };
    if fleet == &exact_fleet(&defaults["Air2557"], day, &sites)
        && side == &exact_side(&defaults["Ship"], day)
    {
        Ok(Some(Image::SameDay(sites)))
    } else {
        Ok(None)
    }
}
pub(crate) fn exact_cross_document(row: &CharacterRecord, raw: &Value, day: i32, now: i64) -> bool {
    cross_image(raw, row, day, now).ok().flatten().is_some()
}
pub(crate) fn exact_cross_first_transition(
    row: &CharacterRecord,
    prior: &Value,
    next: &Value,
    day: i32,
    now: i64,
) -> bool {
    if !matches!(
        cross_image(prior, row, day, now),
        Ok(Some(Image::Fresh { .. }))
    ) || !matches!(
        cross_image(next, row, day, now),
        Ok(Some(Image::SameDay(_)))
    ) {
        return false;
    }
    let mut reversed = next.clone();
    for key in ["Air2557", "Ship"] {
        reversed["Festivals"][&row.account_id][key] =
            prior["Festivals"][&row.account_id][key].clone();
    }
    &reversed == prior
}
/// A complete same-day mixed archive is only a selection support read,
/// not a fleet formation, claim or spending witness.
pub(crate) fn exact_cross_first_fleet_archive(
    row: &CharacterRecord,
    raw_owner: &Value,
    normalized: &Value,
    now: i64,
    whole: &Value,
) -> bool {
    raw_owner == normalized
        && whole.get("Festivals").and_then(|v| v.get(&row.account_id)) == Some(raw_owner)
        && service_day(now).ok().is_some_and(|day| {
            matches!(
                cross_image(whole, row, day, now),
                Ok(Some(Image::SameDay(_)))
            )
        })
}
enum Image {
    Fresh { document: Value, owner: Value },
    SameDay(Sites),
}
fn image(
    scope: &FirstFleetScope<'_>,
    saved: &JourneyDocument,
) -> Result<Option<Image>, StoreError> {
    if saved.revision < 0 || (saved.revision == 0) != saved.document.is_none() {
        return Ok(None);
    }
    if let Some(raw) = saved.document.as_ref()
        && let Some(cross) = cross_image(raw, scope.row, scope.day, scope.now)?
    {
        return Ok(Some(cross));
    }
    let default_doc = NativeJourneyCatalog::pinned()?.document(None)?;
    let document = saved
        .document
        .clone()
        .unwrap_or_else(|| default_doc.clone());
    let mut unrelated_doc = document.clone();
    let Some(festivals) = unrelated_doc
        .as_object_mut()
        .and_then(|m| m.insert("Festivals".to_owned(), json!({})))
    else {
        return Ok(None);
    };
    if unrelated_doc != default_doc {
        return Ok(None);
    }
    let Some(owners) = festivals.as_object() else {
        return Ok(None);
    };
    if owners.keys().any(|owner| owner != &scope.row.account_id) {
        return Ok(None);
    }
    let catalog = NativeFestivalCatalog::pinned()?;
    let defaults = catalog.normalize_account(None)?;
    let fleet = defaults.get("Air2557").ok_or_else(invalid)?;
    let side = defaults.get("Ship").ok_or_else(invalid)?;
    let owner = owners
        .get(&scope.row.account_id)
        .cloned()
        .unwrap_or_else(|| defaults.clone());
    let mut unrelated = owner.clone();
    let Some(old_fleet) = unrelated
        .as_object_mut()
        .and_then(|m| m.insert("Air2557".into(), fleet.clone()))
    else {
        return Ok(None);
    };
    let Some(old_side) = unrelated
        .as_object_mut()
        .and_then(|m| m.insert("Ship".into(), side.clone()))
    else {
        return Ok(None);
    };
    catalog.require_supported(&unrelated)?;
    if unrelated != defaults {
        return Ok(None);
    }
    if old_fleet == *fleet && old_side == *side {
        return Ok(Some(Image::Fresh { document, owner }));
    }
    let Some(sites) = Sites::from_fleet(&old_fleet) else {
        return Ok(None);
    };
    if old_fleet == exact_fleet(fleet, scope.day, &sites) && old_side == exact_side(side, scope.day)
    {
        Ok(Some(Image::SameDay(sites)))
    } else {
        Ok(None)
    }
}
fn body(market: i32, sites: &Sites) -> [u8; AIRSHIP_BODY_LEN] {
    fn put(out: &mut [u8], offset: usize, n: i32) {
        out[offset..offset + 4].copy_from_slice(&n.to_le_bytes());
    }
    fn point(out: &mut [u8], offset: usize, key: i32) {
        let (row, col) = REGIONS[(key / 1000 - 1) as usize];
        let cell = key % 1000;
        for (i, n) in [col, row, cell % 35, cell / 35].iter().enumerate() {
            put(out, offset + 4 * i, *n);
        }
    }
    let mut out = [0; AIRSHIP_BODY_LEN];
    for (off, n) in [
        (0, market),
        (4, 1),
        (8, 301),
        (12, 301),
        (0x28, 2),
        (0x2c, 1000),
    ] {
        put(&mut out, off, n);
    }
    point(&mut out, 0x10, 19328);
    for i in 0..5 {
        put(&mut out, 0x44 + 4 * i, -1);
    }
    put(&mut out, 0x58, 205);
    for i in 1..10 {
        put(&mut out, 0x58 + 12 * i, -1);
    }
    for (i, (id, goal)) in TASKS.iter().copied().enumerate() {
        let off = 0x4d0 + 15 * i;
        let count = i32::from(matches!(id, 1 | 7));
        put(&mut out, off, id);
        put(&mut out, off + 4, count);
        out[off + 13] = u8::from(count >= goal);
    }
    for (i, id) in PORTS.iter().copied().enumerate() {
        let off = 0x890 + 6 * i;
        put(&mut out, off, id);
        out[off + 4] = u8::from(id == 301);
    }
    for (i, key) in sites.boxes.iter().copied().enumerate() {
        point(&mut out, 0x2050 + 17 * i, key);
    }
    for (i, key) in sites.treasures.iter().copied().enumerate() {
        let off = 0x20fa + 21 * i;
        point(&mut out, off, key);
        put(&mut out, off + 17, 701 + i as i32);
    }
    out
}
/// Opaque exact first source default fleet + Ship login document only.
/// Future SQL executor rechecks full physical owner/doc, real C4/config/time,
/// commits one document or refuses; do not publish before successful commit.
pub(crate) struct FirstFleetWrite {
    snapshot: FleetPhysical,
    expected: JourneyDocument,
    next: Value,
    cross: Option<(i32, i64)>,
}
pub(crate) struct FirstFleetParts {
    pub(crate) snapshot: FleetPhysical,
    pub(crate) expected: JourneyDocument,
    pub(crate) next: Value,
    pub(crate) cross: Option<(i32, i64)>,
}
impl FirstFleetWrite {
    pub(crate) fn into_parts(self) -> FirstFleetParts {
        FirstFleetParts {
            snapshot: self.snapshot,
            expected: self.expected,
            next: self.next,
            cross: self.cross,
        }
    }
}
pub(crate) struct FirstFleetPlan {
    pub(crate) write: Option<FirstFleetWrite>,
    pub(crate) body: [u8; AIRSHIP_BODY_LEN],
}
/// First fresh generation is allowed only at genuine completed C4, matching
/// actual #607. Later same-day reads return only the already durable sites,
/// never redraw. No claims, acquisition, active fleets, or rollover.
pub(crate) fn plan_first_login(
    scope: &FirstFleetScope<'_>,
    saved: &JourneyDocument,
    actual_completed_c4: bool,
) -> Result<Option<FirstFleetPlan>, StoreError> {
    if !actual_completed_c4 {
        return Ok(None);
    }
    let Some(image) = image(scope, saved)? else {
        return Ok(None);
    };
    let cross = saved
        .document
        .as_ref()
        .is_some_and(|raw| exact_cross_document(scope.row, raw, scope.day, scope.now));
    let (write, sites) = match image {
        Image::SameDay(sites) => (None, sites),
        Image::Fresh {
            mut document,
            mut owner,
        } => {
            let sites = Sites::draw()?;
            owner["Air2557"] =
                exact_fleet(owner.get("Air2557").ok_or_else(invalid)?, scope.day, &sites);
            owner["Ship"] = exact_side(owner.get("Ship").ok_or_else(invalid)?, scope.day);
            document["Festivals"]
                .as_object_mut()
                .ok_or_else(invalid)?
                .insert(scope.row.account_id.clone(), owner);
            (
                Some(FirstFleetWrite {
                    snapshot: scope.snapshot.clone(),
                    expected: saved.clone(),
                    next: document,
                    cross: cross.then_some((scope.day, scope.now)),
                }),
                sites,
            )
        }
    };
    Ok(Some(FirstFleetPlan {
        write,
        body: body(scope.market, &sites),
    }))
}
/// Same actual current owner ready/source-enabled reopen of already durable
/// first fleet only, no write or draw. Missing/default is not a panel.
pub(crate) fn read_existing(
    scope: &FirstFleetScope<'_>,
    saved: &JourneyDocument,
    actual_ready: bool,
) -> Result<Option<[u8; AIRSHIP_BODY_LEN]>, StoreError> {
    if !actual_ready {
        return Ok(None);
    }
    Ok(match image(scope, saved)? {
        Some(Image::SameDay(sites)) => Some(body(scope.market, &sites)),
        _ => None,
    })
}

/// Read-only ordinary selection support clone: accept only the exact whole
/// canonical original first fleet + side-login archive of its own stored
/// day, never derive current activity entry or perform day rollover.
pub(crate) fn exact_first_fleet_archive(
    row: &CharacterRecord,
    raw: &Value,
    normalized: &Value,
    now: i64,
) -> bool {
    if row.id == 0
        || row.account_id.is_empty()
        || row.slot != 0
        || row.level != 1
        || row.job != 2
        || row
            .state()
            .ok()
            .and_then(|state| state.get("grow_type").and_then(Value::as_u64))
            != Some(1)
        || raw != normalized
    {
        return false;
    }
    let Ok(today) = service_day(now) else {
        return false;
    };
    let Some(day) = raw["Air2557"]["Day"]
        .as_i64()
        .and_then(|v| i32::try_from(v).ok())
    else {
        return false;
    };
    if day <= 0 || day > today {
        return false;
    }
    let Ok(catalog) = NativeFestivalCatalog::pinned() else {
        return false;
    };
    let Ok(mut defaults) = catalog.normalize_account(None) else {
        return false;
    };
    if catalog.require_supported(&defaults).is_err() {
        return false;
    }
    let Some(sites) = Sites::from_fleet(&raw["Air2557"]) else {
        return false;
    };
    defaults["Air2557"] = exact_fleet(&defaults["Air2557"], day, &sites);
    defaults["Ship"] = exact_side(&defaults["Ship"], day);
    &defaults == raw
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    const NOW: i64 = 1_798_598_400;
    fn fixture() -> FleetPhysical {
        let day = service_day(NOW).unwrap();
        FleetPhysical::from_indexed_store(
            3,
            "a".repeat(64),
            "b".repeat(64),
            CharacterRecord {
                id: 1,
                account_id: "fixture_owner".into(),
                slot: 0,
                name: "fixture".into(),
                level: 1,
                job: 2,
                state_json: json!({"grow_type":1}).to_string(),
                favorite_slot: 0,
                other: Default::default(),
            },
            Some(FleetLoginFact::from_indexed_store(day, 1, "c".repeat(64)).unwrap()),
        )
        .unwrap()
    }
    fn scope(s: &FleetPhysical) -> FirstFleetScope<'_> {
        FirstFleetScope::checked(s, s.row(), NOW, None, true, true)
            .unwrap()
            .unwrap()
    }
    fn fresh() -> JourneyDocument {
        JourneyDocument {
            revision: 0,
            document: None,
        }
    }
    fn fixed_digest(mut bytes: [u8; AIRSHIP_BODY_LEN]) -> String {
        // Original and native independently draw locations. Only mask
        // market (checked independently) and their 13 coordinate tuples;
        // retain all task/progress/claim/reserved bytes and object IDs.
        bytes[..4].fill(0);
        for i in 0..10 {
            bytes[0x2050 + 17 * i..0x2050 + 17 * i + 16].fill(0);
        }
        for i in 0..3 {
            bytes[0x20fa + 21 * i..0x20fa + 21 * i + 16].fill(0);
        }
        format!("{:x}", Sha256::digest(bytes))
    }
    #[test]
    fn exact_cross_first_fleet_preserves_pixel_claimed_archive() {
        // Detached source shape comparison only, no real role or mail write.
        let s = fixture();
        let ctx = scope(&s);
        let mut book = NativeFestivalCatalog::pinned()
            .unwrap()
            .normalize_account(None)
            .unwrap();
        book["Town601"]["Version"] = json!(1);
        book["Pixel"]["Day"] = json!(ctx.day);
        book["Pixel"]["Revision"] = json!(1);
        book["Pixel"]["LastConnect"] = json!(ctx.day);
        book["Pixel"]["PixelBossMask"] = json!(0);
        book["Pixel"]["Today"] = json!({"0":1,"3":0});
        book["Pixel"]["Total"] = json!({"0":1,"1":1,"2":1,"17":0});
        let mut entered = crate::mailbox::default_document();
        entered["Festivals"][&s.row().account_id] = book;
        let prior = JourneyDocument {
            revision: 1,
            document: Some(entered),
        };
        let acquired = crate::pixel_daily_side_claim::expected_daily_claim(
            &prior,
            s.row(),
            ctx.day,
            NOW,
            NOW,
            &[0x59, 2, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0],
        )
        .unwrap()
        .unwrap();
        let claimed = acquired.document().clone();
        let prior = JourneyDocument {
            revision: 2,
            document: Some(claimed.clone()),
        };
        assert!(read_existing(&ctx, &prior, true).unwrap().is_none());
        let plan = plan_first_login(&ctx, &prior, true).unwrap().unwrap();
        let parts = plan.write.unwrap().into_parts();
        assert_eq!(parts.cross, Some((ctx.day, NOW)));
        assert!(exact_cross_first_transition(
            s.row(),
            &claimed,
            &parts.next,
            ctx.day,
            NOW,
        ));
        assert_eq!(parts.next["Mails"], claimed["Mails"]);
        assert_eq!(parts.next["NextId"], claimed["NextId"]);
        let owner = &parts.next["Festivals"][&s.row().account_id];
        assert!(exact_cross_first_fleet_archive(
            s.row(),
            owner,
            owner,
            NOW,
            &parts.next
        ));
        let retained = JourneyDocument {
            revision: 3,
            document: Some(parts.next.clone()),
        };
        let later = plan_first_login(&ctx, &retained, true).unwrap().unwrap();
        assert!(later.write.is_none());
        assert_eq!(later.body, plan.body);
        for (field, bad) in [("PixelCoins", json!(1001)), ("Revision", json!(3))] {
            let mut malformed = parts.next.clone();
            malformed["Festivals"][&s.row().account_id]["Pixel"][field] = bad;
            assert!(!exact_cross_document(s.row(), &malformed, ctx.day, NOW));
        }
        let mut malformed = parts.next.clone();
        malformed["Mails"][0]["Items"][0]["Count"] = json!(41);
        assert!(!exact_cross_document(s.row(), &malformed, ctx.day, NOW));
        malformed = parts.next.clone();
        malformed["Mails"][0]["ToCharId"] = json!(2);
        assert!(!exact_cross_document(s.row(), &malformed, ctx.day, NOW));
        malformed = parts.next.clone();
        malformed["Festivals"][&s.row().account_id]["Air2557"]["Version"] = json!(2);
        assert!(!exact_cross_document(s.row(), &malformed, ctx.day, NOW));
        malformed = parts.next.clone();
        malformed["Festivals"]["other"] = json!({});
        assert!(!exact_cross_document(s.row(), &malformed, ctx.day, NOW));
        assert!(!exact_cross_document(
            s.row(),
            &parts.next,
            ctx.day + 1,
            NOW + 86400
        ));
    }

    #[test]
    fn genuine_entropy_membership_canonical_first_login_same_day_stable() {
        let s = fixture();
        let ctx = scope(&s);
        assert!(read_existing(&ctx, &fresh(), true).unwrap().is_none());
        assert!(plan_first_login(&ctx, &fresh(), false).unwrap().is_none());
        let first = plan_first_login(&ctx, &fresh(), true).unwrap().unwrap();
        let fixed = first.body;
        let next = first.write.unwrap().into_parts();
        assert!(next.snapshot == s);
        assert_eq!(next.expected, fresh());
        let own = &next.next["Festivals"]["fixture_owner"];
        let sites = Sites::from_fleet(&own["Air2557"]).unwrap();
        let defaults = NativeFestivalCatalog::pinned()
            .unwrap()
            .normalize_account(None)
            .unwrap();
        assert_eq!(
            own["Air2557"],
            exact_fleet(&defaults["Air2557"], ctx.day, &sites)
        );
        assert_eq!(own["Ship"], exact_side(&defaults["Ship"], ctx.day));
        let mut expected = NativeJourneyCatalog::pinned()
            .unwrap()
            .document(None)
            .unwrap();
        let mut own_default = defaults;
        own_default["Air2557"] = own["Air2557"].clone();
        own_default["Ship"] = own["Ship"].clone();
        expected["Festivals"]["fixture_owner"] = own_default;
        assert_eq!(next.next, expected);
        assert_eq!(
            i32::from_le_bytes(fixed[..4].try_into().unwrap()),
            ctx.market
        );
        assert_eq!(
            fixed_digest(fixed),
            "7afcfea0cbee46cc028b5a45ed3807b11193f1cb00c6142520288a61c1310028"
        );
        let saved = JourneyDocument {
            revision: 1,
            document: Some(next.next),
        };
        let duplicate = plan_first_login(&ctx, &saved, true).unwrap().unwrap();
        assert!(duplicate.write.is_none());
        assert_eq!(duplicate.body, fixed);
        assert_eq!(read_existing(&ctx, &saved, true).unwrap(), Some(fixed));
        assert!(read_existing(&ctx, &saved, false).unwrap().is_none());
    }
    #[test]
    fn ordinary_archive_exact_only_and_prior_adventure_fact_not_created_by_scope() {
        let s = fixture();
        let ctx = scope(&s);
        let day = ctx.day;
        let plan = plan_first_login(&ctx, &fresh(), true).unwrap().unwrap();
        let image = plan.write.unwrap().into_parts().next["Festivals"]["fixture_owner"].clone();
        let role = s.row();
        assert!(prior_login_fact(&s, day).is_some());
        assert!(prior_login_fact(&s, day + 1).is_none());
        // Detached digest/counter comparisons only, never construct live proof.
        assert!(FleetLoginFact::from_indexed_store(day, 1, "x".repeat(64)).is_err());
        assert!(FleetLoginFact::from_indexed_store(day, 0, "a".repeat(64)).is_err());
        let mut changed = s.clone();
        changed.world_digest = "d".repeat(64);
        assert!(changed != s);
        changed = s.clone();
        changed.account_digest = "e".repeat(64);
        assert!(changed != s);
        changed = s.clone();
        changed.prior = Some(FleetLoginFact::from_indexed_store(day, 1, "f".repeat(64)).unwrap());
        assert!(prior_login_fact(&changed, day) != prior_login_fact(&s, day));
        assert!(exact_first_fleet_archive(role, &image, &image, NOW));
        assert!(exact_first_fleet_archive(
            role,
            &image,
            &image,
            NOW + 86_400
        ));
        assert!(!exact_first_fleet_archive(
            role,
            &image,
            &image,
            NOW - 86_400
        ));
        let mut mixed = image.clone();
        mixed["Ship"]["Today"] = json!({"1":1,"7":2});
        assert!(!exact_first_fleet_archive(role, &mixed, &mixed, NOW));
        assert!(!exact_first_fleet_archive(role, &image, &mixed, NOW));
        mixed = image.clone();
        mixed["Tree"]["LoginAll"] = json!(1);
        assert!(!exact_first_fleet_archive(role, &mixed, &mixed, NOW));
        let mut absent = s.clone();
        absent.prior = None;
        assert!(prior_login_fact(&absent, day).is_none());
    }

    #[test]
    fn malformed_nondefault_stale_foreign_state_fail_closed() {
        let s = fixture();
        let ctx = scope(&s);
        let next = plan_first_login(&ctx, &fresh(), true)
            .unwrap()
            .unwrap()
            .write
            .unwrap()
            .into_parts()
            .next;
        for (book, field, value) in [
            ("Air2557", "Silver", json!(1200)),
            ("Air2557", "Version", json!(2)),
            ("Air2557", "Day", json!(ctx.day - 1)),
            ("Air2557", "BoxSites", json!(vec![1113; 10])),
            ("Air2557", "TreasureSites", json!([1113, 1837, 2233])),
            ("Air2557", "Using", json!([1])),
            ("Air2557", "Formations", json!(1)),
            ("Air2557", "DailyBoxes", json!([1113])),
            ("Ship", "DailyClaims", json!(2)),
            ("Ship", "Today", json!({"1":1,"7":2})),
            ("Ship", "Revision", json!(2)),
            ("Ship", "LastConnect", json!(ctx.day + 1)),
            ("Ship", "Unknown", json!(1)),
        ] {
            let mut doc = next.clone();
            doc["Festivals"]["fixture_owner"][book][field] = value;
            let saved = JourneyDocument {
                revision: 1,
                document: Some(doc),
            };
            let before = saved.clone();
            assert!(plan_first_login(&ctx, &saved, true).unwrap().is_none());
            assert!(read_existing(&ctx, &saved, true).unwrap().is_none());
            assert_eq!(saved, before);
        }
        let mut foreign = next.clone();
        foreign["Festivals"]["peer"] = json!({});
        let foreign = JourneyDocument {
            revision: 1,
            document: Some(foreign),
        };
        assert!(plan_first_login(&ctx, &foreign, true).unwrap().is_none());
        assert!(read_existing(&ctx, &foreign, true).unwrap().is_none());
        for (owner, profile) in [(false, true), (true, false)] {
            assert!(
                FirstFleetScope::checked(&s, s.row(), NOW, None, owner, profile)
                    .unwrap()
                    .is_none()
            );
        }
        let mut stale = s.clone();
        stale.prior =
            Some(FleetLoginFact::from_indexed_store(ctx.day - 1, 1, "c".repeat(64)).unwrap());
        assert!(
            FirstFleetScope::checked(&stale, stale.row(), NOW, None, true, true)
                .unwrap()
                .is_none()
        );
    }
}
