//! Detached A094 first natural source visitor only, after real A091 commit.
//! Future private child of game_pixel_entry only; no registration, generic
//! activity gate, sale, asset mutation, reward, synthetic visitor or test RNG.
//! Fixed fd72 source:
//! PixelGoods03.Pvf.cs blob 028c5615ec2dbee1f4f948f75f17030525da482e;
//! GameServer.PixelCustomers03.cs blob 3ba19c8ead248a85f191dc1da3f69569f6d22321;
//! GameServer.ActivityPulse03.cs blob 1fe74265f4ee8d39fc40b350c704160cfc766504.
//! #589 actually observed one naturally due visitor, exact ranges/current
//! owner and no durable write. The future native caller must prove that
//! same genuine source path; no source image or generated test guest is read.
use super::super::{Services, Session, db};
use super::{
    CommittedEntry, ExactProfile, Identity, Kind, State, cache_equal, checked_optional_snapshot,
    current, day, now_seconds, profile, same_physical,
};
use crate::{
    online_delivery::SharedWriter,
    pixel_entry,
    store::{NativeAccountSnapshot, StoreError},
};
use dof100_wire::MessageKey;
use std::io;

#[cfg(test)]
const CAPACITY: usize = 3; // source canonical default Hall29000 Lv1 only
const INTERVAL: i64 = 10;
// Exact fixed original thirteen-column table. All weights are 100.
// Columns 2/3 money, 5/6 hunger, 9/10 joy are source inclusive ranges.
const TABLE: [[i32; 13]; 10] = [
    [1002, 100, 500, 1000, 50, 100, 200, 50, 10, 100, 500, 50, 30],
    [
        1003, 100, 1000, 1500, 50, 100, 200, 50, 10, 100, 500, 50, 30,
    ],
    [1004, 100, 500, 1000, 50, 100, 200, 50, 10, 100, 500, 50, 30],
    [1005, 100, 500, 1000, 50, 100, 200, 50, 10, 100, 500, 50, 30],
    [
        1006, 100, 1000, 1500, 50, 100, 200, 50, 10, 100, 500, 50, 30,
    ],
    [1007, 100, 500, 1000, 50, 100, 200, 50, 10, 100, 500, 50, 30],
    [1008, 100, 500, 1000, 50, 100, 200, 50, 10, 100, 500, 50, 30],
    [1009, 100, 500, 1000, 50, 100, 200, 50, 10, 100, 500, 50, 30],
    [
        1010, 100, 1000, 1500, 50, 100, 200, 50, 10, 100, 500, 50, 30,
    ],
    [1011, 100, 500, 1000, 50, 100, 200, 50, 10, 100, 500, 50, 30],
];

