//! Fixed-source numeric display projection for already observed jar counts.
//! Source fd72e69992bcdf9cf46257469944832420df8a28,
//! Activities03/GameServer.BrokenJar.cs abebb70da08c9eb0524ee1c161fce3caace06059,
//! JarProgress03.Progress and View. No reward marker or protocol encoding.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObservedJarDisplayCounts {
    pub today: Option<i32>,
    pub this_week: Option<i32>,
    pub fatigue: Option<i32>,
    pub total: Option<i32>,
    pub fatigue_week: Option<i32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JarNumericDisplayRow {
    pub id: u8,
    pub progress: i32,
    pub weekly_count: i32,
}

/// Describe only the source's four numeric rows from a separately observed,
/// complete display snapshot. No missing field becomes zero; signed counts
/// are retained exactly as the source View writes its observed integers.
/// This projection cannot produce facts, update counters, or grant anything.
pub fn observed_jar_numeric_rows(
    counts: ObservedJarDisplayCounts,
) -> Option<[JarNumericDisplayRow; 4]> {
    let values = [
        counts.today?,
        counts.this_week?,
        counts.fatigue?,
        counts.total?,
    ];
    let fatigue_week = counts.fatigue_week?;
    Some(std::array::from_fn(|i| JarNumericDisplayRow {
        id: (i + 1) as u8,
        progress: values[i],
        weekly_count: if i == 2 { fatigue_week } else { 0 },
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_order_raw_signed_counts_and_single_weekly_column() {
        let counts = ObservedJarDisplayCounts {
            today: Some(i32::MIN),
            this_week: Some(20),
            fatigue: Some(i32::MAX),
            total: Some(-1),
            fatigue_week: Some(-7),
        };
        assert_eq!(
            observed_jar_numeric_rows(counts),
            Some([
                JarNumericDisplayRow {
                    id: 1,
                    progress: i32::MIN,
                    weekly_count: 0
                },
                JarNumericDisplayRow {
                    id: 2,
                    progress: 20,
                    weekly_count: 0
                },
                JarNumericDisplayRow {
                    id: 3,
                    progress: i32::MAX,
                    weekly_count: -7
                },
                JarNumericDisplayRow {
                    id: 4,
                    progress: -1,
                    weekly_count: 0
                },
            ])
        );
        let limits = ObservedJarDisplayCounts {
            today: Some(3),
            this_week: Some(20),
            fatigue: Some(1_000),
            total: Some(100),
            fatigue_week: Some(500),
        };
        let rows = observed_jar_numeric_rows(limits).unwrap();
        assert_eq!(rows.map(|r| r.progress), [3, 20, 1_000, 100]);
        assert_eq!(rows.map(|r| r.weekly_count), [0, 0, 500, 0]);
    }

    #[test]
    fn any_unobserved_field_prevents_projection() {
        let known = ObservedJarDisplayCounts {
            today: Some(0),
            this_week: Some(0),
            fatigue: Some(0),
            total: Some(0),
            fatigue_week: Some(0),
        };
        assert_eq!(
            observed_jar_numeric_rows(known)
                .unwrap()
                .map(|r| (r.id, r.progress, r.weekly_count)),
            [(1, 0, 0), (2, 0, 0), (3, 0, 0), (4, 0, 0)]
        );
        for unknown in [
            ObservedJarDisplayCounts {
                today: None,
                ..known
            },
            ObservedJarDisplayCounts {
                this_week: None,
                ..known
            },
            ObservedJarDisplayCounts {
                fatigue: None,
                ..known
            },
            ObservedJarDisplayCounts {
                total: None,
                ..known
            },
            ObservedJarDisplayCounts {
                fatigue_week: None,
                ..known
            },
        ] {
            assert_eq!(observed_jar_numeric_rows(unknown), None);
        }
    }
}
