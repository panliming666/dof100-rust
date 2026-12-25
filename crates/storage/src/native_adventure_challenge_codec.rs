//! NAC1: bounded canonical observation of the existing account challenge field.
//! This is not an account repository, authorization, or an actual write.
use crate::native_birth_codec::crc32;
use dof100_domain::native_adventure_gain_gold::{
    AdventureChallengeScope, CompleteChallengeObservation, GainGoldPlan, ObservedChallengeLedger,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    num::NonZeroU64,
};

const MAGIC: &[u8; 4] = b"NAC1";
const VERSION: u16 = 1;
const HEADER: usize = 42;
const LENGTH_OFFSET: usize = 38;
const CRC_BYTES: usize = 4;
pub const MAX_NATIVE_CHALLENGE_BYTES: usize = 65_536;
pub const MAX_CHALLENGE_CONTAINER_ROWS: usize = 4_096;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChallengeCodecError {
    UnknownObservation,
    WrongScope,
    WrongGeneration,
    WrongMagic,
    WrongVersion,
    InvalidLength,
    Oversized,
    ContainerLimit,
    Checksum,
    NonCanonical,
    StaleCandidate,
    RevisionOverflow,
}

/// Structurally validated, scope-bound bytes, not proof of real persistence.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidatedChallengeField {
    generation: NonZeroU64,
    scope: AdventureChallengeScope,
    ledger: ObservedChallengeLedger,
    canonical: Vec<u8>,
}

impl ValidatedChallengeField {
    pub fn scope(&self) -> AdventureChallengeScope {
        self.scope
    }
    pub fn ledger(&self) -> &ObservedChallengeLedger {
        &self.ledger
    }
    pub fn canonical_bytes(&self) -> &[u8] {
        &self.canonical
    }
}

/// Pure uncommitted candidate; an actual writer must bind all observed
/// account/role state and the unique original receipt in the same CAS.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedChallengeUpdate {
    before: ValidatedChallengeField,
    after: ValidatedChallengeField,
}