// One genuine naturally drawn visitor only. Later aging/removal, additional
// guests, guest-dependent panels and sale are intentionally not admitted by
// this narrow first-due candidate.
struct Visitor {
    profile: i32,
    number: i32,
    hunger: i32,
    joy: i32,
    money: i32,
}
impl Visitor {
    fn event(&self) -> [u8; 24] {
        let mut data = [0; 24];
        for (i, v) in [
            1,
            self.profile,
            self.number,
            self.hunger,
            self.joy,
            self.money,
        ]
        .into_iter()
        .enumerate()
        {
            data[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        data
    }
}
// Native real OS randomness, same unbiased source weighted/range distribution.
// No input, seed, caller supplied draw, fixture guest, or alternate entropy.
// A bounded entropy failure refuses the ephemeral tick, never invents data.
fn uniform_below(bound: u32) -> Result<u32, StoreError> {
    if bound == 0 {
        return Err(StoreError::InvalidRecord);
    }
    let span = 1u64 << 32;
    let limit = span - span % u64::from(bound);
    for _ in 0..16 {
        let mut draw = [0; 4];
        getrandom::fill(&mut draw).map_err(|_| StoreError::Unavailable)?;
        let value = u64::from(u32::from_le_bytes(draw));
        if value < limit {
            return Ok((value % u64::from(bound)) as u32);
        }
    }
    Err(StoreError::Unavailable)
}
fn inclusive(min: i32, max: i32) -> Result<i32, StoreError> {
    let width = max
        .checked_sub(min)
        .and_then(|v| v.checked_add(1))
        .and_then(|v| u32::try_from(v).ok())
        .filter(|&v| v > 0)
        .ok_or(StoreError::InvalidRecord)?;
    min.checked_add(uniform_below(width)? as i32)
        .ok_or(StoreError::InvalidRecord)
}
fn spawn(number: i32) -> Result<Visitor, StoreError> {
    let total = TABLE.iter().map(|row| row[1] as u32).sum();
    let mut roll = uniform_below(total)?;
    let mut chosen = None;
    for row in &TABLE {
        let weight = row[1] as u32;
        if roll < weight {
            chosen = Some(row);
            break;
        }
        roll -= weight;
    }
    let row = chosen.ok_or(StoreError::InvalidRecord)?;
    Ok(Visitor {
        profile: row[0],
        number,
        hunger: inclusive(row[5], row[6])?,
        joy: inclusive(row[9], row[10])?,
        money: inclusive(row[2], row[3])?,
    })
}

struct Active {
    owner: Identity,
    profile: ExactProfile,
    physical: NativeAccountSnapshot,
    due: i64,
}
#[derive(Default)]
pub(super) struct Market {
    // Separate connection-owned field from A091 State. Existing State is
    // reset on successful C4/C7; this counter follows source Clock03.
    last_actor: Option<(String, u16)>,
    active: Option<Active>,
    next_number: i32,
    first: Option<Visitor>,
}
impl Market {
    /// Actual confirmed closed display pulse or genuine C7 retirement only.
    /// Never config read. Source UnregisterOnline clears view/deadline/guest
    /// but retains the same actor counter; new actual socket is Default.
    pub(super) fn clear_confirmed_view(&mut self) {
        self.active = None;
        self.first = None;
    }
    /// Future actual successful C4 post-binding identity. Even a new
    /// selected actor who never enters has a distinct source clock.
    /// Invalid/failed or partial C4 must not call this hook.
    pub(super) fn observe_verified_selection(&mut self, identity: &Identity) {
        self.clear_confirmed_view();
        let actor = (identity.binding.account.clone(), identity.binding.character);
        if self.last_actor.as_ref() != Some(&actor) {
            self.next_number = 0;
            self.last_actor = Some(actor);
        }
    }
    pub(super) fn has_verified_actor(&self) -> bool {
        self.last_actor.is_some()
    }

    /// Already known durable A091 entry, existing A091 current market
    /// obligation armed by that actual commit, same full shown profile.
    /// Future caller invokes only after existing complete final current
    /// owner/profile/physical/doc checks, before N1940/ACK publication.
    pub(super) fn start_after_commit(
        &mut self,
        session: &Session,
        services: &Services,
        state: &State,
        committed: &CommittedEntry,
    ) -> io::Result<bool> {
        if committed.profile.kind != Kind::Active
            || state.visitor_due_unverified
            || !state.shown.as_ref().is_some_and(|shown| {
                shown.identity == committed.identity && shown.profile == committed.profile
            })
        {
            return Ok(false);
        }
        let Some(row) = session.selected.as_ref() else {
            return Ok(false);
        };
        let actor = (row.account_id.clone(), row.id);
        // A true current selection marker must have already bound this
        // clock. Entry does not implicitly reset a prior actor.
        if self.last_actor.as_ref() != Some(&actor) {
            return Ok(false);
        }
        let Some((owner, due)) = state.market.as_ref() else {
            return Ok(false);
        };
        if owner != &committed.identity
            || !current(session, services, &committed.profile, row, owner, false)?
        {
            return Ok(false);
        }
        let Some(physical) =
            checked_optional_snapshot(session, services, row, &owner.binding).map_err(db)?
        else {
            return Ok(false);
        };
        if !same_physical(&physical, &committed.snapshot)
            || services.store.load_journey_document().ok().as_ref() != Some(&committed.saved)
            || !current(session, services, &committed.profile, row, owner, false)?
        {
            return Ok(false);
        }
        if let Some(active) = self.active.as_ref() {
            return Ok(active.owner == committed.identity
                && active.profile == committed.profile
                && active.due == *due
                && same_physical(&active.physical, &committed.snapshot));
        }
        if committed.server_seconds.checked_add(INTERVAL) != Some(*due) {
            return Ok(false);
        }
        // Source exact current selected default owner book, no subsequent
        // trip or other stage, no source state import.
        if !committed
            .saved
            .document
            .as_ref()
            .and_then(|doc| doc.get("Festivals"))
            .and_then(|f| f.get(&row.account_id))
            .is_some_and(|book| {
                book["Town601"]["Version"].as_i64() == Some(1)
                    && pixel_entry::exact_entered_archive(book, owner.day)
            })
        {
            return Ok(false);
        }
        self.active = Some(Active {
            owner: owner.clone(),
            profile: committed.profile.clone(),
            physical,
            due: *due,
        });
        Ok(true)
    }
    /// Actual C1715 only, after existing A091 ready pulse has identified
    /// its real due obligation. Gate on the exact same active current
    /// profile and established own actual shown marker. Invalid/mixed or
    /// config-only close/reopen cannot reset the prior deadline.
    ///
    /// One natural first visitor only. Preserve A091's due mutation block
    /// even after success; no second tick, guest-dependent entry, future
    /// sales, removal or panel overlay is registered by this candidate.
    pub(super) fn tick_first_actual_ready(
        &mut self,
        writer: &mut SharedWriter,
        session: &Session,
        services: &Services,
        state: &State,
    ) -> io::Result<bool> {
        let Some(active) = self.active.as_ref() else {
            return Ok(false);
        };
        let now = now_seconds(services)?;
        if now < active.due
            || self.next_number != 0
            || self.first.is_some()
            || !state.visitor_due_unverified
            || !state
                .market
                .as_ref()
                .is_some_and(|(owner, due)| owner == &active.owner && *due == active.due)
            || !state.shown.as_ref().is_some_and(|shown| {
                shown.identity == active.owner && shown.profile == active.profile
            })
        {
            return Ok(false);
        }
        let Some(initial) = profile(services)? else {
            return Ok(false);
        };
        let Some(row) = session.selected.as_ref() else {
            return Ok(false);
        };
        if initial != active.profile
            || initial.kind != Kind::Active
            || day(now)? != active.owner.day
            || !current(session, services, &initial, row, &active.owner, false)?
        {
            return Ok(false);
        }
        let shared = services
            .auction
            .lock()
            .map_err(|_| io::Error::other("pixel auction cache"))?;
        let pending = services
            .pending_mail_headers
            .lock()
            .map_err(|_| io::Error::other("pixel mail cache"))?;
        if !pending.is_empty() {
            return Ok(false);
        }
        let Ok(saved) = services.store.load_journey_document() else {
            return Ok(false);
        };
        if !cache_equal(&saved, &shared)
            || !saved
                .document
                .as_ref()
                .and_then(|doc| doc.get("Festivals"))
                .and_then(|f| f.get(&row.account_id))
                .is_some_and(|book| pixel_entry::exact_entered_archive(book, active.owner.day))
            || pixel_entry::projection(&saved, &row.account_id, active.owner.day)
                .map_err(db)?
                .is_none()
        {
            return Ok(false);
        }
        let Some(physical) =
            checked_optional_snapshot(session, services, row, &active.owner.binding).map_err(db)?
        else {
            return Ok(false);
        };
        if !same_physical(&physical, &active.physical)
            || !current(session, services, &initial, row, &active.owner, false)?
        {
            return Ok(false);
        }
        // Real entropy only after the actual current owner and due proof;
        // source default Hall capacity three, only first number1 permitted.
        let newcomer = spawn(1).map_err(db)?;
        if !current(session, services, &initial, row, &active.owner, false)?
            || services.store.load_journey_document().ok().as_ref() != Some(&saved)
        {
            return Ok(false);
        }
        let Some(fresh) =
            checked_optional_snapshot(session, services, row, &active.owner.binding).map_err(db)?
        else {
            return Ok(false);
        };
        if !same_physical(&fresh, &physical)
            || !current(session, services, &initial, row, &active.owner, false)?
        {
            return Ok(false);
        }
        let body = newcomer.event();
        // Adopt even if wire write fails (transport must retire); never
        // silently retry entropy/publication or create a duplicate guest.
        self.next_number = 1;
        self.first = Some(newcomer);
        writer.write_packet(
            MessageKey {
                class: 0,
                opcode: 1941,
            },
            &body,
            false,
        )?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_default_source_table_is_finite_and_weighted() {
        assert_eq!(TABLE.len(), 10);
        assert_eq!(TABLE.iter().map(|row| row[1]).sum::<i32>(), 1000);
        assert_eq!(CAPACITY, 3);
        assert_eq!(INTERVAL, 10);
        for (i, row) in TABLE.iter().enumerate() {
            assert_eq!(row[0], 1002 + i as i32);
            assert_eq!(row[1], 100);
            assert_eq!((row[5], row[6], row[9], row[10]), (100, 200, 100, 500));
            let expected = if matches!(row[0], 1003 | 1006 | 1010) {
                (1000, 1500)
            } else {
                (500, 1000)
            };
            assert_eq!((row[2], row[3]), expected);
        }
        // No fabricated customer, RNG draw or positive owner witness.
    }
}
