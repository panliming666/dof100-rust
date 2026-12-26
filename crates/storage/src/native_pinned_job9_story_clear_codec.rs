//! Original ordinary DGN3 clear: one current XP/asset value and an
//! immutable prior ready history. Pure observation only; not a receipt,
//! reward grant, actual account write, live round restore or packet.
use crate::{
    native_birth_codec::crc32,
    native_current_role_assets_codec::NativeCurrentRoleAssetsCodec,
    native_pinned_job9_story_combat_codec::{
        MAX_NATIVE_PINNED_JOB9_STORY_COMBAT_BYTES, NativePinnedJob9StoryCombatCodec,
        ValidatedNativePinnedJob9StoryCombat,
    },
};
use dof100_domain::{
    native_current_role_assets::{NativeCurrentAssetObservation, NativeCurrentRoleAssets},
    native_dgn3_xp::{NativeDgn3ClearXpFacts, NativeDgn3RoleXpFacts, observe_native_dgn3_clear_xp},
    native_early_story3145::{
        ActorObservation, CurrentRoomObservation, DUNGEON, MAZE, QUEST, TARGET_MAP,
    },
    native_early_story3145_terminal::{
        QuestLedger, RoleVersion, SettlementCandidate, TerminalObservation, plan_c46,
    },
    native_entry_state::NativeEntryRoleState,
    native_initial_career::InitialSkill,
    native_level_progression::OriginalLevelXp,
    native_pinned_roster::NativePinnedRosterMember,
    native_story::{RoomPhase, StoryEntry},
};
use std::num::NonZeroU64;
const MAGIC: &[u8; 4] = b"NPD3";
pub const MAX_NATIVE_PINNED_JOB9_STORY_CLEAR_BYTES: usize =
    MAX_NATIVE_PINNED_JOB9_STORY_COMBAT_BYTES + 8192;