impl PreparedChallengeUpdate {
    pub fn before(&self) -> &ValidatedChallengeField {
        &self.before
    }
    pub fn after(&self) -> &ValidatedChallengeField {
        &self.after
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ChallengeFieldPreparation {
    Unchanged(AdventureChallengeScope),
    Changed(Box<PreparedChallengeUpdate>),
}

pub struct NativeAdventureChallengeCodec {
    generation: NonZeroU64,
}

impl NativeAdventureChallengeCodec {
    pub fn new(generation: NonZeroU64) -> Self {
        Self { generation }
    }

    /// Encode only a complete independently observed existing account field.
    /// Missing/unknown is not the same as an observed empty field. This
    /// codec offers no genesis or legacy import path.
    pub fn encode_observed(
        &self,
        observation: CompleteChallengeObservation<'_>,
        expected: AdventureChallengeScope,
    ) -> Result<Vec<u8>, ChallengeCodecError> {
        use ChallengeCodecError as E;
        if observation.scope != expected {
            return Err(E::WrongScope);
        }
        if !observation.complete {
            return Err(E::UnknownObservation);
        }
        self.encode_field(expected, observation.ledger.ok_or(E::UnknownObservation)?)
    }

    fn encode_field(
        &self,
        scope: AdventureChallengeScope,
        ledger: &ObservedChallengeLedger,
    ) -> Result<Vec<u8>, ChallengeCodecError> {
        let mut out = Writer { bytes: Vec::new() };
        out.put(MAGIC)?;
        out.put(&VERSION.to_le_bytes())?;
        out.put(&self.generation.get().to_le_bytes())?;
        out.put(&scope.realm.get().to_le_bytes())?;
        out.put(&scope.owner.get().to_le_bytes())?;
        out.put(&scope.revision.to_le_bytes())?;
        out.put(&0u32.to_le_bytes())?;
        // The nine source fields have a fixed order; no implicit defaults.
        out.map(&ledger.counts)?;
        out.map(&ledger.finished)?;
        out.set(&ledger.claimed)?;
        out.nested(&ledger.distinct)?;
        out.i32(ledger.daily_day)?;
        out.i32(ledger.daily_streak)?;
        out.nested(&ledger.gathering_teams)?;
        out.i32(ledger.gathering_week)?;
        out.i32(ledger.gathering_streak)?;
        let length =
            u32::try_from(out.bytes.len() - HEADER).map_err(|_| ChallengeCodecError::Oversized)?;
        out.bytes[LENGTH_OFFSET..HEADER].copy_from_slice(&length.to_le_bytes());
        let crc = crc32(&out.bytes);
        out.bytes.extend_from_slice(&crc.to_le_bytes());
        Ok(out.bytes)
    }

    /// Restore exactly one canonical observed account field. CRC is an error
    /// detector, not authenticity: real scope/bytes must come from the owner.
    pub fn decode(
        &self,
        bytes: &[u8],
        expected: AdventureChallengeScope,
    ) -> Result<ValidatedChallengeField, ChallengeCodecError> {
        use ChallengeCodecError as E;
        if bytes.len() > MAX_NATIVE_CHALLENGE_BYTES {
            return Err(E::Oversized);
        }
        if bytes.len() < HEADER + CRC_BYTES {
            return Err(E::InvalidLength);
        }
        let (prefix, check) = bytes.split_at(bytes.len() - CRC_BYTES);
        if crc32(prefix) != u32::from_le_bytes(check.try_into().map_err(|_| E::InvalidLength)?) {
            return Err(E::Checksum);
        }
        let mut header = Reader::new(&prefix[..HEADER]);
        if &header.take::<4>()? != MAGIC {
            return Err(E::WrongMagic);
        }
        if u16::from_le_bytes(header.take()?) != VERSION {
            return Err(E::WrongVersion);
        }
        if u64::from_le_bytes(header.take()?) != self.generation.get() {
            return Err(E::WrongGeneration);
        }
        if u64::from_le_bytes(header.take()?) != expected.realm.get()
            || u64::from_le_bytes(header.take()?) != expected.owner.get()
            || u64::from_le_bytes(header.take()?) != expected.revision
        {
            return Err(E::WrongScope);
        }
        let length = u32::from_le_bytes(header.take()?) as usize;
        let body = &prefix[HEADER..];
        if length != body.len() || !header.done() {
            return Err(E::InvalidLength);
        }
        let mut read = Reader::new(body);
        let ledger = ObservedChallengeLedger {
            counts: read.map()?,
            finished: read.map()?,
            claimed: read.set()?,
            distinct: read.nested()?,
            daily_day: read.i32()?,
            daily_streak: read.i32()?,
            gathering_teams: read.nested()?,
            gathering_week: read.i32()?,
            gathering_streak: read.i32()?,
        };
        if !read.done() {
            return Err(E::InvalidLength);
        }
        let canonical = self.encode_field(expected, &ledger)?;
        if canonical.as_slice() != bytes {
            return Err(E::NonCanonical);
        }
        Ok(ValidatedChallengeField {
            generation: self.generation,
            scope: expected,
            ledger,
            canonical,
        })
    }

    /// Build exact successor bytes only against a structurally validated
    /// before image. The pure plan does not prove an unconsumed receipt or
    /// authorize the role/account write; that remains one future repository
    /// transaction. No change means no candidate version advance.
    pub fn prepare_gain_gold(
        &self,
        before: &ValidatedChallengeField,
        plan: &GainGoldPlan,
    ) -> Result<ChallengeFieldPreparation, ChallengeCodecError> {
        use ChallengeCodecError as E;
        if before.generation != self.generation {
            return Err(E::WrongGeneration);
        }
        if plan.scope().account != before.scope || plan.before() != &before.ledger {
            return Err(E::StaleCandidate);
        }
        if !plan.changed() {
            return Ok(ChallengeFieldPreparation::Unchanged(before.scope));
        }
        let next_scope = AdventureChallengeScope {
            revision: before
                .scope
                .revision
                .checked_add(1)
                .ok_or(E::RevisionOverflow)?,
            ..before.scope
        };
        let bytes = self.encode_field(next_scope, plan.after())?;
        let after = self.decode(&bytes, next_scope)?;
        Ok(ChallengeFieldPreparation::Changed(Box::new(
            PreparedChallengeUpdate {
                before: before.clone(),
                after,
            },
        )))
    }
}

struct Writer {
    bytes: Vec<u8>,
}

impl Writer {
    fn put(&mut self, value: &[u8]) -> Result<(), ChallengeCodecError> {
        let length = self
            .bytes
            .len()
            .checked_add(value.len())
            .ok_or(ChallengeCodecError::Oversized)?;
        if length > MAX_NATIVE_CHALLENGE_BYTES - CRC_BYTES {
            return Err(ChallengeCodecError::Oversized);
        }
        self.bytes.extend_from_slice(value);
        Ok(())
    }
    fn i32(&mut self, value: i32) -> Result<(), ChallengeCodecError> {
        self.put(&value.to_le_bytes())
    }
    fn count(&mut self, count: usize) -> Result<(), ChallengeCodecError> {
        if count > MAX_CHALLENGE_CONTAINER_ROWS {
            return Err(ChallengeCodecError::ContainerLimit);
        }
        self.put(&(count as u32).to_le_bytes())
    }
    fn map(&mut self, rows: &BTreeMap<i32, i32>) -> Result<(), ChallengeCodecError> {
        self.count(rows.len())?;
        for (&key, &value) in rows {
            self.i32(key)?;
            self.i32(value)?;
        }
        Ok(())
    }
    fn set(&mut self, rows: &BTreeSet<i32>) -> Result<(), ChallengeCodecError> {
        self.count(rows.len())?;
        for &row in rows {
            self.i32(row)?;
        }
        Ok(())
    }
    fn nested(&mut self, rows: &BTreeMap<i32, BTreeSet<i32>>) -> Result<(), ChallengeCodecError> {
        self.count(rows.len())?;
        for (&key, set) in rows {
            self.i32(key)?;
            self.set(set)?;
        }
        Ok(())
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }
    fn done(&self) -> bool {
        self.at == self.bytes.len()
    }
    fn take<const N: usize>(&mut self) -> Result<[u8; N], ChallengeCodecError> {
        use ChallengeCodecError as E;
        let end = self.at.checked_add(N).ok_or(E::InvalidLength)?;
        let value = self.bytes.get(self.at..end).ok_or(E::InvalidLength)?;
        self.at = end;
        value.try_into().map_err(|_| E::InvalidLength)
    }
    fn i32(&mut self) -> Result<i32, ChallengeCodecError> {
        Ok(i32::from_le_bytes(self.take()?))
    }
    fn count(&mut self, min_entry_bytes: usize) -> Result<usize, ChallengeCodecError> {
        use ChallengeCodecError as E;
        let count = u32::from_le_bytes(self.take()?) as usize;
        if count > MAX_CHALLENGE_CONTAINER_ROWS {
            return Err(E::ContainerLimit);
        }
        let minimum = count.checked_mul(min_entry_bytes).ok_or(E::InvalidLength)?;
        if minimum > self.bytes.len() - self.at {
            return Err(E::InvalidLength);
        }
        Ok(count)
    }
    fn key(&mut self, previous: &mut Option<i32>) -> Result<i32, ChallengeCodecError> {
        let key = self.i32()?;
        // Do not normalize malicious/noncanonical duplicates or ordering.
        if previous.is_some_and(|old| old >= key) {
            return Err(ChallengeCodecError::NonCanonical);
        }
        *previous = Some(key);
        Ok(key)
    }
    fn map(&mut self) -> Result<BTreeMap<i32, i32>, ChallengeCodecError> {
        let mut rows = BTreeMap::new();
        let mut previous = None;
        for _ in 0..self.count(8)? {
            let key = self.key(&mut previous)?;
            rows.insert(key, self.i32()?);
        }
        Ok(rows)
    }
    fn set(&mut self) -> Result<BTreeSet<i32>, ChallengeCodecError> {
        let mut rows = BTreeSet::new();
        let mut previous = None;
        for _ in 0..self.count(4)? {
            rows.insert(self.key(&mut previous)?);
        }
        Ok(rows)
    }
    fn nested(&mut self) -> Result<BTreeMap<i32, BTreeSet<i32>>, ChallengeCodecError> {
        let mut rows = BTreeMap::new();
        let mut previous = None;
        for _ in 0..self.count(8)? {
            let key = self.key(&mut previous)?;
            rows.insert(key, self.set()?);
        }
        Ok(rows)
    }
}
