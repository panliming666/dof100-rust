//! CAP-STG-03: immutable current-role five-piece stage-set preview only.
//! This is a product policy, not a historical eligibility catalog.
//! No inventory mutation, authorization, deletion, receipt, or runtime adapter.

use crate::{AccountId, CharacterId, ItemId, NativeBagView, native_stage_nonweapon_metadata};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StageSet {
    Lv86,
    Lv90,
}

impl StageSet {
    pub const fn templates(self) -> [u32; 5] {
        match self {
            Self::Lv86 => [100070158, 100170142, 100120151, 100220137, 100270134],
            Self::Lv90 => [100070550, 100170518, 100120543, 100220518, 100270514],
        }
    }
    const fn source_level(self) -> u8 {
        match self {
            Self::Lv86 => 85,
            Self::Lv90 => 90,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct SnapshotIdentity {
    pub account: AccountId,
    pub role: CharacterId,
    pub revision: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PeriodObservation {
    Permanent,
    ExpiresAt(i64),
    Rental,
    Unknown,
}

/// Source-derived summary, not a transferred or generated craft record.
/// Additional fields remain in the borrowed typed original observation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CraftFields {
    pub source_item: ItemId,
    pub upgrade: i32,
    pub amplification_type: i32,
    pub amplification_value: i32,
    pub forge: u8,
    pub enchant_card: u32,
    pub enchant_stage: u8,
    pub reinforce11: i32,
    pub reinforce12: i32,
}

/// A future adapter must distinguish a verified absent record from a missing,
/// malformed or unknown observation. C is that caller's existing typed craft
/// record; the preview neither stores, serializes nor reconstructs it.
pub enum CraftObservation<'a, C: ?Sized> {
    Absent,
    Recorded {
        fields: CraftFields,
        original: &'a C,
    },
    Unknown,
}

/// Exact observed metadata for one existing physical slot, tied to its
/// role and snapshot. Not an ownership or current-player capability.
pub struct PieceObservation<'a, C: ?Sized> {
    pub snapshot: SnapshotIdentity,
    pub slot: u16,
    pub item: ItemId,
    pub quantity: u64,
    pub equipped: bool,
    pub period: PeriodObservation,
    pub craft: CraftObservation<'a, C>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanError {
    InvalidView,
    InvalidSelection,
    Missing,
    WrongStage,
    InvalidInstance,
    Equipped,
    Locked,
    Period,
    UnknownCraft,
    SourceMetadata,
}

/// Immutable instance preimages in product-template order. There is no
/// fabricated persistent serial: slot identity is bound to the original
/// exact role and snapshot revision. Not a true-commit receipt.
pub struct StageSetPlan<'a, C: ?Sized> {
    stage: StageSet,
    snapshot: SnapshotIdentity,
    pieces: [&'a PieceObservation<'a, C>; 5],
}

impl<'a, C: ?Sized> StageSetPlan<'a, C> {
    pub fn stage(&self) -> StageSet {
        self.stage
    }
    pub fn snapshot(&self) -> SnapshotIdentity {
        self.snapshot
    }
    pub fn pieces(&self) -> &[&'a PieceObservation<'a, C>; 5] {
        &self.pieces
    }
}

