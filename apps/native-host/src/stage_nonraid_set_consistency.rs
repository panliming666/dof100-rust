//! Read-only consistency between a separately supplied non-raid equipment
//! projection and the existing compiled stage-set/source metadata. No new
//! white-list, inventory observation, authorization, receipt or mutation.
//! A matching configuration does NOT prove any item is currently owned.
use dof100_domain::{
    content_stage::ContentStage, native_stage_nonweapon_metadata::metadata,
    native_stage_set_plan::StageSet,
};

#[derive(Clone, Copy)]
pub(crate) struct ConfiguredPiece<'a> {
    pub(crate) id: u32,
    pub(crate) slot: &'a str,
    pub(crate) quantity: u32,
}

#[derive(Clone, Copy)]
pub(crate) struct ConfiguredSet<'a> {
    pub(crate) stage: ContentStage,
    pub(crate) source_minimum_level: u8,
    pub(crate) raw_rarity: u8,
    pub(crate) pieces: &'a [ConfiguredPiece<'a>],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConfigMismatch {
    UnsupportedStage,
    Metadata,
    Layout,
}

// Descriptive source slot vocabulary, in existing StageSet::templates order.
// Template IDs remain solely in the existing compiled domain.
const SLOT_LAYOUT: [(&str, u8); 5] = [
    ("coat", 13),
    ("shoulder", 12),
    ("pants", 15),
    ("waist", 14),
    ("shoes", 16),
];

