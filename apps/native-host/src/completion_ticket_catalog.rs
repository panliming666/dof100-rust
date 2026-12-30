//! Local read-only list of the completion tickets already represented by
//! validated native awakening/equipment rule catalogs. Source callback
//! CompletionTickets.GmCatalog, fixed fd72. No account, grant or use route.
use crate::{awakening_ticket, growth_equip_ticket, store::StoreError};
use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    item_id: i64,
    name: &'static str,
    level: i32,
    stage: i32,
    single: bool,
}

// Exact source GmName for only the existing supported native rule IDs.
// The source's 490025838 story voucher is intentionally not listed: native
// has neither an awakening nor equipment-slot rule for that voucher.
fn source_name(item: i64) -> Result<&'static str, StoreError> {
    match item {
        10303916 | 10319000 | 490025826 => Ok("二次觉醒/自觉任务完成券"),
        10303917 | 10319001 | 490025823 | 490710143 | 490711256 => Ok("辅助装备任务完成券"),
        10303918 | 10319002 | 490025824 | 490710144 | 490711257 => Ok("魔法石任务完成券"),
        10303919 | 10319003 | 490025829 | 10158900 | 490009878 | 490710145 | 490711258 => {
            Ok("耳环任务完成券")
        }
        10318999 | 490710141 | 490711254 | 490025821 => Ok("一次觉醒任务完成券"),
        490710142 | 490711255 => Ok("二次觉醒任务完成券"),
        _ => Err(StoreError::InvalidRecord),
    }
}

/// Only existing validated native rules, not an authority to issue, select,
/// consume or make any ticket available. Fail closed if the known finite
/// source-aligned catalogs no longer agree with this presentation.
pub fn catalog() -> Result<Vec<Entry>, StoreError> {
    let mut result = Vec::new();
    let mut ids = BTreeSet::new();
    let mut add = |item_id, level, stage, single| {
        if !ids.insert(item_id) {
            return Err(StoreError::InvalidRecord);
        }
        result.push(Entry {
            item_id,
            name: source_name(item_id)?,
            level,
            stage,
            single,
        });
        Ok(())
    };
    for rule in awakening_ticket::rules()? {
        add(rule.item, rule.level, i32::from(rule.stage), rule.single)?;
    }
    for rule in growth_equip_ticket::rules()? {
        add(rule.item, rule.level, rule.stage, rule.single)?;
    }
    if result.len() != 26 {
        return Err(StoreError::InvalidRecord);
    }
    result.sort_by_key(|entry| (entry.level, entry.stage, entry.item_id));
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supported_completion_catalog_is_sorted_finite_and_never_offers_unsupported() {
        let actual = catalog().unwrap();
        assert_eq!(actual.len(), 26);
        assert!(actual.windows(2).all(|pair| {
            (pair[0].level, pair[0].stage, pair[0].item_id)
                < (pair[1].level, pair[1].stage, pair[1].item_id)
        }));
        assert_eq!(
            actual
                .iter()
                .map(|entry| entry.item_id)
                .collect::<BTreeSet<_>>()
                .len(),
            26
        );
        assert!(!actual.iter().any(|entry| entry.item_id == 490025838));
        assert!(source_name(490025838).is_err());
        assert!(source_name(10005434).is_err());
        assert!(source_name(0).is_err());
        let sample = actual
            .iter()
            .find(|entry| entry.item_id == 10303916)
            .unwrap();
        assert_eq!(
            serde_json::to_value(sample).unwrap(),
            serde_json::json!({
                "itemId":10303916,"name":"二次觉醒/自觉任务完成券",
                "level":75,"stage":2,"single":true
            })
        );
    }
}
