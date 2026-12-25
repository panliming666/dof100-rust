//! Pure hypothetical personal-material layout comparison; no storage or role.

use crate::native_material_sort::{NATIVE_SORT_MERGE_MATERIALS, NATIVE_SORT_MERGE_STACK_LIMIT};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SyntheticPlainMaterial {
    pub template: u32,
    pub quantity: u64,
}

/// Every position in the artificial layout must be described. Unknown or
/// protected observations cannot be interpreted as empty or movable positions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyntheticCargoPosition {
    ExplicitEmpty,
    PlainTriple(SyntheticPlainMaterial),
    Unknown,
    Protected,
    Locked,
}

/// Comparison of the whole artificial layout; not a write or an action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyntheticPersonalCargoComparison {
    pub before: Vec<SyntheticCargoPosition>,
    pub ordered: Vec<SyntheticCargoPosition>,
    pub has_difference: bool,
}

/// Only the independently verified four plain materials; original order zero
/// sorts by template and then old slot. No mixed/unknown layout is projected,
/// even where the original broader sort could retain protected rows.
pub fn compare_synthetic_personal_cargo(
    positions: &[SyntheticCargoPosition],
    order: u32,
) -> Option<SyntheticPersonalCargoComparison> {
    if order != 0 || positions.is_empty() || positions.len() > usize::from(u16::MAX) {
        return None;
    }
    let mut rows = Vec::new();
    for (index, &position) in positions.iter().enumerate() {
        match position {
            SyntheticCargoPosition::ExplicitEmpty => (),
            SyntheticCargoPosition::PlainTriple(row) => {
                if !NATIVE_SORT_MERGE_MATERIALS.contains(&row.template)
                    || !(1..=NATIVE_SORT_MERGE_STACK_LIMIT).contains(&row.quantity)
                {
                    return None;
                }
                rows.push((index, row));
            }
            _ => return None,
        }
    }
    rows.sort_unstable_by_key(|(index, row)| (row.template, *index));
    let mut compact: Vec<SyntheticPlainMaterial> = Vec::new();
    for (_, mut row) in rows {
        if let Some(previous) = compact
            .last_mut()
            .filter(|item| item.template == row.template)
        {
            let available = NATIVE_SORT_MERGE_STACK_LIMIT.checked_sub(previous.quantity)?;
            let moved = available.min(row.quantity);
            previous.quantity += moved;
            row.quantity -= moved;
        }
        if row.quantity > 0 {
            compact.push(row);
        }
    }
    let mut ordered: Vec<_> = compact
        .into_iter()
        .map(SyntheticCargoPosition::PlainTriple)
        .collect();
    ordered.resize(positions.len(), SyntheticCargoPosition::ExplicitEmpty);
    Some(SyntheticPersonalCargoComparison {
        before: positions.to_vec(),
        has_difference: ordered.as_slice() != positions,
        ordered,
    })
}
