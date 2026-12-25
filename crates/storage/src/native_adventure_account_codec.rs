//! NAA1: bounded canonical observed ordinary AdventureAccount aggregate.
//! This is not raw C# JSON import, an account owner, a repository or a writer.
use crate::{
    native_adventure_challenge_codec::{
        ChallengeCodecError, ChallengeFieldPreparation, MAX_NATIVE_CHALLENGE_BYTES,
        NativeAdventureChallengeCodec, ValidatedChallengeField,
    },
    native_birth_codec::crc32,
};
use dof100_domain::{
    native_adventure_gain_gold::{
        AdventureChallengeScope, ChallengeGoldActorScope, CompleteChallengeObservation,
        GainGoldPlanError, GoldFactSource, ObservedDungeonGoldFact, plan_adventure_gain_gold,
    },
    native_adventure_progress::{
        ADVENTURE_POINT_LIMIT, ObservedAdventureMaterials, ObservedAdventureProgressFields,
        ObservedFestivalMaterials,
    },
};
use std::num::NonZeroU64;

const MAGIC: &[u8; 4] = b"NAA1";
const VERSION: u16 = 1;
const HEADER: usize = 42;
const CRC_BYTES: usize = 4;
pub const MAX_NATIVE_ADVENTURE_ACCOUNT_BYTES: usize = 131_072;
pub const MAX_ADVENTURE_OPAQUE_BYTES: usize = 65_536;

/// No missing value is converted to null. The narrow ordinary profile
/// cannot represent non-null collections yet, and never discards them.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedNullField {
    Null,
    Missing,
    NonNull,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedAdventureRecord {
    pub recommended: i32,
    pub fiend: i32,
    pub prey: i32,
    pub sirocco: i32,
    pub ozma: i32,
}

/// The remaining 32 top-level source fields. Opaque strings are exact
/// observable UTF-8 values, not deserialized or acted upon in this module.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ObservedAdventureRetainedFields {
    pub display: ObservedNullField,
    pub purchases: ObservedNullField,
    pub mastery_by_character: ObservedNullField,
    pub weekly_dungeons: ObservedNullField,
    pub palace_purchases: ObservedNullField,
    pub expedition: ObservedNullField,
    pub emotes: ObservedNullField,
    pub festival_raid_wins: ObservedNullField,
    pub recommended_wins: ObservedNullField,
    pub epic_pieces: ObservedNullField,
    pub capsule_week: i32,
    pub month: i32,
    pub login_day: i32,
    pub login_days: i32,
    pub created_date: i32,
    pub featured_challenge: i32,
    pub revelation_week: i32,
    pub revelation_rewards: i32,
    pub song_earned: i32,
    pub revelation_entries: i32,
    pub tree_quests: i32,
    pub sanctuary_quests: i32,
    pub sanctuary_day: i32,
    pub sanctuary_entries: i32,
    pub sanctuary_kills: i32,
    pub neo_quests: i32,
    pub arad_state: String,
    pub elite_state: String,
    pub song_week: String,
    pub hope_album_week: String,
    pub record: ObservedAdventureRecord,
    pub journey_dismantled: i64,
}

#[derive(Clone, Copy, Debug)]
pub struct CompleteAdventureAccountObservation<'a> {
    pub scope: AdventureChallengeScope,
    /// Independently established complete 42-field observed account.
    pub complete: bool,
    pub source_period_normalized: bool,
    pub progress: Option<&'a ObservedAdventureProgressFields>,
    pub retained: Option<&'a ObservedAdventureRetainedFields>,
    pub challenge: CompleteChallengeObservation<'a>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AdventureAccountCodecError {
    UnknownObservation,
    UnnormalizedPeriod,
    UnsupportedCollection,
    InvalidHeldCrystals,
    WrongScope,
    WrongGeneration,
    WrongMagic,
    WrongVersion,
    InvalidLength,
    InvalidUtf8,
    Oversized,
    Checksum,
    NonCanonical,
    UnsupportedCard,
    UnverifiedOrdinaryEffects,
    Challenge(ChallengeCodecError),
    GoldPlan(GainGoldPlanError),
}