fn compare_layout(
    expected: [u32; 5],
    pieces: &[ConfiguredPiece<'_>],
) -> Result<(), ConfigMismatch> {
    if pieces.len() != SLOT_LAYOUT.len() {
        return Err(ConfigMismatch::Layout);
    }
    let mut seen = [false; 5];
    for piece in pieces {
        let Some(index) = SLOT_LAYOUT.iter().position(|(slot, _)| *slot == piece.slot) else {
            return Err(ConfigMismatch::Layout);
        };
        if seen[index] || piece.id != expected[index] || piece.quantity != 1 {
            return Err(ConfigMismatch::Layout);
        }
        seen[index] = true;
    }
    if seen.into_iter().all(|v| v) {
        Ok(())
    } else {
        Err(ConfigMismatch::Layout)
    }
}

/// Exact compare of operator-supplied set fields against existing known
/// product templates and source-level, raw rarity and slot facts. No external
/// ID is installed as a rule. The old source metadata does not expose the
/// source part-set index; this function deliberately makes no claim about it.
/// Does not process any other progression, stage eligibility or inventory.
pub(crate) fn compare_configured_stage_set(input: ConfiguredSet<'_>) -> Result<(), ConfigMismatch> {
    let (set, source_level) = match input.stage {
        ContentStage::Level86 => (StageSet::Lv86, 85),
        ContentStage::Level90 => (StageSet::Lv90, 90),
        _ => return Err(ConfigMismatch::UnsupportedStage),
    };
    if input.source_minimum_level != source_level || input.raw_rarity != 4 {
        return Err(ConfigMismatch::Metadata);
    }
    let templates = set.templates();
    compare_layout(templates, input.pieces)?;
    for (id, (_, expected_slot)) in templates.into_iter().zip(SLOT_LAYOUT) {
        if metadata(source_level, id).is_none_or(|m| {
            m.item_template != id
                || m.source_level != source_level
                || m.source_slot != expected_slot
                || m.raw_rarity != input.raw_rarity
        }) {
            return Err(ConfigMismatch::Metadata);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Synthetic layout-only values; no real equipment or physical character.
    const SYNTHETIC: [u32; 5] = [11, 22, 33, 44, 55];
    fn pieces() -> [ConfiguredPiece<'static>; 5] {
        std::array::from_fn(|i| ConfiguredPiece {
            id: SYNTHETIC[i],
            slot: SLOT_LAYOUT[i].0,
            quantity: 1,
        })
    }

    #[test]
    fn synthetic_layout_compare_is_pairwise_and_order_independent() {
        let mut p = pieces();
        assert_eq!(compare_layout(SYNTHETIC, &p), Ok(()));
        p.reverse();
        assert_eq!(compare_layout(SYNTHETIC, &p), Ok(()));
        // Identical ID/slot sets separately, but two pairings are wrong.
        let [a, b, ..] = &mut p;
        std::mem::swap(&mut a.id, &mut b.id);
        assert_eq!(compare_layout(SYNTHETIC, &p), Err(ConfigMismatch::Layout));
    }

    #[test]
    fn synthetic_missing_duplicate_unknown_slot_quantity_are_rejected() {
        let mut p = pieces();
        assert_eq!(
            compare_layout(SYNTHETIC, &p[..4]),
            Err(ConfigMismatch::Layout)
        );
        p[0].slot = p[1].slot;
        assert_eq!(compare_layout(SYNTHETIC, &p), Err(ConfigMismatch::Layout));
        p = pieces();
        p[0].slot = "unknown";
        assert_eq!(compare_layout(SYNTHETIC, &p), Err(ConfigMismatch::Layout));
        p = pieces();
        p[0].quantity = 2;
        assert_eq!(compare_layout(SYNTHETIC, &p), Err(ConfigMismatch::Layout));
        assert_eq!(
            compare_configured_stage_set(ConfiguredSet {
                stage: ContentStage::Level95,
                source_minimum_level: 95,
                raw_rarity: 4,
                pieces: &p,
            }),
            Err(ConfigMismatch::UnsupportedStage)
        );
    }
}

// Private operator fixture harness only. It never reads the original full
// design document. Two minimal projections are prepared in the local
// private workspace, and neither one is part of this source artifact.
#[cfg(test)]
mod private_projection_test {
    use super::*;
    use serde::Deserialize;
    use std::io::Read;

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct SourceMeta {
        stage: u8,
        source_minimum_level: u8,
        raw_rarity: u8,
    }

    fn read_private_projection(variable: &str) -> Vec<u8> {
        let path = std::env::var_os(variable).expect("private projection path required");
        let file =
            std::fs::File::open(path).unwrap_or_else(|_| panic!("private projection unavailable"));
        let metadata = file
            .metadata()
            .unwrap_or_else(|_| panic!("private projection unavailable"));
        assert!(metadata.is_file() && metadata.len() <= 65_536);
        let mut raw = Vec::new();
        file.take(65_537)
            .read_to_end(&mut raw)
            .unwrap_or_else(|_| panic!("private projection unavailable"));
        assert!(raw.len() <= 65_536);
        raw
    }

    #[test]
    #[ignore = "requires two intentionally prepared private non-raid projections; no live operations"]
    fn actual_private_nonraid_set_consistency() {
        let raw = read_private_projection("CAP_NONRAID_PROJECTION_PATH");
        let summary = crate::stage_nonraid_projection_audit::audit_nonraid_projection(&raw)
            .unwrap_or_else(|_| panic!("private nonraid projection shape mismatch"));
        assert_eq!(summary.tiers, 2);
        assert_eq!(summary.equipment_rows, 10);
        let projection: serde_json::Value = serde_json::from_slice(&raw)
            .unwrap_or_else(|_| panic!("private nonraid projection shape mismatch"));
        let meta_raw = read_private_projection("CAP_NONRAID_SET_SOURCE_META_PATH");
        let source: Vec<SourceMeta> = serde_json::from_slice(&meta_raw)
            .unwrap_or_else(|_| panic!("private source metadata shape mismatch"));
        assert!(source.len() == 2 && source[0].stage == 86 && source[1].stage == 90);
        let tiers = projection["tiers"].as_array().unwrap();
        let mut checked = 0;
        for (tier, source_meta) in tiers.iter().zip(&source) {
            assert_eq!(tier["stage"].as_u64(), Some(u64::from(source_meta.stage)));
            let stage = ContentStage::try_from(source_meta.stage).unwrap();
            let pieces = tier["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| ConfiguredPiece {
                    id: u32::try_from(p["id"].as_u64().unwrap()).unwrap(),
                    slot: p["slot"].as_str().unwrap(),
                    quantity: u32::try_from(p["quantity"].as_u64().unwrap()).unwrap(),
                })
                .collect::<Vec<_>>();
            compare_configured_stage_set(ConfiguredSet {
                stage,
                source_minimum_level: source_meta.source_minimum_level,
                raw_rarity: source_meta.raw_rarity,
                pieces: &pieces,
            })
            .unwrap_or_else(|_| panic!("private nonraid stage-set consistency mismatch"));
            checked += pieces.len();
        }
        assert_eq!(checked, 10);
        println!(
            "NONRAID_PRIVATE_SET_CONSISTENCY_PASS tiers=2 exact_slot_id_pairs=10 source_level_rarity_checked=10 part_set_index_unverified=true no_ownership_or_grant=true"
        );
    }
}
