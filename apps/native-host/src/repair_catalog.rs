use crate::store::StoreError;
use std::sync::OnceLock;
const DATA: &[u8] = include_bytes!("../resources/native-entry/DurabilityCatalog.bin");
type Rules = Result<Vec<(u32, u16)>, StoreError>;
static RULES: OnceLock<Rules> = OnceLock::new();
fn load() -> Rules {
    if DATA.len() < 12 || &DATA[..4] != b"NDR1" || DATA[4..8] != [1, 0, 0, 0] {
        return Err(StoreError::InvalidRecord);
    }
    let count = u32::from_le_bytes(
        DATA[8..12]
            .try_into()
            .map_err(|_| StoreError::InvalidRecord)?,
    ) as usize;
    if count > 100_000 || DATA.len() != 12 + count * 6 {
        return Err(StoreError::InvalidRecord);
    }
    let mut rows = Vec::with_capacity(count);
    for row in DATA[12..].chunks_exact(6) {
        let id = u32::from_le_bytes(row[..4].try_into().map_err(|_| StoreError::InvalidRecord)?);
        let maximum = u16::from_le_bytes([row[4], row[5]]);
        if rows.last().is_some_and(|&(previous, _)| previous >= id) {
            return Err(StoreError::InvalidRecord);
        }
        rows.push((id, maximum));
    }
    Ok(rows)
}
// The growth PVF imported these 15 weapons under new IDs. Resolve only
// repair metadata, leaving item identity, expiry and craft records intact.
fn weapon_source(item: u32) -> u32 {
    const SOURCES: [u32; 15] = [
        401030066, 401010061, 401020065, 401040059, 402010061, 404040060, 404010060, 406020063,
        406010054, 408030057, 409000059, 409040077, 414000066, 414030037, 416020028,
    ];
    if (498100003..=498100017).contains(&item) && crate::starter86::enabled() {
        SOURCES[(item - 498100003) as usize]
    } else {
        item
    }
}

/// Original complete RepairCatalog, including its explicit unknown/nonrepairable zero.
pub(crate) fn max_durability(item: u32) -> Result<u16, StoreError> {
    // The starter charm is a permanent copy of 400360012. The released
    // PVF retains its durability but the original table predates the copy.
    let item = if item == 498100002 && crate::starter86::enabled() {
        400360012
    } else {
        weapon_source(item)
    };
    let rules = RULES.get_or_init(load).as_ref().map_err(|e| *e)?;
    Ok(rules
        .binary_search_by_key(&item, |&(id, _)| id)
        .map_or(0, |i| rules[i].1))
}

/// Prices and grades aligned byte-for-byte with the pinned durability IDs.
/// The companion source projection checks the complete original ID/max tuple.
pub(crate) fn repair_price(
    item: u32,
    current: u16,
    reinforcement: u8,
    quick: bool,
) -> Result<Option<u64>, StoreError> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    type CostRows = Result<Vec<u8>, StoreError>;
    static COSTS: OnceLock<CostRows> = OnceLock::new();
    let item = weapon_source(item);
    let durability = RULES.get_or_init(load).as_ref().map_err(|e| *e)?;
    let Ok(index) = durability.binary_search_by_key(&item, |&(id, _)| id) else {
        return Ok(None);
    };
    let costs = COSTS
        .get_or_init(|| {
            let encoded = include_str!("../resources/native-entry/RepairCostCatalog.b64");
            let bytes = STANDARD
                .decode(encoded.trim())
                .map_err(|_| StoreError::InvalidRecord)?;
            if bytes.len() != durability.len() * 5 {
                return Err(StoreError::InvalidRecord);
            }
            Ok(bytes)
        })
        .as_ref()
        .map_err(|e| *e)?;
    let at = index * 5;
    let price = u32::from_le_bytes(
        costs[at..at + 4]
            .try_into()
            .map_err(|_| StoreError::InvalidRecord)?,
    );
    let grade = u32::from(costs[at + 4]);
    let maximum = durability[index].1;
    // Original 108 reinforcement entries and out-of-range fallback are all 1.
    Ok(
        dof100_domain::native_starter_repair::repair_quote_from_observed_rule(
            price,
            grade,
            maximum,
            current.min(maximum),
            reinforcement.min(107),
            quick,
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_complete_ordinary_repair_quote_digest() {
        // Actual fixed C# RepairCatalog.Cost was observed for every valid
        // durability and both quote modes, plus the three upgrade boundaries.
        // These are static arithmetic observations; no item, fee or role is
        // created and no repair action is executed.
        fn mix(digest: &mut u64, bytes: &[u8]) {
            for &byte in bytes {
                *digest = (*digest ^ u64::from(byte)).wrapping_mul(1_099_511_628_211);
            }
        }
        let rules = RULES.get_or_init(load).as_ref().unwrap();
        assert_eq!(rules.len(), 59_415);
        let mut digest = 14_695_981_039_346_656_037u64;
        let mut cases = 0usize;
        let mut baseline = 0usize;
        let mut boundaries = 0usize;
        let mut observe =
            |item: u32, current: u16, upgrade: u8, quick: bool, expected: Option<u64>| {
                let value = repair_price(item, current, upgrade, quick)
                    .unwrap()
                    .expect("original known repair rule");
                if let Some(expected) = expected {
                    assert_eq!(value, expected, "ordinary quote boundary");
                }
                mix(&mut digest, &item.to_le_bytes());
                mix(&mut digest, &u32::from(current).to_le_bytes());
                mix(&mut digest, &u32::from(upgrade).to_le_bytes());
                mix(&mut digest, &u32::from(quick).to_le_bytes());
                mix(&mut digest, &value.to_le_bytes());
                cases += 1;
            };
        for &(item, maximum) in rules {
            assert!(item > 0 && item <= i32::MAX as u32 && (1..=100).contains(&maximum));
            assert_eq!(max_durability(item).unwrap(), maximum);
            for current in 0..=maximum {
                for quick in [false, true] {
                    observe(item, current, 0, quick, (current == maximum).then_some(0));
                    baseline += 1;
                }
            }
            for current in [0, maximum / 2, maximum] {
                for upgrade in [107, 108, 255] {
                    for quick in [false, true] {
                        let expected = repair_price(item, current, 0, quick).unwrap();
                        assert!(expected.is_some());
                        observe(item, current, upgrade, quick, expected);
                        boundaries += 1;
                    }
                }
            }
        }
        assert_eq!(baseline, 4_481_264);
        assert_eq!(boundaries, 1_069_470);
        assert_eq!(cases, 5_550_734);
        assert_eq!(format!("{digest:016x}"), "69f1d587b8f4c8dd");
        // The native no-rule representation is None, not a legitimate free
        // repair. Keep that caller contract distinct from source display zero.
        assert_eq!(max_durability(0).unwrap(), 0);
        assert_eq!(repair_price(0, 0, 0, false).unwrap(), None);
        assert_eq!(repair_price(0, 0, 255, true).unwrap(), None);
    }
}