/// The current adapter must independently verify actual current ownership,
/// legal physical bag slots, full metadata and revision before supplying
/// observations. This function validates consistency only. It cannot prove
/// actual possession from an arbitrary caller-created NativeBagView.
///
/// It is deliberately separate from a future real commit receipt, and has
/// no mutation/application entry, even if every check succeeds.
pub fn preview<'a, C: ?Sized>(
    current: SnapshotIdentity,
    bag: &'a NativeBagView,
    stage: StageSet,
    selected_slots: [u16; 5],
    observations: &'a [PieceObservation<'a, C>],
    now: i64,
) -> Result<StageSetPlan<'a, C>, PlanError> {
    if current.account != bag.owner()
        || current.role != bag.character()
        || current.revision != bag.revision()
        || current.revision == 0
        || now <= 0
    {
        return Err(PlanError::InvalidView);
    }
    if selected_slots
        .iter()
        .copied()
        .collect::<BTreeSet<_>>()
        .len()
        != 5
    {
        return Err(PlanError::InvalidSelection);
    }
    if observations.len() != 5 {
        return Err(PlanError::Missing);
    }
    let mut seen = BTreeSet::new();
    for p in observations {
        if p.snapshot != current || !seen.insert(p.slot) || !selected_slots.contains(&p.slot) {
            return Err(PlanError::InvalidView);
        }
    }
    let templates = stage.templates();
    let source_parts = [13, 12, 15, 14, 16];
    let mut found = [None; 5];
    for slot in selected_slots {
        let p = observations
            .iter()
            .find(|p| p.slot == slot)
            .ok_or(PlanError::Missing)?;
        let (row, locked, position_open) =
            bag.observed_stage_slot(slot).ok_or(PlanError::Missing)?;
        if row.item != p.item || row.quantity != p.quantity || p.quantity != 1 {
            return Err(PlanError::InvalidInstance);
        }
        let idx = templates
            .iter()
            .position(|id| u64::from(*id) == p.item.get())
            .ok_or(PlanError::WrongStage)?;
        if found[idx].is_some() {
            return Err(PlanError::InvalidInstance);
        }
        // Descriptive verified source metadata, not a wear/economic rule.
        if native_stage_nonweapon_metadata::metadata(stage.source_level(), templates[idx])
            .is_none_or(|m| m.source_slot != source_parts[idx] || m.raw_rarity != 4)
        {
            return Err(PlanError::SourceMetadata);
        }
        if p.equipped {
            return Err(PlanError::Equipped);
        }
        if !position_open {
            return Err(PlanError::InvalidInstance);
        }
        if locked {
            return Err(PlanError::Locked);
        }
        match p.period {
            PeriodObservation::Permanent => {}
            PeriodObservation::ExpiresAt(t) if t > now => {}
            _ => return Err(PlanError::Period),
        }
        match &p.craft {
            CraftObservation::Unknown => return Err(PlanError::UnknownCraft),
            CraftObservation::Recorded { fields, .. } if fields.source_item != p.item => {
                return Err(PlanError::UnknownCraft);
            }
            _ => {}
        }
        found[idx] = Some(p);
    }
    let [Some(a), Some(b), Some(c), Some(d), Some(e)] = found else {
        return Err(PlanError::Missing);
    };
    Ok(StageSetPlan {
        stage,
        snapshot: current,
        pieces: [a, b, c, d, e],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NativeStack;

    const SLOTS: [u16; 5] = [9, 10, 11, 12, 13];
    struct OriginalCraft {
        other_observed: bool,
    }
    static ORIGINAL: OriginalCraft = OriginalCraft {
        other_observed: true,
    };

    fn current() -> SnapshotIdentity {
        SnapshotIdentity {
            account: AccountId::new(1).unwrap(),
            role: CharacterId::new(7).unwrap(),
            revision: 19,
        }
    }

    fn pieces(stage: StageSet) -> [PieceObservation<'static, OriginalCraft>; 5] {
        let ids = stage.templates();
        std::array::from_fn(|i| PieceObservation {
            snapshot: current(),
            slot: SLOTS[i],
            item: ItemId::new(u64::from(ids[i])).unwrap(),
            quantity: 1,
            equipped: false,
            period: PeriodObservation::Permanent,
            craft: CraftObservation::Absent,
        })
    }

    fn bag(pieces: &[PieceObservation<'_, OriginalCraft>], locks: &[u16]) -> NativeBagView {
        let who = current();
        NativeBagView::new(
            who.account,
            who.role,
            who.revision,
            0,
            pieces
                .iter()
                .map(|p| NativeStack {
                    slot: p.slot,
                    item: p.item,
                    quantity: p.quantity,
                })
                .collect(),
            locks.iter().copied(),
        )
        .unwrap()
    }

    #[test]
    fn exact_both_sets_and_borrowed_original_craft() {
        assert_eq!(
            StageSet::Lv86.templates(),
            [100070158, 100170142, 100120151, 100220137, 100270134]
        );
        assert_eq!(
            StageSet::Lv90.templates(),
            [100070550, 100170518, 100120543, 100220518, 100270514]
        );
        for stage in [StageSet::Lv86, StageSet::Lv90] {
            let mut p = pieces(stage);
            let fields = CraftFields {
                source_item: p[2].item,
                upgrade: 10,
                amplification_type: 2,
                amplification_value: 9,
                forge: 0,
                enchant_card: 123,
                enchant_stage: 1,
                reinforce11: 1,
                reinforce12: 0,
            };
            p[2].craft = CraftObservation::Recorded {
                fields,
                original: &ORIGINAL,
            };
            p[4].period = PeriodObservation::ExpiresAt(101);
            let view = bag(&p, &[]);
            let unchanged = view.clone();
            let plan = preview(current(), &view, stage, [13, 10, 9, 12, 11], &p, 100).unwrap();
            assert!(plan.stage() == stage && plan.snapshot() == current());
            for (i, row) in plan.pieces().iter().enumerate() {
                assert!(std::ptr::eq(*row, &p[i]));
            }
            assert!(
                matches!(&plan.pieces()[2].craft, CraftObservation::Recorded { fields: found, original } if *found==fields && original.other_observed && std::ptr::eq(*original,&ORIGINAL))
            );
            assert!(view == unchanged);
        }
    }

    #[test]
    fn rejects_wrong_current_role_snapshot_or_changed_physical_slot() {
        let p = pieces(StageSet::Lv86);
        let view = bag(&p, &[]);
        let stage = StageSet::Lv86;
        let mut who = current();
        who.role = CharacterId::new(8).unwrap();
        assert_eq!(
            preview(who, &view, stage, SLOTS, &p, 100).err(),
            Some(PlanError::InvalidView)
        );
        who = current();
        who.account = AccountId::new(2).unwrap();
        assert_eq!(
            preview(who, &view, stage, SLOTS, &p, 100).err(),
            Some(PlanError::InvalidView)
        );
        who = current();
        who.revision = 20;
        assert_eq!(
            preview(who, &view, stage, SLOTS, &p, 100).err(),
            Some(PlanError::InvalidView)
        );
        let mut q = pieces(stage);
        q[4].snapshot.revision = 18;
        assert_eq!(
            preview(current(), &view, stage, SLOTS, &q, 100).err(),
            Some(PlanError::InvalidView)
        );
        let mut q = pieces(stage);
        q[4].snapshot.role = CharacterId::new(8).unwrap();
        assert_eq!(
            preview(current(), &view, stage, SLOTS, &q, 100).err(),
            Some(PlanError::InvalidView)
        );
        let mut q = pieces(stage);
        q[4].quantity = 2;
        assert_eq!(
            preview(current(), &view, stage, SLOTS, &q, 100).err(),
            Some(PlanError::InvalidInstance)
        );
        let changed = bag(&q, &[]);
        assert_eq!(
            preview(current(), &changed, stage, SLOTS, &q, 100).err(),
            Some(PlanError::InvalidInstance)
        );
        let missing = bag(&p[..4], &[]);
        assert_eq!(
            preview(current(), &missing, stage, SLOTS, &p, 100).err(),
            Some(PlanError::Missing)
        );
    }

    #[test]
    fn rejects_missing_repeat_mixed_and_invalid_equipment_bag_position() {
        let stage = StageSet::Lv86;
        let p = pieces(stage);
        let view = bag(&p, &[]);
        assert_eq!(
            preview(current(), &view, stage, SLOTS, &p[..4], 100).err(),
            Some(PlanError::Missing)
        );
        assert_eq!(
            preview(current(), &view, stage, [9, 10, 11, 12, 12], &p, 100).err(),
            Some(PlanError::InvalidSelection)
        );
        assert_eq!(
            preview(current(), &view, StageSet::Lv90, SLOTS, &p, 100).err(),
            Some(PlanError::WrongStage)
        );
        let mut q = pieces(stage);
        q[4].item = q[0].item;
        let repeated = bag(&q, &[]);
        assert_eq!(
            preview(current(), &repeated, stage, SLOTS, &q, 100).err(),
            Some(PlanError::InvalidInstance)
        );
        let mut q = pieces(stage);
        q[4].slot = 65;
        let wrong_tab = bag(&q, &[]);
        assert_eq!(
            preview(current(), &wrong_tab, stage, [9, 10, 11, 12, 65], &q, 100).err(),
            Some(PlanError::InvalidInstance)
        );
        let mut q = pieces(stage);
        q[4].slot = 41;
        let unopened = bag(&q, &[]);
        assert_eq!(
            preview(current(), &unopened, stage, [9, 10, 11, 12, 41], &q, 100).err(),
            Some(PlanError::InvalidInstance)
        );
        let who = current();
        let opened = NativeBagView::new(
            who.account,
            who.role,
            who.revision,
            8,
            q.iter()
                .map(|p| NativeStack {
                    slot: p.slot,
                    item: p.item,
                    quantity: p.quantity,
                })
                .collect(),
            [],
        )
        .unwrap();
        assert!(preview(current(), &opened, stage, [9, 10, 11, 12, 41], &q, 100).is_ok());
        let mut q = pieces(stage);
        q[4].slot = 9;
        assert_eq!(
            preview(current(), &view, stage, SLOTS, &q, 100).err(),
            Some(PlanError::InvalidView)
        );
    }

    #[test]
    fn rejects_locked_equipped_expired_rental_and_unknown_metadata() {
        let stage = StageSet::Lv90;
        let p = pieces(stage);
        let locked = bag(&p, &[9]);
        assert_eq!(
            preview(current(), &locked, stage, SLOTS, &p, 100).err(),
            Some(PlanError::Locked)
        );
        let view = bag(&p, &[]);
        let mut q = pieces(stage);
        q[0].equipped = true;
        assert_eq!(
            preview(current(), &view, stage, SLOTS, &q, 100).err(),
            Some(PlanError::Equipped)
        );
        for period in [
            PeriodObservation::ExpiresAt(99),
            PeriodObservation::ExpiresAt(100),
            PeriodObservation::Rental,
            PeriodObservation::Unknown,
        ] {
            let mut q = pieces(stage);
            q[0].period = period;
            assert_eq!(
                preview(current(), &view, stage, SLOTS, &q, 100).err(),
                Some(PlanError::Period)
            );
        }
        let mut q = pieces(stage);
        q[0].craft = CraftObservation::Unknown;
        assert_eq!(
            preview(current(), &view, stage, SLOTS, &q, 100).err(),
            Some(PlanError::UnknownCraft)
        );
        let mut q = pieces(stage);
        q[0].craft = CraftObservation::Recorded {
            fields: CraftFields {
                source_item: q[1].item,
                upgrade: 0,
                amplification_type: 0,
                amplification_value: 0,
                forge: 0,
                enchant_card: 0,
                enchant_stage: 0,
                reinforce11: 0,
                reinforce12: 0,
            },
            original: &ORIGINAL,
        };
        assert_eq!(
            preview(current(), &view, stage, SLOTS, &q, 100).err(),
            Some(PlanError::UnknownCraft)
        );
    }
}
