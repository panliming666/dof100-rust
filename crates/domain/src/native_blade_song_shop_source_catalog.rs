//! Read-only BladeSong source quote descriptors.
//! Fixed public C# fd72 blade-shop.json c4af4a75dcc51bf0c252a83f81ba0c3063f90bcb.
//! Source array order, including the disabled duplicate, is intentionally retained.
//! This is not a shop window, an availability/eligibility check, or an exchange plan.
//! Unresolved source gaps and reward data have no descriptor here.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LimitKind {
    None,
    Weekly,
    Accumulate,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SourceOffer {
    pub item: u32,
    pub name: &'static str,
    pub unit_price: u32,
    pub limit_kind: LimitKind,
    pub limit_count: u32,
    /// Fixed source catalog metadata only; never a current-player entitlement.
    pub source_enabled: bool,
    pub price_verified: bool,
}

impl SourceOffer {
    const fn new(
        item: u32,
        name: &'static str,
        unit_price: u32,
        limit_kind: LimitKind,
        limit_count: u32,
        source_enabled: bool,
        price_verified: bool,
    ) -> Self {
        Self {
            item,
            name,
            unit_price,
            limit_kind,
            limit_count,
            source_enabled,
            price_verified,
        }
    }
}

/// Unit prices are quoted in the fixed source badge item, not in gold.
pub const SOURCE_BADGE_ITEM: u32 = 490022512;

pub static SOURCE_OFFERS: [SourceOffer; 21] = [
    SourceOffer::new(
        490022754,
        "神话变换石",
        250,
        LimitKind::Weekly,
        1,
        true,
        true,
    ),
    SourceOffer::new(
        490022709,
        "神话变换石",
        250,
        LimitKind::Weekly,
        1,
        false,
        true,
    ),
    SourceOffer::new(
        490022711,
        "Lv100史诗袖珍罐",
        500,
        LimitKind::Accumulate,
        3,
        true,
        true,
    ),
    SourceOffer::new(
        490022722,
        "刃影武器装扮礼盒",
        50,
        LimitKind::Accumulate,
        1,
        true,
        true,
    ),
    SourceOffer::new(
        490022723,
        "纯净的黄金增幅书",
        250,
        LimitKind::Accumulate,
        2,
        true,
        true,
    ),
    SourceOffer::new(
        490022740,
        "+5 装备锻造券",
        200,
        LimitKind::Accumulate,
        1,
        true,
        true,
    ),
    SourceOffer::new(
        490022724,
        "华丽的徽章自选礼盒",
        150,
        LimitKind::Accumulate,
        4,
        true,
        true,
    ),
    SourceOffer::new(
        490022718,
        "特殊装备宝珠自选礼盒",
        150,
        LimitKind::Accumulate,
        3,
        true,
        true,
    ),
    SourceOffer::new(
        490022714,
        "深渊之鳞装备自选礼盒",
        100,
        LimitKind::None,
        0,
        true,
        true,
    ),
    SourceOffer::new(
        490022713,
        "胜 · 深渊之鳞太刀 : [追踪术]  设计图",
        25,
        LimitKind::Weekly,
        2,
        true,
        true,
    ),
    SourceOffer::new(
        490022953,
        "紫英花瓣礼盒 (30个)",
        300,
        LimitKind::Accumulate,
        3,
        true,
        true,
    ),
    SourceOffer::new(
        490022955,
        "黑夜残息礼盒 (40个)",
        300,
        LimitKind::Accumulate,
        2,
        true,
        true,
    ),
    SourceOffer::new(
        490022738,
        "王者契约礼包 (7天)",
        100,
        LimitKind::Accumulate,
        2,
        true,
        true,
    ),
    SourceOffer::new(
        490022741,
        "一次性增幅器",
        75,
        LimitKind::Weekly,
        2,
        true,
        true,
    ),
    SourceOffer::new(
        490022742,
        "便携式锻造炉",
        60,
        LimitKind::Weekly,
        2,
        true,
        true,
    ),
    SourceOffer::new(
        490022750,
        "魔界大战护石合成器",
        15,
        LimitKind::Weekly,
        2,
        true,
        true,
    ),
    SourceOffer::new(
        490022743,
        "一次性符文合成器",
        10,
        LimitKind::Weekly,
        5,
        true,
        true,
    ),
    SourceOffer::new(
        490022744,
        "镶嵌栏开启装置",
        10,
        LimitKind::Accumulate,
        8,
        true,
        true,
    ),
    SourceOffer::new(
        490022732,
        "抗疲劳秘药 (30点)",
        10,
        LimitKind::Weekly,
        2,
        true,
        true,
    ),
    SourceOffer::new(
        490022733,
        "复活币 (5个)",
        10,
        LimitKind::Weekly,
        2,
        true,
        true,
    ),
    SourceOffer::new(490022735, "刃影恢复药剂", 1, LimitKind::None, 0, true, true),
];

