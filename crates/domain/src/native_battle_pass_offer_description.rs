//! Fixed public CN100 battle-pass product descriptions.
//! Source fd72 CashShopCatalog.cs (894dd655b8cf18c6de77276e1e83b88f58f05e6f)
//! and battlepass-catalog.json (b6c770351b62fe63fa9f7bbcdafcea3166c25fce).
//! Catalog metadata only; no account, premium state, purchase, or grant.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BattlePassOfferDescription {
    pub commodity: u32,
    pub item: u32,
    pub catalog_count: u32,
    pub catalog_cera: u32,
}

pub const SOURCE_PASS_OFFER_DESCRIPTIONS: [BattlePassOfferDescription; 2] = [
    BattlePassOfferDescription {
        commodity: 105659,
        item: 490705043,
        catalog_count: 1,
        catalog_cera: 4900,
    },
    BattlePassOfferDescription {
        commodity: 105660,
        item: 490705044,
        catalog_count: 1,
        catalog_cera: 15900,
    },
];

/// The source describes two separate offers, not an aggregate basket.
/// These values are not a current quote or evidence of purchase eligibility.
pub fn observe_pass_offer_description(commodity: u32) -> Option<BattlePassOfferDescription> {
    SOURCE_PASS_OFFER_DESCRIPTIONS
        .into_iter()
        .find(|offer| offer.commodity == commodity)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_separate_source_offer_counts_and_cost_labels() {
        for (commodity, item, cera) in [(105659, 490705043, 4900), (105660, 490705044, 15900)] {
            assert_eq!(
                observe_pass_offer_description(commodity),
                Some(BattlePassOfferDescription {
                    commodity,
                    item,
                    catalog_count: 1,
                    catalog_cera: cera,
                })
            );
        }
    }

    #[test]
    fn unrelated_or_item_ids_are_not_commodity_descriptions() {
        for unknown in [0, 105658, 105661, 490705043, 490705044, u32::MAX] {
            assert_eq!(observe_pass_offer_description(unknown), None);
        }
    }
}
