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
/// Original complete RepairCatalog, including its explicit unknown/nonrepairable zero.
pub(crate) fn max_durability(item: u32) -> Result<u16, StoreError> {
    let rules = RULES.get_or_init(load).as_ref().map_err(|e| *e)?;
    Ok(rules
        .binary_search_by_key(&item, |&(id, _)| id)
        .map_or(0, |i| rules[i].1))
}
