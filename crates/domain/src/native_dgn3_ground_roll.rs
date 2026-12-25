//! Closed original100 quest3145/DGN3 ordinary ground-roll candidate.
//! Independently observed current combat eligibility and server RNG values
//! are mandatory. No RNG generation, real death, pickup, grants, or writes.
use crate::{
    native_early_story3145::{
        ActorObservation, CurrentRoomObservation, ObservationError, hostile_membership,
    },
    native_shared_materials::SharedMaterialKind,
    native_story::StoryEntry,
};

/// Every field is a descriptive source fact from a trusted host, never a
/// client-controlled switch. Missing facts fail closed. Only the ordinary
/// no-activity/no-bonus source scope is supported.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeDgn3GroundFacts {
    pub entry: Option<StoryEntry>,
    pub job: Option<u8>,
    pub raw_grow: Option<u8>,
    pub character_level: Option<u8>,
    pub difficulty: Option<u8>,
    pub party_members: Option<u8>,
    pub world_rate_percent: Option<u32>,
    pub equipment_rate_percent: Option<u32>,
    pub first_death_observed: Option<bool>,
    pub ordinary_story_drop_enabled: Option<bool>,
    pub settlement_started: Option<bool>,
    pub settlement_published: Option<bool>,
    pub activity_drops_active: Option<bool>,
    pub mod_drops_active: Option<bool>,
    pub special_run_active: Option<bool>,
    pub opal_active: Option<bool>,
    pub growth_contract_active: Option<bool>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeDgn3GroundError {
    SourceFacts,
    InvalidActor(ObservationError),
    UnsupportedActor,
    TooManySamples,
    MissingSample,
    SampleOutOfRange,
    UnusedSample,
    InvalidSourcePool,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeDgn3GroundKind {
    Gold,
    OrdinaryStack,
    Equipment,
    StoryMaterial,
    StoryBook,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeDgn3GroundDrop {
    item: u32,
    count: u32,
    kind: NativeDgn3GroundKind,
}
impl NativeDgn3GroundDrop {
    pub fn item(self) -> u32 {
        self.item
    }
    pub fn count(self) -> u32 {
        self.count
    }
    pub fn kind(self) -> NativeDgn3GroundKind {
        self.kind
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeDgn3GroundRollCandidate {
    current: CurrentRoomObservation,
    source: ActorObservation,
    facts: NativeDgn3GroundFacts,
    drops: Vec<NativeDgn3GroundDrop>,
    consumed_samples: usize,
}
impl NativeDgn3GroundRollCandidate {
    pub fn current(&self) -> CurrentRoomObservation {
        self.current
    }
    pub fn source(&self) -> ActorObservation {
        self.source
    }
    pub fn facts(&self) -> NativeDgn3GroundFacts {
        self.facts
    }
    pub fn drops(&self) -> &[NativeDgn3GroundDrop] {
        &self.drops
    }
    pub fn consumed_samples(&self) -> usize {
        self.consumed_samples
    }
}
/// Original all conditional draws total at most sixteen for this route.
/// Tape samples are zero-based values of the independently trusted random
/// source, not raw client inputs or chosen reward IDs.
const MAX_SAMPLES: usize = 16;
struct Tape<'a> {
    samples: &'a [u64],
    at: usize,
}
impl Tape<'_> {
    fn draw(&mut self, exclusive: u64) -> Result<u64, NativeDgn3GroundError> {
        let value = *self
            .samples
            .get(self.at)
            .ok_or(NativeDgn3GroundError::MissingSample)?;
        if exclusive == 0 || value >= exclusive {
            return Err(NativeDgn3GroundError::SampleOutOfRange);
        }
        self.at += 1;
        Ok(value)
    }
    fn hit(&mut self, exclusive: u64, threshold: u64) -> Result<bool, NativeDgn3GroundError> {
        Ok(self.draw(exclusive)? < threshold)
    }
    fn rarity(&mut self) -> Result<u8, NativeDgn3GroundError> {
        // Original Next(1,1000001) and cumulative source caps.
        let value = self.draw(1_000_000)? + 1;
        Ok(if value <= 700000 {
            0
        } else if value <= 964900 {
            1
        } else if value <= 990000 {
            2
        } else {
            3
        })
    }
}
fn add(
    drops: &mut Vec<NativeDgn3GroundDrop>,
    item: u32,
    count: u32,
    kind: NativeDgn3GroundKind,
) -> Result<(), NativeDgn3GroundError> {
    // No shared crystal/soul slot can be fabricated by this source.
    if count == 0
        || SharedMaterialKind::from_item(item).is_some()
        || ((item == 0) != (kind == NativeDgn3GroundKind::Gold))
    {
        return Err(NativeDgn3GroundError::InvalidSourcePool);
    }
    drops.push(NativeDgn3GroundDrop { item, count, kind });
    Ok(())
}
const STACK3: &[(u32, u64)] = &[(6002, 900), (6003, 1000), (6004, 800), (80006, 1000)];
const STACK5: &[(u32, u64)] = &[(6002, 900), (6004, 800)];
const WORLD: &[(u32, u64)] = &[
    (3030, 850),
    (3028, 830),
    (3027, 830),
    (3142, 830),
    (3151, 830),
    (3156, 830),
];

fn weighted(
    tape: &mut Tape<'_>,
    rows: impl Iterator<Item = (u32, u64)> + Clone,
) -> Result<Option<u32>, NativeDgn3GroundError> {
    let total = rows.clone().map(|(_, w)| w).sum::<u64>();
    if total == 0 {
        return Ok(None);
    }
    let mut roll = tape.draw(total)?;
    for (item, weight) in rows {
        if roll < weight {
            return Ok(Some(item));
        }
        roll -= weight;
    }
    Err(NativeDgn3GroundError::InvalidSourcePool)
}
fn stack(tape: &mut Tape<'_>, level: u8) -> Result<u32, NativeDgn3GroundError> {
    // The reachable rarity0 pool always exists; other rarity rolls have
    // no matching entry and use this same original fallback.
    tape.rarity()?;
    let rows = if level == 3 { STACK3 } else { STACK5 };
    weighted(tape, rows.iter().copied())?.ok_or(NativeDgn3GroundError::InvalidSourcePool)
}
fn gear(tape: &mut Tape<'_>, level: u8) -> Result<Option<u32>, NativeDgn3GroundError> {
    let rarity = tape.rarity()?;
    let min = if level == 3 { 1 } else { 2 };
    let end = if level == 3 { 6 } else { 8 };
    weighted(
        tape,
        GEAR.iter()
            .filter(|g| g.1 >= min && g.1 < end && g.2 == rarity)
            .map(|g| (g.0, u64::from(g.3))),
    )
}

/// Source-proven normal difficulty, one-member, original grade0/3
/// placement, level3/5 actor, low-level canonical job9 branch0 role.
/// Prospective loot only; a storage/host owner must apply complete
/// combat effects including durability and quests exactly once.
pub fn plan_native_dgn3_ground_roll(
    current: CurrentRoomObservation,
    observed: ActorObservation,
    facts: NativeDgn3GroundFacts,
    samples: &[u64],
) -> Result<NativeDgn3GroundRollCandidate, NativeDgn3GroundError> {
    use NativeDgn3GroundError as E;
    if facts.entry != Some(current.entry)
        || facts.job != Some(9)
        || facts.raw_grow != Some(0)
        || !matches!(facts.character_level, Some(2..=6))
        || facts.difficulty != Some(0)
        || facts.party_members != Some(1)
        || facts.world_rate_percent != Some(100)
        || facts.equipment_rate_percent != Some(100)
        || facts.first_death_observed != Some(true)
        || facts.ordinary_story_drop_enabled != Some(true)
        || [
            facts.settlement_started,
            facts.settlement_published,
            facts.activity_drops_active,
            facts.mod_drops_active,
            facts.special_run_active,
            facts.opal_active,
            facts.growth_contract_active,
        ]
        .iter()
        .any(|v| *v != Some(false))
    {
        return Err(E::SourceFacts);
    }
    let actor = hostile_membership(current, observed).map_err(E::InvalidActor)?;
    if !matches!(actor.level, 3 | 5)
        || actor.boss != (actor.placement == 429 && actor.template == 107000903)
        || (!actor.boss && !matches!(actor.template, 1 | 2 | 11))
    {
        return Err(E::UnsupportedActor);
    }
    if samples.len() > MAX_SAMPLES {
        return Err(E::TooManySamples);
    }
    let mut tape = Tape { samples, at: 0 };
    let mut drops = Vec::new();
    // Exact floor rates from source rate row 1..15, ordinary normal
    // difficulty, solo, grade 0 or 3 and confirmed unmodified GM rates.
    let (gold_rate, stack_rate, gear_rate) = if actor.boss {
        (6507, 240, 4200)
    } else {
        (986, 60, 50)
    };
    if tape.hit(10000, gold_rate)? {
        let base = if actor.level == 3 { 31 } else { 44 };
        let percent = 87 + tape.draw(27)? as u32;
        add(
            &mut drops,
            0,
            (base * percent / 100).max(1),
            NativeDgn3GroundKind::Gold,
        )?;
    }
    if tape.hit(10000, stack_rate)? {
        let item = stack(&mut tape, actor.level)?;
        add(&mut drops, item, 1, NativeDgn3GroundKind::OrdinaryStack)?;
    }
    let rolled_gear = if tape.hit(10000, gear_rate)? {
        gear(&mut tape, actor.level)?
    } else {
        None
    };
    if let Some(item) = rolled_gear {
        add(&mut drops, item, 1, NativeDgn3GroundKind::Equipment)?;
    }
    // Source world rolls are separate and in this exact row order.
    for &(item, rate) in WORLD {
        if tape.hit(10000, rate)? {
            add(&mut drops, item, 1, NativeDgn3GroundKind::StoryMaterial)?;
        }
    }
    // Source monster list only has the ordinary DGN3 boss in the
    // book catalog; one equally weighted volume, no other independent list.
    if actor.boss && tape.hit(1_000_000, 2300)? {
        let volume = (tape.draw(100000)? / 12500) as u32;
        add(
            &mut drops,
            10149045 + volume,
            1,
            NativeDgn3GroundKind::StoryBook,
        )?;
    }
    if tape.at != samples.len() {
        return Err(E::UnusedSample);
    }
    Ok(NativeDgn3GroundRollCandidate {
        current,
        source: observed,
        facts,
        drops,
        consumed_samples: tape.at,
    })
}

// Only reachable numeric grade/rarity/weight facts, original weighted
// iteration order. Source story-drops.json.gz blob064890c9, filtered
// grade1..7 rarity0/1. No full resource, textures, text or other assets.
const GEAR: &[(u32, u8, u8, u16)] = &[
    (401000103, 3, 0, 375),
    (401000104, 5, 0, 375),
    (401000105, 5, 1, 375),
    (401020094, 3, 0, 375),
    (401020095, 5, 0, 375),
    (401020096, 5, 1, 375),
    (401040092, 3, 0, 375),
    (401040093, 5, 0, 375),
    (401040094, 5, 1, 375),
    (402000090, 3, 0, 375),
    (402000091, 5, 0, 375),
    (402000092, 5, 1, 375),
    (402010091, 3, 0, 375),
    (402010092, 5, 0, 375),
    (402010093, 5, 1, 375),
    (402020091, 3, 0, 375),
    (402020092, 5, 0, 375),
    (402020093, 5, 1, 375),
    (402030088, 3, 0, 375),
    (402030089, 5, 0, 375),
    (402030090, 5, 1, 375),
    (404000090, 5, 0, 375),
    (404000091, 5, 1, 375),
    (404010090, 3, 0, 375),
    (404020086, 3, 0, 375),
    (404020087, 5, 0, 375),
    (404020088, 5, 1, 375),
    (404030090, 3, 0, 375),
    (404030091, 5, 0, 375),
    (404030092, 5, 1, 375),
    (404040088, 3, 0, 375),
    (404040089, 5, 0, 375),
    (404040090, 5, 1, 375),
    (406000083, 3, 0, 375),
    (406000084, 5, 0, 375),
    (406000085, 5, 1, 375),
    (406010081, 3, 0, 375),
    (406010082, 5, 0, 375),
    (406010083, 5, 1, 375),
    (406030092, 3, 0, 375),
    (406030093, 5, 0, 375),
    (406030094, 5, 1, 375),
    (408010086, 3, 0, 375),
    (408010087, 5, 0, 375),
    (408010088, 5, 1, 375),
    (408020082, 3, 0, 375),
    (408020083, 5, 0, 375),
    (408020084, 5, 1, 375),
    (408030086, 3, 0, 375),
    (408030087, 5, 0, 375),
    (408030088, 5, 1, 375),
    (408040087, 3, 0, 375),
    (408040088, 5, 0, 375),
    (408040089, 5, 1, 375),
    (409010086, 3, 0, 375),
    (409010087, 5, 0, 375),
    (409010088, 5, 1, 375),
    (409030060, 3, 0, 375),
    (409030061, 5, 0, 375),
    (409030062, 5, 1, 375),
    (409040103, 3, 0, 375),
    (409040104, 5, 0, 375),
    (409040105, 5, 1, 375),
    (414010091, 3, 0, 375),
    (414010092, 5, 0, 375),
    (414010093, 5, 1, 375),
    (414020075, 3, 0, 375),
    (414020076, 5, 0, 375),
    (414020077, 5, 1, 375),
    (414030065, 3, 0, 375),
    (414030066, 5, 0, 375),
    (414030067, 5, 1, 375),
    (416010054, 3, 0, 375),
    (416010055, 5, 0, 375),
    (416010056, 5, 1, 375),
    (416020054, 3, 0, 375),
    (416020055, 5, 0, 375),
    (416020056, 5, 1, 375),
    (416030054, 3, 0, 375),
    (416030055, 5, 0, 375),
    (416030056, 5, 1, 375),
    (400070174, 1, 0, 625),
    (400120169, 1, 0, 625),
    (400220168, 1, 0, 625),
    (400270172, 1, 0, 625),
    (400170168, 1, 0, 625),
    (400050187, 1, 0, 625),
    (400100179, 1, 0, 625),
    (400150176, 1, 0, 625),
    (400200176, 1, 0, 625),
    (400250182, 1, 0, 625),
    (400080184, 1, 0, 625),
    (400130181, 1, 0, 625),
    (400180181, 1, 0, 625),
    (400230179, 1, 0, 625),
    (400280186, 1, 0, 625),
    (400090160, 1, 0, 625),
    (400140158, 1, 0, 625),
    (400190158, 1, 0, 625),
    (400240158, 1, 0, 625),
    (400290164, 1, 0, 625),
    (400050188, 3, 0, 625),
    (400100180, 3, 0, 625),
    (400150177, 3, 0, 625),
    (400200177, 3, 0, 625),
    (400250183, 3, 0, 625),
    (400070175, 3, 0, 625),
    (400120170, 3, 0, 625),
    (400220169, 3, 0, 625),
    (400270173, 3, 0, 625),
    (400170169, 3, 0, 625),
    (400080185, 3, 0, 625),
    (400130182, 3, 0, 625),
    (400180182, 3, 0, 625),
    (400230180, 3, 0, 625),
    (400280187, 3, 0, 625),
    (400090161, 3, 0, 625),
    (400140159, 3, 0, 625),
    (400190159, 3, 0, 625),
    (400240159, 3, 0, 625),
    (400290165, 3, 0, 625),
    (400050189, 5, 0, 625),
    (400100181, 5, 0, 625),
    (400150178, 5, 0, 625),
    (400200178, 5, 0, 625),
    (400250184, 5, 0, 625),
    (400070176, 5, 0, 625),
    (400120171, 5, 0, 625),
    (400220170, 5, 0, 625),
    (400270174, 5, 0, 625),
    (400170170, 5, 0, 625),
    (400080186, 5, 0, 625),
    (400130183, 5, 0, 625),
    (400180183, 5, 0, 625),
    (400230181, 5, 0, 625),
    (400280188, 5, 0, 625),
    (400090162, 5, 0, 625),
    (400140160, 5, 0, 625),
    (400190160, 5, 0, 625),
    (400240160, 5, 0, 625),
    (400290166, 5, 0, 625),
    (400050190, 5, 1, 625),
    (400100182, 5, 1, 625),
    (400150179, 5, 1, 625),
    (400200179, 5, 1, 625),
    (400250185, 5, 1, 625),
    (400070177, 5, 1, 625),
    (400120172, 5, 1, 625),
    (400170171, 5, 1, 625),
    (400220171, 5, 1, 625),
    (400270175, 5, 1, 625),
    (400080187, 5, 1, 625),
    (400130184, 5, 1, 625),
    (400180184, 5, 1, 625),
    (400230182, 5, 1, 625),
    (400280189, 5, 1, 625),
    (400090163, 5, 1, 625),
    (400140161, 5, 1, 625),
    (400190161, 5, 1, 625),
    (400240161, 5, 1, 625),
    (400290167, 5, 1, 625),
    (10400, 1, 0, 625),
    (10402, 5, 0, 625),
    (12400, 1, 0, 625),
    (12402, 5, 0, 625),
    (14400, 1, 0, 625),
    (14402, 5, 0, 625),
    (16400, 1, 0, 625),
    (16402, 5, 0, 625),
    (18400, 1, 0, 625),
    (18402, 5, 0, 625),
    (31302, 5, 0, 375),
    (35003, 5, 0, 375),
    (37004, 5, 0, 375),
    (116000001, 3, 0, 375),
    (116000002, 5, 0, 375),
    (116000004, 5, 1, 375),
    (29904, 5, 0, 375),
    (33602, 5, 0, 375),
    (10403, 5, 1, 625),
    (12403, 5, 1, 625),
    (14403, 5, 1, 625),
    (16403, 5, 1, 625),
    (18403, 5, 1, 625),
    (29902, 5, 1, 375),
    (35004, 5, 1, 375),
    (37005, 5, 1, 375),
    (33603, 5, 1, 375),
    (27800, 5, 0, 375),
    (27602, 5, 1, 375),
    (106040107, 5, 1, 375),
    (106040108, 5, 0, 375),
    (31303, 5, 1, 375),
    (106040039, 3, 0, 375),
    (10401, 3, 0, 625),
    (12401, 3, 0, 625),
    (14401, 3, 0, 625),
    (16401, 3, 0, 625),
    (18401, 3, 0, 625),
    (29901, 3, 0, 375),
    (31002, 3, 0, 375),
    (35002, 3, 0, 375),
    (37003, 3, 0, 375),
    (27601, 3, 0, 375),
    (33601, 3, 0, 375),
    (114000002, 3, 0, 375),
    (114000003, 5, 0, 375),
    (114000020, 5, 1, 375),
    (27302, 5, 1, 375),
    (27301, 3, 0, 375),
    (101030476, 5, 0, 375),
    (20002, 5, 1, 625),
    (22002, 5, 1, 625),
    (24002, 5, 1, 625),
    (20001, 5, 0, 625),
    (22001, 5, 0, 625),
    (24001, 5, 0, 625),
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_filtered_source_pool_totals_and_every_weighted_boundary() {
        let pairs = [
            (3u8, 0u8, 152usize, 76500u64),
            (3, 1, 65, 31375),
            (5, 0, 127, 60875),
            (5, 1, 65, 31375),
        ];
        assert_eq!(GEAR.len(), 217);
        let mut ids = std::collections::BTreeSet::new();
        for &(id, _, _, weight) in GEAR {
            assert!(ids.insert(id));
            assert!(SharedMaterialKind::from_item(id).is_none());
            assert!(matches!(weight, 375 | 625));
        }
        for (level, rarity, count, total) in pairs {
            let min = if level == 3 { 1 } else { 2 };
            let end = if level == 3 { 6 } else { 8 };
            let rows = GEAR
                .iter()
                .filter(|g| g.1 >= min && g.1 < end && g.2 == rarity)
                .map(|g| (g.0, u64::from(g.3)));
            assert_eq!(rows.clone().count(), count);
            assert_eq!(rows.clone().map(|x| x.1).sum::<u64>(), total);
            let mut prefix = 0;
            for (id, weight) in rows.clone() {
                for sample in [prefix, prefix + weight - 1] {
                    let a = [sample];
                    let mut tape = Tape { samples: &a, at: 0 };
                    assert_eq!(weighted(&mut tape, rows.clone()).unwrap(), Some(id));
                    assert_eq!(tape.at, 1);
                }
                prefix += weight;
            }
            assert_eq!(prefix, total);
        }
    }
}