// Actual source order, pinned C# ea113d380424...: dungeon-rewards.json
// c00ab020, card-reward-items.json 423535a1, wear-sale.json.gz 92734eb0.
// DungeonRewards.Card source 2b0835a2 + EquipmentMetadata 8e7b6bd0;
// closed no active rules, named ordinary gear, rarity 0..2, level<=5,
// original exclusions, highest level5 and level>=0. Only necessary IDs.
pub const ORIGINAL_LV5_ORDINARY_CARD_IDS: &[u32; 414] = &[
    10104, 10480, 10877, 11277, 12102, 12480, 12877, 13277, 20094, 22093, 24055, 24091, 24095,
    24151, 29083, 100330479, 100330480, 100330481, 100330482, 100330483, 100330484, 100330485,
    33073, 29004, 29303, 29602, 35303, 35903, 36203, 10003, 12003, 14003, 16003, 18003, 10050,
    10563, 10967, 11348, 11704, 12191, 12560, 12961, 13346, 13703, 14175, 14550, 14957, 15338,
    15701, 16166, 16549, 16949, 17332, 17695, 18113, 18174, 18558, 18958, 19338, 19704, 29102,
    29149, 29394, 29743, 30040, 30307, 31102, 31145, 31300, 31438, 31735, 31900, 32032, 32341,
    33106, 33300, 33410, 33661, 33680, 33706, 33901, 34005, 34287, 35061, 35105, 35356, 35397,
    35994, 36300, 37001, 37098, 37389, 37690, 2680024, 100260012, 106040040, 106040042, 106040044,
    116000147, 10001, 10801, 11201, 12001, 12801, 13201, 14001, 15201, 16001, 16801, 17201, 18001,
    18046, 18446, 18801, 18845, 19201, 19245, 29002, 29003, 29300, 29301, 29600, 29601, 31301,
    31601, 31901, 32200, 33000, 33001, 33301, 33902, 35301, 35901, 36201, 37301, 37601, 10580,
    29001, 29302, 29900, 33600, 35001, 35300, 35302, 35900, 35902, 36200, 36202, 37002, 10000,
    10800, 11200, 12000, 12800, 13200, 14000, 15200, 16000, 16800, 17200, 18000, 18800, 19200,
    31001, 31600, 37300, 37600, 10002, 12002, 14002, 16002, 18002, 10802, 12802, 16802, 18802,
    11202, 13202, 15202, 17202, 19202, 31902, 37302, 37602, 27746, 27999, 28039, 28312, 27600,
    104010229, 102040219, 104000251, 108000197, 109000202, 101010437, 106020185, 27901, 27902,
    27597, 27119, 27146, 27000, 27001, 114000000, 114000001, 27850, 29000, 31000, 33679, 37000,
    27900, 27118, 35700, 35601, 35600, 35602, 35000, 14801, 14800, 14802, 27300, 101030474,
    101030475, 100060814, 100110781, 100160715, 100210740, 100260762, 401000102, 401000103,
    401000104, 401020093, 401020094, 401020095, 401040091, 401040092, 401040093, 402000089,
    402000090, 402000091, 402010090, 402010091, 402010092, 402020090, 402020091, 402020092,
    402030087, 402030088, 402030089, 404000089, 404000090, 404010090, 404020085, 404020086,
    404020087, 404030089, 404030090, 404030091, 404040087, 404040088, 404040089, 406000082,
    406000083, 406000084, 406010080, 406010081, 406010082, 406030091, 406030092, 406030093,
    408010085, 408010086, 408010087, 408020081, 408020082, 408020083, 408030085, 408030086,
    408030087, 408040086, 408040087, 408040088, 409010085, 409010086, 409010087, 409030059,
    409030060, 409030061, 409040102, 409040103, 409040104, 414010090, 414010091, 414010092,
    414020074, 414020075, 414020076, 414030064, 414030065, 414030066, 416010053, 416010054,
    416010055, 416020053, 416020054, 416020055, 416030053, 416030054, 416030055, 400070174,
    400120169, 400220168, 400270172, 400170168, 400050187, 400100179, 400150176, 400200176,
    400250182, 400080184, 400130181, 400180181, 400230179, 400280186, 400090160, 400140158,
    400190158, 400240158, 400290164, 400050188, 400100180, 400150177, 400200177, 400250183,
    400070175, 400120170, 400220169, 400270173, 400170169, 400080185, 400130182, 400180182,
    400230180, 400280187, 400090161, 400140159, 400190159, 400240159, 400290165, 400050189,
    400100181, 400150178, 400200178, 400250184, 400070176, 400120171, 400220170, 400270174,
    400170170, 400080186, 400130183, 400180183, 400230181, 400280188, 400090162, 400140160,
    400190160, 400240160, 400290166, 10400, 10402, 12400, 12402, 14400, 14402, 16400, 16402, 18400,
    18402, 31302, 35003, 37004, 116000001, 116000002, 116000011, 29904, 33602, 27800, 106040108,
    106040039, 10401, 12401, 14401, 16401, 18401, 29901, 31002, 35002, 37003, 27601, 33601,
    114000002, 114000003, 104010559, 106040493, 102040571, 106020596, 108000525, 109000493,
    101010912, 101030782, 114000248, 27301, 101030476,
];
/// Explicit actual frozen source observation supplied by an independent
/// same-run owner. The sample's actual RNG indices are not asserted here.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedOrdinaryFrozenRound {
    pub entry: StoryEntry,
    pub entered_utc_ticks: NonZeroU64,
    pub role: RoleVersion,
    pub pre_level: u8,
    pub observed_free_item: u32,
    pub observed_paid_item: u32,
    pub observed_gold: u32,
    pub frozen_round_confirmed: Option<bool>,
    pub ordinary_solo_confirmed: Option<bool>,
    pub inactive_mod_rules: Option<bool>,
    pub ordinary_paid_card_enabled: Option<bool>,
}
/// Additional exact closed source conditions not supplied by EXP planner.
/// These are descriptive observations, never account/commit authorization.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedOrdinaryClearEffects {
    pub complete_account_unchanged_candidate: Option<bool>,
    pub quest_title_or_pet_side_effects_possible: Option<bool>,
    pub activity_or_recommended_side_effects_possible: Option<bool>,
    pub adventure_refresh_due: Option<bool>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedOrdinaryStoryClear {
    pub terminal: TerminalObservation,
    pub facts: NativeDgn3ClearXpFacts,
    pub effects: ObservedOrdinaryClearEffects,
    pub round: ObservedOrdinaryFrozenRound,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativePendingOrdinaryFreeCard {
    pub entered_utc_ticks: NonZeroU64,
    pub item: u32,
    pub gold: u32,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativePinnedJob9StoryClearError {
    InvalidPayload,
    WrongScope,
    UnsupportedClear,
    UnknownEffects,
    InvalidCard,
    Prior,
    Assets,
    Overflow,
}
type E = NativePinnedJob9StoryClearError;
/// The earlier NPD2 bytes are historical only. Current NCA1 and XP are
/// the only current values; no paid card or active round is restored.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidatedNativePinnedJob9StoryClear {
    prior: ValidatedNativePinnedJob9StoryCombat,
    prior_bytes: Vec<u8>,
    progression: OriginalLevelXp,
    assets: NativeCurrentRoleAssets,
    pending: NativePendingOrdinaryFreeCard,
}
impl ValidatedNativePinnedJob9StoryClear {
    pub fn prior_ready_witness(&self) -> &ValidatedNativePinnedJob9StoryCombat {
        &self.prior
    }
    pub fn identity(&self) -> &NativePinnedRosterMember {
        self.prior.identity()
    }
    pub fn revision(&self) -> u64 {
        self.assets.scope().role_revision
    }
    pub fn live_progression(&self) -> OriginalLevelXp {
        self.progression
    }
    pub fn live_assets(&self) -> &NativeCurrentRoleAssets {
        &self.assets
    }
    pub fn current_skills(&self) -> &[InitialSkill] {
        self.prior.current_skills()
    }
    pub fn current_skill_paid_sp(&self) -> u16 {
        self.prior.current_skill_paid_sp()
    }
    pub fn raw_accepted_quests(&self) -> &[u32] {
        self.prior.raw_accepted_quests()
    }
    pub fn raw_completed_quests(&self) -> &[u32] {
        self.prior.raw_completed_quests()
    }
    pub fn quest_ready(&self) -> bool {
        self.prior.quest_ready()
    }
    pub fn story_clear_entry(&self) -> NonZeroU64 {
        self.pending.entered_utc_ticks
    }
    pub fn pending_free_card(&self) -> NativePendingOrdinaryFreeCard {
        self.pending
    }
}
/// Paid candidate exists only in this original observed frozen live round;
/// the canonical role never stores it and decode cannot recover one.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedNativePinnedJob9StoryClear {
    payload: ValidatedNativePinnedJob9StoryClear,
    bytes: Vec<u8>,
    frozen_round: ObservedOrdinaryFrozenRound,
}
impl PreparedNativePinnedJob9StoryClear {
    pub fn payload(&self) -> &ValidatedNativePinnedJob9StoryClear {
        &self.payload
    }
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
    pub fn observed_frozen_round(&self) -> ObservedOrdinaryFrozenRound {
        self.frozen_round
    }
}
pub struct NativePinnedJob9StoryClearCodec {
    generation: NonZeroU64,
    prior: NativePinnedJob9StoryCombatCodec,
    assets: NativeCurrentRoleAssetsCodec,
}
fn valid_pending(p: NativePendingOrdinaryFreeCard) -> bool {
    ORIGINAL_LV5_ORDINARY_CARD_IDS.contains(&p.item) && (850..=1150).contains(&p.gold)
}
fn closed_clear_facts(prior: &ValidatedNativePinnedJob9StoryCombat) -> NativeDgn3ClearXpFacts {
    NativeDgn3ClearXpFacts {
        role: NativeDgn3RoleXpFacts {
            entry: Some(prior.terminal_source_observation().visit().entry),
            job: Some(9),
            raw_grow: Some(0),
            progression: Some(prior.live_progression()),
            difficulty: Some(0),
            opal_active: Some(false),
        },
        settlement_started: Some(true),
        settlement_published: Some(false),
        story_end_confirmed: Some(true),
        adventure_level: Some(1),
        reward_grade: Some(true),
        black_diamond: Some(false),
        summer_clear_elixir: Some(false),
        assault_potion_active: Some(false),
        joann_bonus: Some(false),
    }
}
fn clear_projection(
    prior: &ValidatedNativePinnedJob9StoryCombat,
    facts: NativeDgn3ClearXpFacts,
) -> Result<OriginalLevelXp, E> {
    if !prior.complete_observation()
        || !prior.quest_ready()
        || prior.live_progression().level() != 5
        || prior.live_progression().total_exp() != 6604
        || prior.raw_accepted_quests() != [3145]
        || !prior.raw_completed_quests().is_empty()
        || prior.current_skill_paid_sp() != 0
        || prior.current_skills().len() != 22
        || facts != closed_clear_facts(prior)
    {
        return Err(E::UnsupportedClear);
    }
    let visit = prior.terminal_source_observation().visit();
    let room = CurrentRoomObservation {
        entry: visit.entry,
        quest: QUEST,
        dungeon: DUNGEON,
        maze: MAZE,
        map: visit.map,
        phase: RoomPhase::Loaded,
        selected: true,
        ordinary_story: true,
        active_eligible_quest: true,
        completed_quest: false,
    };
    let clear = observe_native_dgn3_clear_xp(
        room,
        ActorObservation {
            entry: visit.entry,
            map: TARGET_MAP,
            placement: 429,
            template: 107000903,
        },
        facts,
    )
    .map_err(|_| E::UnsupportedClear)?;
    let plan = prior
        .live_progression()
        .plan_verified_amount(u64::from(clear.after_known_modifiers_exp));
    if plan.applied_character_exp != 1368
        || plan.after.total_exp() != 7972
        || plan.after.level() != 5
    {
        return Err(E::UnsupportedClear);
    }
    Ok(plan.after)
}
fn next_assets(prior: &ValidatedNativePinnedJob9StoryCombat) -> Result<NativeCurrentRoleAssets, E> {
    let before = prior.live_assets();
    let mut scope = before.scope();
    scope.role_revision = scope.role_revision.checked_add(1).ok_or(E::Overflow)?;
    if !before.all_closed_fields_known()
        || before.gold() != 0
        || !before.stacks().is_empty()
        || before.gear().len() != 6
    {
        return Err(E::Assets);
    }
    NativeCurrentRoleAssets::from_observation(&NativeCurrentAssetObservation {
        scope,
        complete_main_and_worn: true,
        complete_position_locks: true,
        gold: Some(u64::from(before.gold())),
        bag_expansion: before.bag_expansion(),
        next_instance: before.next_instance(),
        stacks: before.stacks(),
        gear: before.gear(),
        locks: before.locks(),
    })
    .map_err(|_| E::Assets)
}
struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}
impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], E> {
        let end = self.at.checked_add(n).ok_or(E::Overflow)?;
        let v = self.bytes.get(self.at..end).ok_or(E::InvalidPayload)?;
        self.at = end;
        Ok(v)
    }
    fn u8(&mut self) -> Result<u8, E> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, E> {
        Ok(u16::from_le_bytes(
            self.take(2)?.try_into().map_err(|_| E::InvalidPayload)?,
        ))
    }
    fn u32(&mut self) -> Result<u32, E> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().map_err(|_| E::InvalidPayload)?,
        ))
    }
    fn u64(&mut self) -> Result<u64, E> {
        Ok(u64::from_le_bytes(
            self.take(8)?.try_into().map_err(|_| E::InvalidPayload)?,
        ))
    }
    fn blob(&mut self) -> Result<&'a [u8], E> {
        let n = self.u32()? as usize;
        self.take(n)
    }
}
impl NativePinnedJob9StoryClearCodec {
    pub fn new(generation: NonZeroU64, profile_id: &str) -> Result<Self, E> {
        Ok(Self {
            generation,
            prior: NativePinnedJob9StoryCombatCodec::new(generation, profile_id)
                .map_err(|_| E::Prior)?,
            assets: NativeCurrentRoleAssetsCodec::new(generation),
        })
    }
    fn assemble(
        &self,
        prior: ValidatedNativePinnedJob9StoryCombat,
        prior_bytes: &[u8],
        pending: NativePendingOrdinaryFreeCard,
        facts: NativeDgn3ClearXpFacts,
    ) -> Result<ValidatedNativePinnedJob9StoryClear, E> {
        if pending.entered_utc_ticks != prior.paid_witness().run() || !valid_pending(pending) {
            return Err(E::InvalidCard);
        }
        let progression = clear_projection(&prior, facts)?;
        let assets = next_assets(&prior)?;
        Ok(ValidatedNativePinnedJob9StoryClear {
            prior,
            prior_bytes: prior_bytes.to_vec(),
            progression,
            assets,
            pending,
        })
    }
    /// Prepare only one closed source clear candidate from actual observed
    /// terminal and independently frozen card facts. No actual account or
    /// role transaction, no authorization, RNG, or result send.
    pub fn prepare_clear(
        &self,
        prior_bytes: &[u8],
        prior: &ValidatedNativePinnedJob9StoryCombat,
        entry: &NativeEntryRoleState,
        observed: ObservedOrdinaryStoryClear,
    ) -> Result<PreparedNativePinnedJob9StoryClear, E> {
        let ObservedOrdinaryStoryClear {
            terminal,
            facts,
            effects,
            round,
        } = observed;
        if self
            .prior
            .decode(prior_bytes, prior.identity(), prior.revision(), entry)
            .map_err(|_| E::Prior)?
            != *prior
        {
            return Err(E::WrongScope);
        }
        let role = RoleVersion {
            owner: prior.identity().owner,
            character: prior.identity().id,
            revision: prior.revision(),
        };
        if terminal.entered != prior.paid_witness().run()
            || terminal.last_story_clear_entry.is_some()
            || round.role != role
            || round.entry != terminal.visit.entry
            || round.entered_utc_ticks != terminal.entered
        {
            return Err(E::WrongScope);
        }
        if plan_c46(
            prior.terminal_source_observation(),
            QuestLedger {
                role,
                current_player_confirmed: true,
                original_character_eligible: true,
                accepted: prior.raw_accepted_quests(),
                completed: prior.raw_completed_quests(),
                ready: prior.quest_ready(),
                remaining: 0,
            },
            terminal,
        )
        .map_err(|_| E::UnsupportedClear)?
            != (SettlementCandidate::MayPlanC46 {
                entry: terminal.entered,
            })
        {
            return Err(E::UnsupportedClear);
        }
        if effects.complete_account_unchanged_candidate != Some(true)
            || effects.quest_title_or_pet_side_effects_possible != Some(false)
            || effects.activity_or_recommended_side_effects_possible != Some(false)
            || effects.adventure_refresh_due != Some(false)
        {
            return Err(E::UnknownEffects);
        }
        let pending = NativePendingOrdinaryFreeCard {
            entered_utc_ticks: round.entered_utc_ticks,
            item: round.observed_free_item,
            gold: round.observed_gold,
        };
        if round.pre_level != prior.live_progression().level()
            || round.frozen_round_confirmed != Some(true)
            || round.ordinary_solo_confirmed != Some(true)
            || round.inactive_mod_rules != Some(true)
            || round.ordinary_paid_card_enabled != Some(true)
            || !ORIGINAL_LV5_ORDINARY_CARD_IDS.contains(&round.observed_paid_item)
            || !valid_pending(pending)
        {
            return Err(E::InvalidCard);
        }
        let payload = self.assemble(prior.clone(), prior_bytes, pending, facts)?;
        let bytes = self.canonical(&payload)?;
        Ok(PreparedNativePinnedJob9StoryClear {
            payload,
            bytes,
            frozen_round: round,
        })
    }
    fn canonical(&self, p: &ValidatedNativePinnedJob9StoryClear) -> Result<Vec<u8>, E> {
        let mut b = Vec::new();
        b.extend_from_slice(MAGIC);
        b.extend_from_slice(&3u16.to_le_bytes());
        b.extend_from_slice(&self.generation.get().to_le_bytes());
        b.extend_from_slice(&p.revision().to_le_bytes());
        b.push(p.progression.level());
        b.extend_from_slice(&p.progression.total_exp().to_le_bytes());
        // Clear receipt and pending free entry are both explicit and must
        // be precisely the same historical paid entry. Paid candidate is absent.
        b.extend_from_slice(&p.story_clear_entry().get().to_le_bytes());
        b.extend_from_slice(&p.pending.entered_utc_ticks.get().to_le_bytes());
        b.extend_from_slice(&p.pending.item.to_le_bytes());
        b.extend_from_slice(&p.pending.gold.to_le_bytes());
        let assets = self.assets.encode(&p.assets).map_err(|_| E::Assets)?;
        for bytes in [&p.prior_bytes, &assets] {
            b.extend_from_slice(
                &u32::try_from(bytes.len())
                    .map_err(|_| E::InvalidPayload)?
                    .to_le_bytes(),
            );
            b.extend_from_slice(bytes);
        }
        if b.len() + 4 > MAX_NATIVE_PINNED_JOB9_STORY_CLEAR_BYTES {
            return Err(E::InvalidPayload);
        }
        b.extend_from_slice(&crc32(&b).to_le_bytes());
        Ok(b)
    }
    /// Extract prior immutable paid source only; actual physical entry and
    /// complete current payload still require the external locked check.
    pub fn inspect_historical_paid_witness(
        &self,
        bytes: &[u8],
        identity: &NativePinnedRosterMember,
    ) -> Result<
        crate::native_pinned_job9_story_entry_codec::ValidatedNativePinnedJob9StoryEntryPayload,
        E,
    > {
        if bytes.len() < 62 || bytes.len() > MAX_NATIVE_PINNED_JOB9_STORY_CLEAR_BYTES {
            return Err(E::InvalidPayload);
        }
        let (data, checksum) = bytes.split_at(bytes.len() - 4);
        if crc32(data).to_le_bytes() != checksum {
            return Err(E::InvalidPayload);
        }
        let mut c = Cursor { bytes: data, at: 0 };
        if c.take(4)? != MAGIC || c.u16()? != 3 || c.u64()? != self.generation.get() {
            return Err(E::WrongScope);
        }
        c.u64()?;
        c.u8()?;
        c.u64()?;
        let marker = c.u64()?;
        let entered = c.u64()?;
        if marker != entered || entered == 0 {
            return Err(E::WrongScope);
        }
        c.u32()?;
        c.u32()?;
        let prior = c.blob()?;
        c.blob()?;
        if c.at != data.len() {
            return Err(E::InvalidPayload);
        }
        self.prior
            .inspect_historical_paid_witness(prior, identity)
            .map_err(|_| E::Prior)
    }
    pub fn decode(
        &self,
        bytes: &[u8],
        identity: &NativePinnedRosterMember,
        revision: u64,
        entry: &NativeEntryRoleState,
    ) -> Result<ValidatedNativePinnedJob9StoryClear, E> {
        if bytes.len() < 62 || bytes.len() > MAX_NATIVE_PINNED_JOB9_STORY_CLEAR_BYTES {
            return Err(E::InvalidPayload);
        }
        let (data, checksum) = bytes.split_at(bytes.len() - 4);
        if crc32(data).to_le_bytes() != checksum {
            return Err(E::InvalidPayload);
        }
        let mut c = Cursor { bytes: data, at: 0 };
        if c.take(4)? != MAGIC
            || c.u16()? != 3
            || c.u64()? != self.generation.get()
            || c.u64()? != revision
        {
            return Err(E::WrongScope);
        }
        let level = c.u8()?;
        let xp = c.u64()?;
        let marker = c.u64()?;
        let entered = NonZeroU64::new(c.u64()?).ok_or(E::InvalidCard)?;
        if marker != entered.get() {
            return Err(E::WrongScope);
        }
        let pending = NativePendingOrdinaryFreeCard {
            entered_utc_ticks: entered,
            item: c.u32()?,
            gold: c.u32()?,
        };
        let prior_bytes = c.blob()?;
        let asset_bytes = c.blob()?;
        if c.at != data.len() {
            return Err(E::InvalidPayload);
        }
        let prior = self
            .prior
            .decode(
                prior_bytes,
                identity,
                revision.checked_sub(1).ok_or(E::WrongScope)?,
                entry,
            )
            .map_err(|_| E::Prior)?;
        let facts = closed_clear_facts(&prior);
        let payload = self.assemble(prior, prior_bytes, pending, facts)?;
        let asset = self
            .assets
            .decode(asset_bytes, payload.assets.scope())
            .map_err(|_| E::Assets)?;
        if asset != payload.assets
            || payload.revision() != revision
            || payload.progression.level() != level
            || payload.progression.total_exp() != xp
            || self.canonical(&payload)? != bytes
        {
            return Err(E::InvalidPayload);
        }
        Ok(payload)
    }
}