/// Exact item metadata, including disabled rows; unknown items stay absent.
/// Returns no current-player eligibility or exchange authorization.
pub fn source_descriptor(item: u32) -> Option<&'static SourceOffer> {
    SOURCE_OFFERS.iter().find(|offer| offer.item == item)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn source_order_limits_and_quote_units_are_preserved() {
        assert_eq!(SOURCE_BADGE_ITEM, 490022512);
        assert_eq!(
            SOURCE_OFFERS.map(|offer| offer.item),
            [
                490022754, 490022709, 490022711, 490022722, 490022723, 490022740, 490022724,
                490022718, 490022714, 490022713, 490022953, 490022955, 490022738, 490022741,
                490022742, 490022750, 490022743, 490022744, 490022732, 490022733, 490022735
            ]
        );
        assert_eq!(
            SOURCE_OFFERS.map(|offer| offer.unit_price),
            [
                250, 250, 500, 50, 250, 200, 150, 150, 100, 25, 300, 300, 100, 75, 60, 15, 10, 10,
                10, 10, 1
            ]
        );
        assert_eq!(
            SOURCE_OFFERS.map(|offer| offer.limit_count),
            [
                1, 1, 3, 1, 2, 1, 4, 3, 0, 2, 3, 2, 2, 2, 2, 2, 5, 8, 2, 2, 0
            ]
        );
        assert_eq!(
            SOURCE_OFFERS.map(|offer| offer.limit_kind),
            [
                LimitKind::Weekly,
                LimitKind::Weekly,
                LimitKind::Accumulate,
                LimitKind::Accumulate,
                LimitKind::Accumulate,
                LimitKind::Accumulate,
                LimitKind::Accumulate,
                LimitKind::Accumulate,
                LimitKind::None,
                LimitKind::Weekly,
                LimitKind::Accumulate,
                LimitKind::Accumulate,
                LimitKind::Accumulate,
                LimitKind::Weekly,
                LimitKind::Weekly,
                LimitKind::Weekly,
                LimitKind::Weekly,
                LimitKind::Accumulate,
                LimitKind::Weekly,
                LimitKind::Weekly,
                LimitKind::None
            ]
        );
        assert!(
            SOURCE_OFFERS
                .iter()
                .all(|row| row.price_verified && row.unit_price > 0)
        );
        assert_eq!(
            SOURCE_OFFERS
                .iter()
                .filter(|row| row.source_enabled)
                .count(),
            20
        );
        assert_eq!(
            SOURCE_OFFERS
                .iter()
                .map(|row| row.item)
                .collect::<BTreeSet<_>>()
                .len(),
            21
        );
    }

    #[test]
    fn source_duplicate_and_unknown_items_are_not_collapsed_or_invented() {
        let enabled = source_descriptor(490022754).unwrap();
        let disabled = source_descriptor(490022709).unwrap();
        assert_eq!(enabled.name, "神话变换石");
        assert_eq!(enabled.name, disabled.name);
        assert_eq!(enabled.unit_price, disabled.unit_price);
        assert_eq!(enabled.limit_kind, disabled.limit_kind);
        assert_eq!(enabled.limit_count, disabled.limit_count);
        assert!(enabled.source_enabled && !disabled.source_enabled);
        assert_ne!(enabled.item, disabled.item);
        // The source explicitly lists this missing need-material recipe as a gap.
        assert!(source_descriptor(490022944).is_none());
        assert!(source_descriptor(SOURCE_BADGE_ITEM).is_none());
        assert!(source_descriptor(0).is_none());
        assert!(source_descriptor(u32::MAX).is_none());
    }
}
