//! CAP-DATA01/DATA02 release resource proposal, not active gameplay.
//! User-specified planning values are kept distinct from verified source PVF.
//! This pure preview neither grants assets nor evaluates raid admission,
//! current owner, shop availability, expiry dates, or operational authority.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReleaseLine {
    Initial86Anton,
    Initial90Luke,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceEvidence {
    UserProposalUnverified,
    FutureResourceNotSynced,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MaterialPriceProposal {
    pub item: u32,
    pub price: u32,
    pub value: u32,
    /// User's predicted NPC sale return; never a runtime sell quote.
    pub predicted_npc_sale: u32,
    pub evidence: PriceEvidence,
}
pub const CAP_DATA_CATALOG_REVISION: u16 = 1;
pub const MATERIAL_PRICE_PROPOSALS: [MaterialPriceProposal; 3] = [
    MaterialPriceProposal {
        item: 3341,
        price: 1000,
        value: 500,
        predicted_npc_sale: 100,
        evidence: PriceEvidence::UserProposalUnverified,
    },
    MaterialPriceProposal {
        item: 10099829,
        price: 1000,
        value: 500,
        predicted_npc_sale: 100,
        evidence: PriceEvidence::UserProposalUnverified,
    },
    MaterialPriceProposal {
        item: 490986850,
        price: 6750000,
        value: 6750000,
        predicted_npc_sale: 1350000,
        evidence: PriceEvidence::FutureResourceNotSynced,
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemAmount {
    pub item: u32,
    pub count: u64,
}
const ANTON_COST: [ItemAmount; 1] = [ItemAmount {
    item: 3341,
    count: 50,
}];
const LUKE_BOX_COST: [ItemAmount; 2] = [
    ItemAmount {
        item: 10158964,
        count: 1,
    },
    ItemAmount {
        item: 10099829,
        count: 10,
    },
];
const LUKE_OPEN_COST: [ItemAmount; 1] = [ItemAmount {
    item: 10162065,
    count: 1,
}];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProductStep {
    AntonTicketPurchase,
    LukeBoxPurchase,
    LukeBoxOpen,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeeklyRule {
    /// Original weekly removal remains the existing source rule.
    PreserveAntonSourceWeeklyDeletion,
    /// Existing source Luke box/ticket weekly behavior remains unchanged.
    PreserveLukeSourceWeeklyRules,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProductRule {
    pub step: ProductStep,
    /// Release planning label, NOT an in-game eligibility check.
    pub release_line: ReleaseLine,
    pub inputs: &'static [ItemAmount],
    pub output: ItemAmount,
    pub weekly: WeeklyRule,
}
pub const PRODUCT_RULES: [ProductRule; 3] = [
    ProductRule {
        step: ProductStep::AntonTicketPurchase,
        release_line: ReleaseLine::Initial86Anton,
        inputs: &ANTON_COST,
        output: ItemAmount {
            item: 490014758,
            count: 1,
        },
        weekly: WeeklyRule::PreserveAntonSourceWeeklyDeletion,
    },
    ProductRule {
        step: ProductStep::LukeBoxPurchase,
        release_line: ReleaseLine::Initial90Luke,
        inputs: &LUKE_BOX_COST,
        output: ItemAmount {
            item: 10162065,
            count: 1,
        },
        weekly: WeeklyRule::PreserveLukeSourceWeeklyRules,
    },
    ProductRule {
        step: ProductStep::LukeBoxOpen,
        release_line: ReleaseLine::Initial90Luke,
        inputs: &LUKE_OPEN_COST,
        output: ItemAmount {
            item: 10159649,
            count: 1,
        },
        weekly: WeeklyRule::PreserveLukeSourceWeeklyRules,
    },
];
pub fn product(step: ProductStep) -> &'static ProductRule {
    match step {
        ProductStep::AntonTicketPurchase => &PRODUCT_RULES[0],
        ProductStep::LukeBoxPurchase => &PRODUCT_RULES[1],
        ProductStep::LukeBoxOpen => &PRODUCT_RULES[2],
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CountProjection {
    pub item: u32,
    pub observed_before: u64,
    pub expected_after: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewError {
    UnknownCatalogVersion,
    MissingResource(u32),
    AmbiguousResource(u32),
    AmbiguousObservedCount(u32),
    InsufficientObservedCount(u32),
    CountOverflow(u32),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanningPreview {
    pub rule: &'static ProductRule,
    /// Arithmetic projections only; no authoritative inventory, writer or receipt.
    pub projected_counts: Vec<CountProjection>,
    /// No raid entry, shop availability, bag space, binding, weekly eligibility,
    /// or transaction/rollback outcome has been evaluated.
    pub status: PreviewStatus,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewStatus {
    ProposalOnlyRequiresActualResourceAndSourceRules,
}
/// Preview one draft product transition against a resource-id inventory and
/// supplied read-only counts. IDs are existence observations, not proof of
/// authorized/synced PVF data or permission. Never use this as a live route.
pub fn preview(
    revision: u16,
    step: ProductStep,
    observed_resource_ids: &[u32],
    observed_counts: &[ItemAmount],
) -> Result<PlanningPreview, PreviewError> {
    if revision != CAP_DATA_CATALOG_REVISION {
        return Err(PreviewError::UnknownCatalogVersion);
    }
    let rule = product(step);
    let resources = rule
        .inputs
        .iter()
        .map(|x| x.item)
        .chain(std::iter::once(rule.output.item));
    for item in resources {
        match observed_resource_ids
            .iter()
            .filter(|&&id| id == item)
            .count()
        {
            0 => return Err(PreviewError::MissingResource(item)),
            1 => {}
            _ => return Err(PreviewError::AmbiguousResource(item)),
        }
    }
    let observed = |item| {
        let mut rows = observed_counts.iter().filter(|r| r.item == item);
        let count = rows.next().map_or(0, |r| r.count);
        if rows.next().is_some() {
            Err(PreviewError::AmbiguousObservedCount(item))
        } else {
            Ok(count)
        }
    };
    let mut projected_counts = Vec::with_capacity(rule.inputs.len() + 1);
    for cost in rule.inputs {
        let before = observed(cost.item)?;
        let after = before
            .checked_sub(cost.count)
            .ok_or(PreviewError::InsufficientObservedCount(cost.item))?;
        projected_counts.push(CountProjection {
            item: cost.item,
            observed_before: before,
            expected_after: after,
        });
    }
    let before = observed(rule.output.item)?;
    let after = before
        .checked_add(rule.output.count)
        .ok_or(PreviewError::CountOverflow(rule.output.item))?;
    projected_counts.push(CountProjection {
        item: rule.output.item,
        observed_before: before,
        expected_after: after,
    });
    Ok(PlanningPreview {
        rule,
        projected_counts,
        status: PreviewStatus::ProposalOnlyRequiresActualResourceAndSourceRules,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    const ALL_PROPOSED_IDS: [u32; 6] = [3341, 10099829, 490014758, 10158964, 10162065, 10159649];
    const fn item(item: u32, count: u64) -> ItemAmount {
        ItemAmount { item, count }
    }
    #[test]
    fn cap_data02_purchase_and_open_costs_are_distinct_proposals() {
        let stock = [item(3341, 50), item(10158964, 1), item(10099829, 10)];
        let anton = preview(
            1,
            ProductStep::AntonTicketPurchase,
            &ALL_PROPOSED_IDS,
            &stock,
        )
        .unwrap();
        assert_eq!(
            anton.projected_counts,
            [
                CountProjection {
                    item: 3341,
                    observed_before: 50,
                    expected_after: 0
                },
                CountProjection {
                    item: 490014758,
                    observed_before: 0,
                    expected_after: 1
                },
            ]
        );
        let luke = preview(1, ProductStep::LukeBoxPurchase, &ALL_PROPOSED_IDS, &stock).unwrap();
        assert_eq!(
            luke.projected_counts,
            [
                CountProjection {
                    item: 10158964,
                    observed_before: 1,
                    expected_after: 0
                },
                CountProjection {
                    item: 10099829,
                    observed_before: 10,
                    expected_after: 0
                },
                CountProjection {
                    item: 10162065,
                    observed_before: 0,
                    expected_after: 1
                },
            ]
        );
        // The separate box-open projection consumes only the previously
        // observed box; never charge the two purchase materials again.
        let opened = preview(
            1,
            ProductStep::LukeBoxOpen,
            &ALL_PROPOSED_IDS,
            &[item(10162065, 1)],
        )
        .unwrap();
        assert_eq!(
            opened.projected_counts,
            [
                CountProjection {
                    item: 10162065,
                    observed_before: 1,
                    expected_after: 0
                },
                CountProjection {
                    item: 10159649,
                    observed_before: 0,
                    expected_after: 1
                },
            ]
        );
        assert_eq!(
            stock,
            [item(3341, 50), item(10158964, 1), item(10099829, 10)]
        );
        assert_eq!(
            anton.status,
            PreviewStatus::ProposalOnlyRequiresActualResourceAndSourceRules
        );
        assert_eq!(
            anton.rule.weekly,
            WeeklyRule::PreserveAntonSourceWeeklyDeletion
        );
        assert_eq!(luke.rule.weekly, WeeklyRule::PreserveLukeSourceWeeklyRules);
        assert_eq!(
            opened.rule.weekly,
            WeeklyRule::PreserveLukeSourceWeeklyRules
        );
    }
    #[test]
    fn cap_data02_missing_resource_short_count_and_overflow_block_preview() {
        let enough = [item(3341, 50)];
        assert_eq!(
            preview(
                2,
                ProductStep::AntonTicketPurchase,
                &ALL_PROPOSED_IDS,
                &enough
            ),
            Err(PreviewError::UnknownCatalogVersion)
        );
        assert_eq!(
            preview(1, ProductStep::AntonTicketPurchase, &[3341], &enough),
            Err(PreviewError::MissingResource(490014758))
        );
        assert_eq!(
            preview(
                1,
                ProductStep::AntonTicketPurchase,
                &[3341, 3341, 490014758],
                &enough
            ),
            Err(PreviewError::AmbiguousResource(3341))
        );
        assert_eq!(
            preview(
                1,
                ProductStep::AntonTicketPurchase,
                &ALL_PROPOSED_IDS,
                &[item(3341, 49)]
            ),
            Err(PreviewError::InsufficientObservedCount(3341))
        );
        assert_eq!(
            preview(
                1,
                ProductStep::AntonTicketPurchase,
                &ALL_PROPOSED_IDS,
                &[item(3341, 50), item(3341, 50)]
            ),
            Err(PreviewError::AmbiguousObservedCount(3341))
        );
        assert_eq!(
            preview(
                1,
                ProductStep::AntonTicketPurchase,
                &ALL_PROPOSED_IDS,
                &[item(3341, 50), item(490014758, u64::MAX)]
            ),
            Err(PreviewError::CountOverflow(490014758))
        );
        assert_eq!(
            preview(
                1,
                ProductStep::LukeBoxPurchase,
                &ALL_PROPOSED_IDS,
                &[item(10099829, 10)]
            ),
            Err(PreviewError::InsufficientObservedCount(10158964))
        );
        assert_eq!(
            preview(
                1,
                ProductStep::LukeBoxPurchase,
                &ALL_PROPOSED_IDS,
                &[item(10099829, 9), item(10158964, 1)]
            ),
            Err(PreviewError::InsufficientObservedCount(10099829))
        );
        assert_eq!(
            preview(
                1,
                ProductStep::LukeBoxPurchase,
                &[10099829, 10158964],
                &[item(10099829, 10), item(10158964, 1)]
            ),
            Err(PreviewError::MissingResource(10162065))
        );
        assert_eq!(
            preview(
                1,
                ProductStep::LukeBoxOpen,
                &[10162065],
                &[item(10162065, 1)]
            ),
            Err(PreviewError::MissingResource(10159649))
        );
        assert_eq!(
            preview(
                1,
                ProductStep::LukeBoxOpen,
                &ALL_PROPOSED_IDS,
                &[item(10099829, 10), item(10158964, 1)]
            ),
            Err(PreviewError::InsufficientObservedCount(10162065))
        );
    }
    #[test]
    fn cap_data01_future_price_is_not_a_live_npc_quote() {
        assert_eq!(
            MATERIAL_PRICE_PROPOSALS[2],
            MaterialPriceProposal {
                item: 490986850,
                price: 6750000,
                value: 6750000,
                predicted_npc_sale: 1350000,
                evidence: PriceEvidence::FutureResourceNotSynced,
            }
        );
        assert!(MATERIAL_PRICE_PROPOSALS[..2].iter().all(|p| p.price == 1000
            && p.value == 500
            && p.predicted_npc_sale == 100
            && p.evidence == PriceEvidence::UserProposalUnverified));
    }
}
