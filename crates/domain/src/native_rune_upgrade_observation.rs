//! Detached source descriptor mapping only. It establishes neither ownership
//! nor upgrade eligibility, and cannot change items, currency or game state.

/// Matches the original RuneBook.UpgradeOf by family, rarity, job, grow,
/// skill and camp. The descriptor order is the existing rune catalog order:
/// item, family, rarity, job, grow, skill, level, camp.
pub fn observe_upgrade_target<'a>(
    source: &[u32; 8],
    entries: &'a [[u32; 8]],
) -> Option<&'a [u32; 8]> {
    let family = match (source[1], source[2]) {
        (1, 3) => 2,
        (0, 2) => 0,
        _ => return None,
    };
    let mut targets = entries.iter().filter(|item| {
        item[1] == family && item[2] == 3 && item[3..6] == source[3..6] && item[7] == source[7]
    });
    let first = targets.next()?;
    targets.next().is_none().then_some(first)
}

/// Fixed original RuneWorkshop material description for a uniquely mapped
/// upgrade. This is not a quote of a character's available materials,
/// qualification, or an instruction to perform the upgrade.
pub fn observed_upgrade_materials(
    source: &[u32; 8],
    entries: &[[u32; 8]],
) -> Option<[(u32, u32); 2]> {
    observe_upgrade_target(source, entries)?;
    let residue = match (source[1], source[2]) {
        (1, 3) => 200,
        (0, 2) => 100,
        _ => return None,
    };
    Some([(10317419, residue), (10312876, 50)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detached_no_match_or_ambiguous_is_none() {
        let source = [1, 0, 2, 3, 1, 7, 95, 2];
        let target = [2, 0, 3, 3, 1, 7, 100, 2];
        assert_eq!(observe_upgrade_target(&source, &[target]), Some(&target));
        assert_eq!(observe_upgrade_target(&source, &[]), None);
        let mut wrong_camp = target;
        wrong_camp[7] = 1;
        let mut wrong_skill = target;
        wrong_skill[5] = 8;
        let mut wrong_job = target;
        wrong_job[3] = 4;
        let mut wrong_grow = target;
        wrong_grow[4] = 2;
        assert_eq!(
            observe_upgrade_target(&source, &[wrong_camp, wrong_skill, wrong_job, wrong_grow]),
            None
        );
        let mut duplicate = target;
        duplicate[0] = 3;
        assert_eq!(observe_upgrade_target(&source, &[target, duplicate]), None);
        let mut unsupported = source;
        unsupported[2] = 3;
        assert_eq!(observe_upgrade_target(&unsupported, &[target]), None);
    }

    #[test]
    fn source_workshop_costs_require_the_unique_matching_descriptor() {
        let talisman = [1, 1, 3, 3, 1, 7, 95, 2];
        let talisman_target = [2, 2, 3, 3, 1, 7, 100, 2];
        let rune = [3, 0, 2, 3, 1, 7, 95, 2];
        let rune_target = [4, 0, 3, 3, 1, 7, 100, 2];
        let entries = [talisman_target, rune_target];
        assert_eq!(
            observed_upgrade_materials(&talisman, &entries),
            Some([(10317419, 200), (10312876, 50)])
        );
        assert_eq!(
            observed_upgrade_materials(&rune, &entries),
            Some([(10317419, 100), (10312876, 50)])
        );
        assert_eq!(observed_upgrade_materials(&talisman, &[]), None);
        assert_eq!(observed_upgrade_materials(&rune, &[talisman_target]), None);
        let mut ambiguous = rune_target;
        ambiguous[0] = 5;
        assert_eq!(
            observed_upgrade_materials(&rune, &[rune_target, ambiguous]),
            None
        );
        let mut unsupported = talisman;
        unsupported[1] = 2;
        assert_eq!(observed_upgrade_materials(&unsupported, &entries), None);
    }
}