/// Canonical observed aggregate. Cannot attest to persistence or provenance.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidatedAdventureAccount {
    generation: NonZeroU64,
    scope: AdventureChallengeScope,
    progress: ObservedAdventureProgressFields,
    retained: ObservedAdventureRetainedFields,
    challenge: ValidatedChallengeField,
    canonical: Vec<u8>,
}

impl ValidatedAdventureAccount {
    pub fn scope(&self) -> AdventureChallengeScope {
        self.scope
    }
    pub fn rules_generation(&self) -> NonZeroU64 {
        self.generation
    }
    pub fn progress(&self) -> &ObservedAdventureProgressFields {
        &self.progress
    }
    pub fn retained(&self) -> &ObservedAdventureRetainedFields {
        &self.retained
    }
    pub fn challenge(&self) -> &ValidatedChallengeField {
        &self.challenge
    }
    pub fn canonical_bytes(&self) -> &[u8] {
        &self.canonical
    }
}

/// A future single owner transaction must compare the entire before image,
/// validate the actor, paid current entry and unconsumed card receipt, and
/// commit role wallet/bag plus account update together. This does none of it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedAdventureCardUpdate {
    actor: ChallengeGoldActorScope,
    entry: NonZeroU64,
    before: ValidatedAdventureAccount,
    after: ValidatedAdventureAccount,
}
impl PreparedAdventureCardUpdate {
    pub fn actor(&self) -> ChallengeGoldActorScope {
        self.actor
    }
    pub fn entry(&self) -> NonZeroU64 {
        self.entry
    }
    pub fn before(&self) -> &ValidatedAdventureAccount {
        &self.before
    }
    pub fn after(&self) -> &ValidatedAdventureAccount {
        &self.after
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AdventureCardPreparation {
    Unchanged(AdventureChallengeScope),
    Changed(Box<PreparedAdventureCardUpdate>),
}

pub struct NativeAdventureAccountCodec {
    generation: NonZeroU64,
}

impl NativeAdventureAccountCodec {
    pub fn new(generation: NonZeroU64) -> Self {
        Self { generation }
    }

    pub fn encode_observed(
        &self,
        expected: AdventureChallengeScope,
        observed: CompleteAdventureAccountObservation<'_>,
    ) -> Result<Vec<u8>, AdventureAccountCodecError> {
        use AdventureAccountCodecError as E;
        if observed.scope != expected || observed.challenge.scope != expected {
            return Err(E::WrongScope);
        }
        if !observed.complete {
            return Err(E::UnknownObservation);
        }
        if !observed.source_period_normalized {
            return Err(E::UnnormalizedPeriod);
        }
        let progress = observed.progress.ok_or(E::UnknownObservation)?;
        let retained = observed.retained.ok_or(E::UnknownObservation)?;
        let challenge = NativeAdventureChallengeCodec::new(self.generation)
            .encode_observed(observed.challenge, expected)
            .map_err(E::Challenge)?;
        self.encode_fields(expected, progress, retained, &challenge)
    }

    fn encode_fields(
        &self,
        scope: AdventureChallengeScope,
        progress: &ObservedAdventureProgressFields,
        retained: &ObservedAdventureRetainedFields,
        challenge: &[u8],
    ) -> Result<Vec<u8>, AdventureAccountCodecError> {
        use AdventureAccountCodecError as E;
        if !(0..=ADVENTURE_POINT_LIMIT).contains(&progress.crystals) {
            return Err(E::InvalidHeldCrystals);
        }
        let mut out = Writer(Vec::new());
        out.put(MAGIC)?;
        out.put(&VERSION.to_le_bytes())?;
        out.put(&self.generation.get().to_le_bytes())?;
        out.put(&scope.realm.get().to_le_bytes())?;
        out.put(&scope.owner.get().to_le_bytes())?;
        out.put(&scope.revision.to_le_bytes())?;
        out.put(&0u32.to_le_bytes())?;
        out.put(&progress.retired.to_le_bytes())?;
        out.put(&progress.extra.to_le_bytes())?;
        out.put(&progress.redeemed.to_le_bytes())?;
        out.put(&progress.capsule.to_le_bytes())?;
        out.put(&progress.settled.to_le_bytes())?;
        out.put(&progress.crystals.to_le_bytes())?;
        out.put(&progress.glory.to_le_bytes())?;
        out.put(&progress.coins.to_le_bytes())?;
        out.put(&progress.materials.event_ticket.to_le_bytes())?;
        out.put(&progress.materials.special_ticket.to_le_bytes())?;
        out.put(&progress.materials.ticket.to_le_bytes())?;
        out.put(&progress.materials.gem.to_le_bytes())?;
        out.put(&progress.materials.other_gem.to_le_bytes())?;
        out.put(&progress.materials.undying.to_le_bytes())?;
        out.put(&progress.materials.compass_a.to_le_bytes())?;
        out.put(&progress.materials.compass_s.to_le_bytes())?;
        out.put(&progress.materials.compass_ss.to_le_bytes())?;
        out.put(&progress.materials.compass_sss.to_le_bytes())?;
        out.put(&progress.materials.festival.leaves.to_le_bytes())?;
        out.put(&progress.materials.festival.opal.to_le_bytes())?;
        out.put(&progress.materials.festival.emerald.to_le_bytes())?;
        out.put(&progress.materials.festival.topaz.to_le_bytes())?;
        out.put(&progress.materials.festival.sapphire.to_le_bytes())?;
        out.put(&progress.materials.festival.ruby.to_le_bytes())?;
        out.put(&progress.materials.festival.amethyst.to_le_bytes())?;
        out.put(&progress.materials.festival.diamond.to_le_bytes())?;
        out.put(&progress.materials.festival.danjin_coin.to_le_bytes())?;
        out.put(&progress.materials.festival.pixel_pieces.to_le_bytes())?;
        out.put(&progress.materials.festival.anniversary_seals.to_le_bytes())?;
        out.put(&progress.materials.festival.chaos_seals.to_le_bytes())?;
        out.put(&progress.materials.festival.panda_coin.to_le_bytes())?;
        out.put(&progress.materials.festival.bamboo_coin.to_le_bytes())?;
        out.put(&progress.materials.festival.jar_fragment.to_le_bytes())?;
        out.put(&progress.materials.festival.sanctuary_mark.to_le_bytes())?;
        out.put(&progress.materials.festival.destiny_owned.to_le_bytes())?;
        out.put(&progress.materials.festival.world_tree_fruit.to_le_bytes())?;
        out.put(&progress.materials.festival.neo_essence.to_le_bytes())?;
        out.put(&progress.materials.festival.neo_fragments.to_le_bytes())?;
        out.null(retained.display)?;
        out.null(retained.purchases)?;
        out.null(retained.mastery_by_character)?;
        out.null(retained.weekly_dungeons)?;
        out.null(retained.palace_purchases)?;
        out.null(retained.expedition)?;
        out.null(retained.emotes)?;
        out.null(retained.festival_raid_wins)?;
        out.null(retained.recommended_wins)?;
        out.null(retained.epic_pieces)?;
        out.put(&retained.capsule_week.to_le_bytes())?;
        out.put(&retained.month.to_le_bytes())?;
        out.put(&retained.login_day.to_le_bytes())?;
        out.put(&retained.login_days.to_le_bytes())?;
        out.put(&retained.created_date.to_le_bytes())?;
        out.put(&retained.featured_challenge.to_le_bytes())?;
        out.put(&retained.revelation_week.to_le_bytes())?;
        out.put(&retained.revelation_rewards.to_le_bytes())?;
        out.put(&retained.song_earned.to_le_bytes())?;
        out.put(&retained.revelation_entries.to_le_bytes())?;
        out.put(&retained.tree_quests.to_le_bytes())?;
        out.put(&retained.sanctuary_quests.to_le_bytes())?;
        out.put(&retained.sanctuary_day.to_le_bytes())?;
        out.put(&retained.sanctuary_entries.to_le_bytes())?;
        out.put(&retained.sanctuary_kills.to_le_bytes())?;
        out.put(&retained.neo_quests.to_le_bytes())?;
        out.bounded(retained.arad_state.as_bytes(), MAX_ADVENTURE_OPAQUE_BYTES)?;
        out.bounded(retained.elite_state.as_bytes(), MAX_ADVENTURE_OPAQUE_BYTES)?;
        out.bounded(retained.song_week.as_bytes(), MAX_ADVENTURE_OPAQUE_BYTES)?;
        out.bounded(
            retained.hope_album_week.as_bytes(),
            MAX_ADVENTURE_OPAQUE_BYTES,
        )?;
        out.put(&retained.record.recommended.to_le_bytes())?;
        out.put(&retained.record.fiend.to_le_bytes())?;
        out.put(&retained.record.prey.to_le_bytes())?;
        out.put(&retained.record.sirocco.to_le_bytes())?;
        out.put(&retained.record.ozma.to_le_bytes())?;
        out.put(&retained.journey_dismantled.to_le_bytes())?;
        out.bounded(challenge, MAX_NATIVE_CHALLENGE_BYTES)?;
        let length = u32::try_from(out.0.len() - HEADER).map_err(|_| E::Oversized)?;
        out.0[38..HEADER].copy_from_slice(&length.to_le_bytes());
        let crc = crc32(&out.0);
        out.0.extend_from_slice(&crc.to_le_bytes());
        Ok(out.0)
    }

    pub fn decode(
        &self,
        bytes: &[u8],
        expected: AdventureChallengeScope,
    ) -> Result<ValidatedAdventureAccount, AdventureAccountCodecError> {
        use AdventureAccountCodecError as E;
        if bytes.len() > MAX_NATIVE_ADVENTURE_ACCOUNT_BYTES {
            return Err(E::Oversized);
        }
        if bytes.len() < HEADER + CRC_BYTES {
            return Err(E::InvalidLength);
        }
        let (prefix, checksum) = bytes.split_at(bytes.len() - CRC_BYTES);
        if crc32(prefix) != u32::from_le_bytes(checksum.try_into().map_err(|_| E::InvalidLength)?) {
            return Err(E::Checksum);
        }
        let mut read = Reader { rest: prefix };
        if &read.take::<4>()? != MAGIC {
            return Err(E::WrongMagic);
        }
        if u16::from_le_bytes(read.take()?) != VERSION {
            return Err(E::WrongVersion);
        }
        if read.u64()? != self.generation.get() {
            return Err(E::WrongGeneration);
        }
        if read.u64()? != expected.realm.get()
            || read.u64()? != expected.owner.get()
            || read.u64()? != expected.revision
        {
            return Err(E::WrongScope);
        }
        if u32::from_le_bytes(read.take()?) as usize != read.rest.len() {
            return Err(E::InvalidLength);
        }
        let progress = ObservedAdventureProgressFields {
            retired: read.u64()?,
            extra: read.u64()?,
            redeemed: read.u64()?,
            capsule: read.u64()?,
            settled: read.u64()?,
            crystals: read.i32()?,
            glory: read.i32()?,
            coins: read.i32()?,
            materials: ObservedAdventureMaterials {
                event_ticket: read.i32()?,
                special_ticket: read.i32()?,
                ticket: read.i32()?,
                gem: read.i32()?,
                other_gem: read.i32()?,
                undying: read.i32()?,
                compass_a: read.i32()?,
                compass_s: read.i32()?,
                compass_ss: read.i32()?,
                compass_sss: read.i32()?,
                festival: ObservedFestivalMaterials {
                    leaves: read.i32()?,
                    opal: read.i32()?,
                    emerald: read.i32()?,
                    topaz: read.i32()?,
                    sapphire: read.i32()?,
                    ruby: read.i32()?,
                    amethyst: read.i32()?,
                    diamond: read.i32()?,
                    danjin_coin: read.i32()?,
                    pixel_pieces: read.i32()?,
                    anniversary_seals: read.i32()?,
                    chaos_seals: read.i32()?,
                    panda_coin: read.i32()?,
                    bamboo_coin: read.i32()?,
                    jar_fragment: read.i32()?,
                    sanctuary_mark: read.i32()?,
                    destiny_owned: read.i32()?,
                    world_tree_fruit: read.i32()?,
                    neo_essence: read.i32()?,
                    neo_fragments: read.i32()?,
                },
            },
        };
        let retained = ObservedAdventureRetainedFields {
            display: read.null()?,
            purchases: read.null()?,
            mastery_by_character: read.null()?,
            weekly_dungeons: read.null()?,
            palace_purchases: read.null()?,
            expedition: read.null()?,
            emotes: read.null()?,
            festival_raid_wins: read.null()?,
            recommended_wins: read.null()?,
            epic_pieces: read.null()?,
            capsule_week: read.i32()?,
            month: read.i32()?,
            login_day: read.i32()?,
            login_days: read.i32()?,
            created_date: read.i32()?,
            featured_challenge: read.i32()?,
            revelation_week: read.i32()?,
            revelation_rewards: read.i32()?,
            song_earned: read.i32()?,
            revelation_entries: read.i32()?,
            tree_quests: read.i32()?,
            sanctuary_quests: read.i32()?,
            sanctuary_day: read.i32()?,
            sanctuary_entries: read.i32()?,
            sanctuary_kills: read.i32()?,
            neo_quests: read.i32()?,
            arad_state: read.string()?,
            elite_state: read.string()?,
            song_week: read.string()?,
            hope_album_week: read.string()?,
            record: ObservedAdventureRecord {
                recommended: read.i32()?,
                fiend: read.i32()?,
                prey: read.i32()?,
                sirocco: read.i32()?,
                ozma: read.i32()?,
            },
            journey_dismantled: i64::from_le_bytes(read.take()?),
        };
        let challenge = NativeAdventureChallengeCodec::new(self.generation)
            .decode(read.bounded(MAX_NATIVE_CHALLENGE_BYTES)?, expected)
            .map_err(E::Challenge)?;
        if !read.rest.is_empty() {
            return Err(E::InvalidLength);
        }
        let canonical =
            self.encode_fields(expected, &progress, &retained, challenge.canonical_bytes())?;
        if canonical.as_slice() != bytes {
            return Err(E::NonCanonical);
        }
        Ok(ValidatedAdventureAccount {
            generation: self.generation,
            scope: expected,
            progress,
            retained,
            challenge,
            canonical,
        })
    }

    /// Ordinary C42 only. The independently observed inactivity evidence and
    /// card receipt candidate are checked descriptively, not authorized here.
    /// C46/C34 must not advance this field just because role XP changes.
    pub fn prepare_card_challenge(
        &self,
        before: &ValidatedAdventureAccount,
        actor: ChallengeGoldActorScope,
        entry: NonZeroU64,
        fact: ObservedDungeonGoldFact,
        original_ordinary_inactive_effects_verified: bool,
    ) -> Result<AdventureCardPreparation, AdventureAccountCodecError> {
        use AdventureAccountCodecError as E;
        if before.generation != self.generation {
            return Err(E::WrongGeneration);
        }
        if before.scope != actor.account || fact.scope != actor {
            return Err(E::WrongScope);
        }
        if fact.source != (GoldFactSource::StoryCard { entry }) {
            return Err(E::UnsupportedCard);
        }
        if !original_ordinary_inactive_effects_verified {
            return Err(E::UnverifiedOrdinaryEffects);
        }
        let witness = CompleteChallengeObservation {
            scope: before.scope,
            complete: true,
            ledger: Some(before.challenge.ledger()),
        };
        let plan = plan_adventure_gain_gold(actor, witness, fact).map_err(E::GoldPlan)?;
        let challenge_codec = NativeAdventureChallengeCodec::new(self.generation);
        match challenge_codec
            .prepare_gain_gold(&before.challenge, &plan)
            .map_err(E::Challenge)?
        {
            ChallengeFieldPreparation::Unchanged(scope) => {
                Ok(AdventureCardPreparation::Unchanged(scope))
            }
            ChallengeFieldPreparation::Changed(prepared) => {
                let next = prepared.after();
                let bytes = self.encode_fields(
                    next.scope(),
                    &before.progress,
                    &before.retained,
                    next.canonical_bytes(),
                )?;
                let after = self.decode(&bytes, next.scope())?;
                Ok(AdventureCardPreparation::Changed(Box::new(
                    PreparedAdventureCardUpdate {
                        actor,
                        entry,
                        before: before.clone(),
                        after,
                    },
                )))
            }
        }
    }
}

struct Writer(Vec<u8>);
impl Writer {
    fn put(&mut self, bytes: &[u8]) -> Result<(), AdventureAccountCodecError> {
        use AdventureAccountCodecError as E;
        if self.0.len().checked_add(bytes.len()).ok_or(E::Oversized)?
            > MAX_NATIVE_ADVENTURE_ACCOUNT_BYTES - CRC_BYTES
        {
            return Err(E::Oversized);
        }
        self.0.extend_from_slice(bytes);
        Ok(())
    }
    fn null(&mut self, value: ObservedNullField) -> Result<(), AdventureAccountCodecError> {
        use AdventureAccountCodecError as E;
        match value {
            ObservedNullField::Null => self.put(&[0]),
            ObservedNullField::Missing => Err(E::UnknownObservation),
            ObservedNullField::NonNull => Err(E::UnsupportedCollection),
        }
    }
    fn bounded(&mut self, bytes: &[u8], max: usize) -> Result<(), AdventureAccountCodecError> {
        use AdventureAccountCodecError as E;
        if bytes.len() > max {
            return Err(E::Oversized);
        }
        self.put(
            &u32::try_from(bytes.len())
                .map_err(|_| E::Oversized)?
                .to_le_bytes(),
        )?;
        self.put(bytes)
    }
}
struct Reader<'a> {
    rest: &'a [u8],
}
impl<'a> Reader<'a> {
    fn bytes(&mut self, len: usize) -> Result<&'a [u8], AdventureAccountCodecError> {
        let bytes = self
            .rest
            .get(..len)
            .ok_or(AdventureAccountCodecError::InvalidLength)?;
        self.rest = &self.rest[len..];
        Ok(bytes)
    }
    fn take<const N: usize>(&mut self) -> Result<[u8; N], AdventureAccountCodecError> {
        self.bytes(N)?
            .try_into()
            .map_err(|_| AdventureAccountCodecError::InvalidLength)
    }
    fn u64(&mut self) -> Result<u64, AdventureAccountCodecError> {
        Ok(u64::from_le_bytes(self.take()?))
    }
    fn i32(&mut self) -> Result<i32, AdventureAccountCodecError> {
        Ok(i32::from_le_bytes(self.take()?))
    }
    fn null(&mut self) -> Result<ObservedNullField, AdventureAccountCodecError> {
        if self.take::<1>()? != [0] {
            return Err(AdventureAccountCodecError::UnsupportedCollection);
        }
        Ok(ObservedNullField::Null)
    }
    fn bounded(&mut self, max: usize) -> Result<&'a [u8], AdventureAccountCodecError> {
        let len = u32::from_le_bytes(self.take()?) as usize;
        if len > max {
            return Err(AdventureAccountCodecError::Oversized);
        }
        self.bytes(len)
    }
    fn string(&mut self) -> Result<String, AdventureAccountCodecError> {
        let text = std::str::from_utf8(self.bounded(MAX_ADVENTURE_OPAQUE_BYTES)?)
            .map_err(|_| AdventureAccountCodecError::InvalidUtf8)?;
        Ok(text.to_owned())
    }
}
