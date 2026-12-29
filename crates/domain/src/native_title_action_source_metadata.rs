//! Fixed TitleBook source labels. No actual use/upgrade event, held item,
//! progress, authorization, reward or state transition.

/// The item grouping of TitleBook.Puppet; a catalog label alone does not
/// establish that an item exists, belongs to someone, or has been used.
pub fn source_puppet_label(item: i64) -> u32 {
    match item {
        2600263 | 2600262 | 2600261 | 2600258 | 2600047 | 2600037 | 2600264 | 2600259 | 2600154
        | 2600049 | 2600048 | 2600045 | 2600044 | 2600029 | 2600031 | 2600050 | 2600579
        | 10015719 | 10015721 => 6543,
        2600265 | 2600260 | 2600053 | 2600052 | 2600041 | 2600036 | 2600035 | 2600034 | 2600032
        | 2600033 | 2600030 | 2600040 | 2600039 | 2600038 | 2600046 | 2600043 | 2600042
        | 2600051 | 2600578 | 2600580 | 2600581 | 2600582 | 10015720 | 10015717 => 6544,
        _ => 0,
    }
}

/// Static declarations from the original Reinforced source branch. The
/// shared prerequisite is an actual increase; nothing here observes one.
/// None denotes no rarity filter in that declaration, not event acceptance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReinforcementLabelMetadata {
    pub label: u32,
    pub source_threshold: u32,
    pub source_rarity_filter: Option<&'static [u32]>,
}

pub const SOURCE_REINFORCEMENT_LABELS: [ReinforcementLabelMetadata; 2] = [
    ReinforcementLabelMetadata {
        label: 6590,
        source_threshold: 10,
        source_rarity_filter: Some(&[2, 3, 4, 6, 7]),
    },
    ReinforcementLabelMetadata {
        label: 6591,
        source_threshold: 15,
        source_rarity_filter: None,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    fn mix(digest: &mut u64, bytes: &[u8]) {
        for byte in bytes {
            *digest = (*digest ^ u64::from(*byte)).wrapping_mul(1_099_511_628_211);
        }
    }

    #[test]
    fn original_puppet_static_labels_matrix() {
        let ids = [i64::MIN, -1, 0]
            .into_iter()
            .chain(2600028..=2600583)
            .chain(10015716..=10015722)
            .chain([i64::MAX]);
        let mut counts = [0; 3];
        let mut digest = 14_695_981_039_346_656_037u64;
        for id in ids {
            let label = source_puppet_label(id);
            counts[match label {
                0 => 0,
                6543 => 1,
                6544 => 2,
                _ => unreachable!("fixed original labels"),
            }] += 1;
            mix(&mut digest, &id.to_le_bytes());
            mix(&mut digest, &label.to_le_bytes());
        }
        assert_eq!(counts, [524, 19, 24]);
        assert_eq!(format!("{digest:016x}"), "f59c52b1cbd2c1e7");
    }

    #[test]
    fn original_reinforcement_static_threshold_metadata() {
        let mut digest = 14_695_981_039_346_656_037u64;
        for row in SOURCE_REINFORCEMENT_LABELS {
            let rarities = row.source_rarity_filter.unwrap_or(&[]);
            for value in [row.label, row.source_threshold, rarities.len() as u32]
                .into_iter()
                .chain(rarities.iter().copied())
            {
                mix(&mut digest, &value.to_le_bytes());
            }
        }
        assert_eq!(format!("{digest:016x}"), "ee5ce42ebe7b3f30");
    }
}
