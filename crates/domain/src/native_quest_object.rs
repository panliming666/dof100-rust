//! Closed candidate for the verified native quest 3425 object completion.
//!
//! This is not an object-report handler or a grant API. All observations are
//! supplied by a trusted server boundary; no field is proof from a client.
//! The actual role storage and C39 entry/lifecycle are not connected here.

use crate::native_quest_steps::{ChildEligibility, MapStepEntry, child_eligibility, next_step};

pub const PARENT: u16 = 3347;
pub const CHILD: u16 = 3425;
pub const NEXT: u16 = 3426;
pub const DUNGEON: u32 = 61;
pub const MAZE: u8 = 5;
pub const FIRST_ROOM: u32 = 76330;
pub const TARGET_ROOM: u32 = 76331;
pub const OBJECT_CODE: u32 = 109001851;
pub const GOLD: i32 = 3132;

/// Current route and role from authoritative server state, not request data.
/// The narrow verified case is ordinary difficulty 0, before settlement.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObjectStepSnapshot {
    pub entry: MapStepEntry,
    pub chain: u16,
    pub dungeon: u32,
    pub maze: u8,
    pub map: u32,
    pub difficulty: u8,
    pub level: u8,
    pub job: u8,
    pub growth: u8,
    pub current_player: bool,
    pub loaded: bool,
    pub alive: bool,
    pub admitted_route_matches: bool,
    pub settlement_published: bool,
    pub already_destroyed: bool,
    /// Original eligibility including role prerequisites and active objective
    /// validation must independently have been established by the server.
    pub native_eligibility_validated: bool,
    pub gold: i32,
}

/// A validated original object observation bound to the real entry and map.
/// Never construct this from an arbitrary client report or from the object ID
/// alone; the C39 envelope and original live-object conditions must hold.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VerifiedObjectStep {
    pub entry: MapStepEntry,
    pub chain: u16,
    pub dungeon: u32,
    pub maze: u8,
    pub map: u32,
    pub difficulty: u8,
    pub object_code: u32,
    pub original_object_validated: bool,
}

/// A narrow delta, not a persisted role or transport message. Unrelated
/// active/completed records, inventory and EXP are deliberately not returned.
/// The future service must revalidate the expected snapshot/version and
/// atomically commit the child, next step, wallet, and replay protection.
/// N14 may publish only the actual committed absolute wallet, not this plan.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObjectStepCandidate {
    pub entry: MapStepEntry,
    pub retained_parent: u16,
    pub completed_child: u16,
    pub remove_active_child: u16,
    pub append_active_child: u16,
    pub expected_gold: i32,
    pub gold_after: i32,
}

pub fn plan_object_step(
    snapshot: ObjectStepSnapshot,
    proof: VerifiedObjectStep,
    active: &[u16],
    completed: &[u16],
) -> Option<ObjectStepCandidate> {
    if !snapshot.current_player
        || !snapshot.loaded
        || !snapshot.alive
        || !snapshot.admitted_route_matches
        || snapshot.settlement_published
        || snapshot.already_destroyed
        || !snapshot.native_eligibility_validated
        || !proof.original_object_validated
        || proof.entry != snapshot.entry
        || proof.chain != snapshot.chain
        || proof.dungeon != snapshot.dungeon
        || proof.maze != snapshot.maze
        || proof.map != snapshot.map
        || proof.difficulty != snapshot.difficulty
        || snapshot.chain != CHILD
        || snapshot.dungeon != DUNGEON
        || snapshot.maze != MAZE
        || snapshot.map != TARGET_ROOM
        || snapshot.difficulty != 0
        || snapshot.level != 48
        || snapshot.job != 0
        || snapshot.growth != 0
        || proof.object_code != OBJECT_CODE
        || snapshot.gold < 0
        || !completed.contains(&3332)
        || !completed.contains(&3346)
        || active.iter().filter(|&&id| id == PARENT).count() != 1
        || active.iter().filter(|&&id| id == CHILD).count() != 1
        || active.contains(&NEXT)
        || completed.contains(&NEXT)
        || child_eligibility(CHILD, active, completed) != ChildEligibility::Eligible
    {
        return None;
    }

    let gold_after = snapshot.gold.checked_add(GOLD)?;
    let mut after_completed = completed.to_vec();
    after_completed.push(CHILD);
    if next_step(PARENT, &after_completed) != Some(NEXT) {
        return None;
    }

    Some(ObjectStepCandidate {
        entry: snapshot.entry,
        retained_parent: PARENT,
        completed_child: CHILD,
        remove_active_child: CHILD,
        append_active_child: NEXT,
        expected_gold: snapshot.gold,
        gold_after,
    })
}
