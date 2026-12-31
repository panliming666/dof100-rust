//! Fixed public source Joann experience-potion interval display metadata.
//! Source fd72e69992bcdf9cf46257469944832420df8a28, LostLandCN.Shop.Pvf.cs
//! blob bec717e223f8835d8aab11b88aa94172276ca156; source dungeon-basis
//! observation is documented in GameServer.JoannPotions.cs
//! blob bb468732a344dc0c3e0fb73296754366d638ccca.
//! No potion use, acquisition, active effect, remaining count, eligibility,
//! or XP reward is derived by this module.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceJoannPotionRange {
    pub item: u32,
    pub display_name: &'static str,
    pub min: i32,
    pub max: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceRangePosition {
    Below,
    Within,
    Above,
}

impl SourceJoannPotionRange {
    /// The source's inclusive range, compared with an observed numerical
    /// dungeon basis. This is a display comparison, not an active effect
    /// or a claim that this item can be used.
    pub const fn compare_observed_basis(&self, level: i32) -> SourceRangePosition {
        if level < self.min {
            SourceRangePosition::Below
        } else if level > self.max {
            SourceRangePosition::Above
        } else {
            SourceRangePosition::Within
        }
    }

    /// Original display text for the known source item, not a role check.
    pub fn level_hint(&self) -> String {
        format!(
            "{}适用于 Lv.{}～Lv.{} 的角色",
            self.display_name, self.min, self.max
        )
    }
}

const ROWS: [SourceJoannPotionRange; 12] = [
    SourceJoannPotionRange {
        item: 10092885,
        display_name: "[遗]远古精灵的秘药 (蓝)",
        min: 25,
        max: 34,
    },
    SourceJoannPotionRange {
        item: 10092886,
        display_name: "[遗]远古精灵的秘药 (红)",
        min: 35,
        max: 44,
    },
    SourceJoannPotionRange {
        item: 10092887,
        display_name: "[遗]远古精灵的秘药 (白)",
        min: 45,
        max: 54,
    },
    SourceJoannPotionRange {
        item: 10092888,
        display_name: "[遗]远古精灵的秘药 (黑)",
        min: 55,
        max: 64,
    },
    SourceJoannPotionRange {
        item: 10092889,
        display_name: "[遗]远古精灵的秘药 (金)",
        min: 65,
        max: 74,
    },
    SourceJoannPotionRange {
        item: 10092890,
        display_name: "[遗]远古精灵的秘药 (炫)",
        min: 75,
        max: 84,
    },
    SourceJoannPotionRange {
        item: 10092891,
        display_name: "[遗]远古精灵的灵药 (蓝)",
        min: 25,
        max: 34,
    },
    SourceJoannPotionRange {
        item: 10092892,
        display_name: "[遗]远古精灵的灵药 (红)",
        min: 35,
        max: 44,
    },
    SourceJoannPotionRange {
        item: 10092893,
        display_name: "[遗]远古精灵的灵药 (白)",
        min: 45,
        max: 54,
    },
    SourceJoannPotionRange {
        item: 10092894,
        display_name: "[遗]远古精灵的灵药 (黑)",
        min: 55,
        max: 64,
    },
    SourceJoannPotionRange {
        item: 10092895,
        display_name: "[遗]远古精灵的灵药 (金)",
        min: 65,
        max: 74,
    },
    SourceJoannPotionRange {
        item: 10092896,
        display_name: "[遗]远古精灵的灵药 (炫)",
        min: 75,
        max: 84,
    },
];

/// Unknown templates have no source display row. Do not turn the source's
/// generic non-registered fallback into any claim of usability.
pub fn source_joann_potion_range(item: u32) -> Option<&'static SourceJoannPotionRange> {
    let index = item.checked_sub(10092885)? as usize;
    ROWS.get(index).filter(|row| row.item == item)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_joann_range_display_inclusive_edges_and_high_basis() {
        use SourceRangePosition::*;
        let expected = [(25, 34), (35, 44), (45, 54), (55, 64), (65, 74), (75, 84)];
        let names = ["蓝", "红", "白", "黑", "金", "炫"];
        for group in 0..2 {
            for (index, (low, high)) in expected.into_iter().enumerate() {
                let item = 10092885 + (group * 6 + index) as u32;
                let row = source_joann_potion_range(item).unwrap();
                assert_eq!((row.min, row.max), (low, high));
                let kind = if group == 0 { "秘药" } else { "灵药" };
                assert_eq!(
                    row.level_hint(),
                    format!(
                        "[遗]远古精灵的{kind} ({})适用于 Lv.{low}～Lv.{high} 的角色",
                        names[index]
                    )
                );
                assert_eq!(row.compare_observed_basis(low - 1), Below);
                assert_eq!(row.compare_observed_basis(low), Within);
                assert_eq!(row.compare_observed_basis(high), Within);
                assert_eq!(row.compare_observed_basis(high + 1), Above);
                assert_eq!(row.compare_observed_basis(86), Above);
                assert_eq!(row.compare_observed_basis(90), Above);
            }
        }
        assert_eq!(source_joann_potion_range(0), None);
        assert_eq!(source_joann_potion_range(10092884), None);
        assert_eq!(source_joann_potion_range(10092897), None);
        assert_eq!(source_joann_potion_range(u32::MAX), None);
    }
}
