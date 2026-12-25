//! Closed DGN3 ordinary first confirmed room death starter wear candidate.
//! No event authority, RNG generation, asset write, repair, or reply.
use crate::{
    native_birth_item_ledger::{BirthEquipmentInstance, BirthEquipmentPosition as Position},
    native_early_story3145::{
        ActorObservation, CurrentRoomObservation, ObservationError, hostile_membership, room,
    },
    native_fresh_role::NativeFreshRoleProfile,
    native_starter_equipment::{StarterWearSlot, starter_equipment_metadata},
    native_starter_move::StarterMoveScope,
};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeDgn3WearScope {
    pub role_revision: u64,
    pub assets: StarterMoveScope,
}

/// Explicit independent original RNG samples. A successful armor draw
/// requires a separate original internal-part sample 12..=16.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeDgn3WearDraw {
    pub weapon: u8,
    pub armor: u8,
    pub armor_part: Option<u8>,
}

/// All fields are observations of the current trusted run. They do not
/// prove a client death, produce randomness, or establish entitlement.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeDgn3WearRequest {
    pub scope: NativeDgn3WearScope,
    pub room: CurrentRoomObservation,
    pub actor: ActorObservation,
    pub first_confirmed_actor_death: Option<bool>,
    pub preceding_room_deaths: Option<u16>,
    pub scene_removal: Option<bool>,
    pub alive: Option<bool>,
    pub settlement_started: Option<bool>,
    pub settlement_published: Option<bool>,
    pub acceleration_active: Option<bool>,
    pub draw: Option<NativeDgn3WearDraw>,
}

pub struct NativeDgn3WearObservation<'a> {
    pub scope: NativeDgn3WearScope,
    pub profile: &'a NativeFreshRoleProfile,
    /// True only for a complete known current role containing precisely
    /// the six starter instances and no other worn items or unknown records.
    pub complete_starter_only: bool,
    pub instances: &'a [BirthEquipmentInstance],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeDgn3WearError {
    Route(ObservationError),
    WrongScope,
    UnknownFacts,
    Ineligible,
    UnsupportedCareer,
    IncompleteEquipment,
    InvalidInstance,
    InvalidPosition,
    InvalidDurability,
    InvalidDraw,
    RevisionOverflow,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeDgn3WearChange {
    pub before: BirthEquipmentInstance,
    pub canonical_key: u32,
    pub after_durability: u16,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeDgn3WearPlan {
    pub scope: NativeDgn3WearScope,
    pub map: u32,
    /// True when these are the first room-death draws, even if no write.
    pub attempted: bool,
    pub changes: Vec<NativeDgn3WearChange>,
}

/// Per room, not per kill. Original C39 updates the killed-set and only
/// attempts wear for the first confirmed non-scene-removal actor death.
/// Validate all six current identities even when there is no wear.
/// A lock does not exempt worn gear from original combat wear.
pub fn plan_native_dgn3_starter_wear(
    observed: &NativeDgn3WearObservation<'_>,
    request: NativeDgn3WearRequest,
) -> Result<NativeDgn3WearPlan, NativeDgn3WearError> {
    use NativeDgn3WearError as E;
    hostile_membership(request.room, request.actor).map_err(E::Route)?;
    if observed.scope != request.scope
        || observed.scope.assets.owner != request.room.entry.account
        || observed.scope.assets.character != request.room.entry.character
    {
        return Err(E::WrongScope);
    }
    let (
        Some(first_actor),
        Some(prior),
        Some(removal),
        Some(alive),
        Some(started),
        Some(published),
        Some(acceleration),
    ) = (
        request.first_confirmed_actor_death,
        request.preceding_room_deaths,
        request.scene_removal,
        request.alive,
        request.settlement_started,
        request.settlement_published,
        request.acceleration_active,
    )
    else {
        return Err(E::UnknownFacts);
    };
    if !first_actor || removal || !alive || started || published || acceleration {
        return Err(E::Ineligible);
    }
    let room = room(
        request.room.quest,
        request.room.dungeon,
        request.room.maze,
        request.room.map,
    )
    .ok_or(E::Route(ObservationError::WrongMap))?;
    if usize::from(prior) >= room.actors.iter().filter(|actor| actor.hostile).count() {
        return Err(E::Ineligible);
    }
    let attempted = prior == 0;
    let changes = plan_starter_wear_changes(
        observed.profile,
        observed.complete_starter_only,
        observed.instances,
        attempted,
        request.draw,
    )?;
    Ok(NativeDgn3WearPlan {
        scope: request.scope,
        map: request.room.map,
        attempted,
        changes,
    })
}

/// Shared deterministic six-instance candidate, after a route-specific
/// owner/event gate. This helper never proves a death or creates RNG.
pub(crate) fn plan_starter_wear_changes(
    profile: &NativeFreshRoleProfile,
    complete_starter_only: bool,
    instances: &[BirthEquipmentInstance],
    attempted: bool,
    draw: Option<NativeDgn3WearDraw>,
) -> Result<Vec<NativeDgn3WearChange>, NativeDgn3WearError> {
    use NativeDgn3WearError as E;
    let starter = profile.starter_equipment();
    if (starter.job(), starter.branch()) != (9, 0) {
        return Err(E::UnsupportedCareer);
    }
    if !complete_starter_only || instances.len() != 6 {
        return Err(E::IncompleteEquipment);
    }
    let mut identities = BTreeSet::new();
    let mut positions = BTreeSet::new();
    for row in instances {
        let index = usize::try_from(row.local_id.get() - 1).map_err(|_| E::InvalidInstance)?;
        let expected = starter.rows().get(index).ok_or(E::InvalidInstance)?;
        let template = u32::try_from(row.item.get()).map_err(|_| E::InvalidInstance)?;
        let metadata = starter_equipment_metadata(template).ok_or(E::InvalidInstance)?;
        if expected.metadata != metadata
            || row.quantity != 1
            || row.attributes != expected.attributes
            || !identities.insert(row.local_id)
        {
            return Err(E::InvalidInstance);
        }
        let key = match row.position {
            Position::Worn(slot) if slot == metadata.slot => {
                65536 + u32::from(slot.internal_slot())
            }
            Position::Bag(slot @ 9..=40) => u32::from(slot),
            _ => return Err(E::InvalidPosition),
        };
        if !positions.insert(key) {
            return Err(E::InvalidPosition);
        }
        if row.current_durability > metadata.max_durability || metadata.max_durability == 0 {
            return Err(E::InvalidDurability);
        }
    }

    if !attempted {
        if draw.is_some() {
            return Err(E::InvalidDraw);
        }
        return Ok(Vec::new());
    }
    let draw = draw.ok_or(E::UnknownFacts)?;
    if draw.weapon >= 12
        || draw.armor >= 18
        || (draw.armor == 0 && !matches!(draw.armor_part, Some(12..=16)))
        || (draw.armor != 0 && draw.armor_part.is_some())
    {
        return Err(E::InvalidDraw);
    }
    let mut changes = Vec::new();
    for row in instances {
        let Position::Worn(slot) = row.position else {
            continue;
        };
        let part = slot.internal_slot();
        let selected = if slot == StarterWearSlot::Weapon {
            draw.weapon == 0
        } else {
            draw.armor_part == Some(part)
        };
        if selected && row.current_durability > 0 {
            changes.push(NativeDgn3WearChange {
                before: *row,
                canonical_key: 65536 + u32::from(part),
                after_durability: row.current_durability - 1,
            });
        }
    }
    Ok(changes)
}
