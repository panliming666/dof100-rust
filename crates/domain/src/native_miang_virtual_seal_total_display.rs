//! Detached fixed fd72 virtual jade seal-cost arithmetic.
//! Original MiangCatalog.SealCost and miang-catalog.json.gz SealVirtual:
//! grades 1..10 have charges 50..500, no named exceptions; grade 0
//! contributes zero by the original default lookup. The fixed virtual
//! sealing descriptors contain one or two option mounts.
//! No item/option identity, raw data, transaction, authorization or debit.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedSealTable {
    Virtual,
    Real,
    Unknown,
}

/// Total source numeric display for an independently observed complete
/// virtual sealing option-grade list. The result is not a payable quote.
/// No material template or supply is selected. A zero display is not
/// permission. Real options use a distinct table with named exceptions and
/// cannot be approximated from their grades alone.
pub fn describe_virtual_seal_total(
    table: ObservedSealTable,
    observed_grades: Option<&[u16]>,
) -> Option<u32> {
    if table != ObservedSealTable::Virtual {
        return None;
    }
    let grades = observed_grades?;
    if !(1..=2).contains(&grades.len()) || grades.iter().any(|&grade| grade > 10) {
        return None;
    }
    Some(grades.iter().map(|&grade| u32::from(grade) * 50).sum())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_original_virtual_table_all_grade_boundaries() {
        let original = [0, 50, 100, 150, 200, 250, 300, 350, 400, 450, 500];
        for (grade, expected) in original.into_iter().enumerate() {
            assert_eq!(
                describe_virtual_seal_total(ObservedSealTable::Virtual, Some(&[grade as u16])),
                Some(expected)
            );
        }
    }

    #[test]
    fn fixed_original_two_observed_mount_totals_are_sums_not_new_options() {
        let original = [0, 50, 100, 150, 200, 250, 300, 350, 400, 450, 500];
        for (a, first) in original.into_iter().enumerate() {
            for (b, second) in original.into_iter().enumerate() {
                assert_eq!(
                    describe_virtual_seal_total(
                        ObservedSealTable::Virtual,
                        Some(&[a as u16, b as u16])
                    ),
                    Some(first + second)
                );
            }
        }
    }

    #[test]
    fn unknown_real_or_out_of_catalog_shape_is_not_a_total() {
        for observed in [
            None,
            Some(&[][..]),
            Some(&[1, 2, 3][..]),
            Some(&[11][..]),
            Some(&[1, u16::MAX][..]),
        ] {
            assert!(describe_virtual_seal_total(ObservedSealTable::Virtual, observed).is_none());
        }
        for table in [ObservedSealTable::Real, ObservedSealTable::Unknown] {
            assert!(describe_virtual_seal_total(table, Some(&[10])).is_none());
        }
    }
}
