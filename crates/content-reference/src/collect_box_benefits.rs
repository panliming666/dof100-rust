//! Pure six-number collection-box panel reference from accepted C#
//! 997f24698a39d48e2255490689b611549309528e, CollectBoxCN.Pvf.cs
//! blob b4bd658fdfeb6ab49d0147802cbaef679db46692, lines 14–85.
//! Positive slots retain source order; empty cells do not contribute.
//! The native panel derives these values from its selected group and item IDs.
//! These are not character base-stat additions or live inventory authority.

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CollectionBoxBonus {
    pub stats: u32,
    pub attack: u32,
    pub independent: u32,
    pub element: u32,
    pub resist: u32,
    pub fame: u32,
}

impl CollectionBoxBonus {
    const fn new(values: [u32; 6]) -> Self {
        Self {
            stats: values[0],
            attack: values[1],
            independent: values[2],
            element: values[3],
            resist: values[4],
            fame: values[5],
        }
    }
}

const EFFECTS: [CollectionBoxBonus; 12] = [
    CollectionBoxBonus::new([0, 0, 0, 0, 0, 0]),
    CollectionBoxBonus::new([6, 0, 0, 0, 0, 0]),
    CollectionBoxBonus::new([12, 0, 0, 0, 0, 0]),
    CollectionBoxBonus::new([0, 8, 12, 0, 0, 0]),
    CollectionBoxBonus::new([10, 0, 0, 0, 0, 0]),
    CollectionBoxBonus::new([0, 0, 0, 2, 0, 0]),
    CollectionBoxBonus::new([0, 12, 12, 0, 0, 0]),
    CollectionBoxBonus::new([0, 0, 0, 2, 2, 0]),
    CollectionBoxBonus::new([0, 10, 10, 0, 0, 15]),
    CollectionBoxBonus::new([10, 0, 0, 2, 0, 20]),
    CollectionBoxBonus::new([0, 5, 5, 0, 0, 8]),
    CollectionBoxBonus::new([5, 0, 0, 1, 0, 10]),
];

const LAYOUT: [&[(u32, usize)]; 13] = [
    &[],
    &[
        (10007322, 1),
        (10007327, 2),
        (10007332, 2),
        (10007323, 1),
        (10007328, 2),
        (10007333, 2),
        (10007324, 1),
        (10007329, 2),
        (10007334, 2),
        (10007325, 1),
        (10007330, 2),
        (10007335, 2),
        (10007326, 1),
        (10007331, 2),
        (10007336, 2),
    ],
    &[
        (10007548, 3),
        (10007549, 3),
        (10007550, 3),
        (10007551, 3),
        (10007552, 3),
        (10007553, 3),
        (10007554, 3),
        (10007555, 3),
        (10007556, 3),
        (10007557, 3),
        (10007558, 3),
        (10007559, 3),
    ],
    &[
        (490000282, 3),
        (490000289, 3),
        (490000288, 3),
        (490000281, 3),
        (490000287, 3),
        (490000286, 3),
        (490000283, 3),
        (490000285, 3),
        (490000284, 3),
        (490000290, 3),
        (490000280, 3),
    ],
    &[
        (490003861, 3),
        (490003862, 3),
        (490003863, 3),
        (490003864, 3),
        (490003865, 3),
        (490003866, 3),
        (490003867, 3),
        (490003868, 3),
        (490003869, 3),
    ],
    &[
        (490007148, 3),
        (490007147, 3),
        (490007146, 3),
        (490007150, 3),
        (490007149, 3),
        (490007151, 3),
        (490007144, 3),
        (490007145, 3),
        (490007143, 3),
    ],
    &[
        (490703256, 3),
        (490703264, 3),
        (490703257, 3),
        (490703261, 3),
        (490703258, 3),
        (490703263, 3),
        (490703260, 3),
        (490703262, 3),
        (490703259, 3),
    ],
    &[
        (490703779, 4),
        (490703784, 5),
        (490703780, 4),
        (490703785, 5),
        (490703781, 4),
        (490703786, 5),
        (490703782, 4),
        (490703787, 5),
        (490703783, 4),
        (490703788, 5),
    ],
    &[
        (490705309, 6),
        (490705314, 6),
        (490705310, 6),
        (490705307, 6),
        (490705306, 6),
        (490705308, 6),
        (490705312, 6),
        (490705313, 6),
        (490705311, 6),
    ],
    &[
        (490705984, 4),
        (490705985, 4),
        (490705986, 4),
        (490705987, 4),
        (490705988, 4),
        (490705989, 7),
        (490705990, 7),
        (490705991, 7),
        (490705992, 7),
        (490705993, 7),
    ],
    &[
        (490708048, 8),
        (490708049, 8),
        (490708050, 8),
        (490708047, 8),
        (490708046, 8),
        (490708053, 9),
        (490708054, 9),
        (490708055, 9),
        (490708057, 9),
        (490708056, 9),
    ],
    &[
        (490709189, 10),
        (490709193, 10),
        (490709190, 10),
        (490709191, 10),
        (490709192, 10),
        (490709194, 11),
        (490709195, 11),
        (490709196, 11),
        (490709198, 11),
        (490709197, 11),
    ],
    &[
        (490710450, 8),
        (490710448, 8),
        (490710449, 8),
        (490710451, 8),
        (490710452, 8),
        (490710456, 9),
        (490710457, 9),
        (490710455, 9),
        (490710453, 9),
        (490710454, 9),
    ],
];

/// Original positive slot observations: (template ID, effect index).
/// The slice excludes empty placeholders and is empty for unknown groups.
pub fn positive_slots(selected: u8) -> &'static [(u32, usize)] {
    LAYOUT
        .get(usize::from(selected))
        .copied()
        .unwrap_or_default()
}

/// Original static effect values, including the zero effect.
pub fn effect_bonus(effect: usize) -> Option<CollectionBoxBonus> {
    EFFECTS.get(effect).copied()
}

/// Six panel values for a supplied set of IDs; repeating an ID in the input
/// does not add another contribution. This does not inspect any live state.
pub fn observed_benefits(selected: u8, supplied_ids: &[u32]) -> CollectionBoxBonus {
    let mut bonus = CollectionBoxBonus::default();
    for &(id, effect) in positive_slots(selected) {
        if supplied_ids.contains(&id) {
            let add = EFFECTS[effect];
            bonus.stats += add.stats;
            bonus.attack += add.attack;
            bonus.independent += add.independent;
            bonus.element += add.element;
            bonus.resist += add.resist;
            bonus.fame += add.fame;
        }
    }
    bonus
}

/// Source Ordered (CollectBoxCN.Pvf.cs, lines 54–55) for a supplied ID set.
/// Retains positive slot order, not input order. Group zero is an empty
/// source layout; out-of-range groups have no source layout.
pub fn observed_ordered_ids(selected: u8, supplied_ids: &[u32]) -> Option<Vec<u32>> {
    let slots = LAYOUT.get(usize::from(selected))?;
    let mut ids = Vec::new();
    for &(id, _) in *slots {
        if supplied_ids.contains(&id) {
            ids.push(id);
        }
    }
    Some(ids)
}
