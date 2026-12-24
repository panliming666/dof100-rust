//! 合成购物篮规则：业务层提供可信商品目录，仅使用角色金币。
use crate::{Character, InventoryError, InventoryRules, ItemChange, ItemId};
use std::{collections::BTreeMap, error::Error, fmt, num::NonZeroU64};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ProductId(NonZeroU64);

impl ProductId {
    pub fn new(value: u64) -> Result<Self, PurchaseError> {
        NonZeroU64::new(value)
            .map(Self)
            .ok_or(PurchaseError::ZeroProductId)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Product {
    pub id: ProductId,
    pub item: ItemId,
    pub gold_per_unit: u64,
    pub items_per_unit: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PurchaseLine {
    pub product: ProductId,
    pub units: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PurchaseError {
    ZeroProductId,
    DuplicateProduct(ProductId),
    InvalidProduct(ProductId),
    UnknownProduct(ProductId),
    EmptyBasket,
    ZeroUnits(ProductId),
    PriceOverflow,
    QuantityOverflow(ProductId),
    InsufficientGold,
    Inventory(InventoryError),
}

impl fmt::Display for PurchaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "synthetic purchase failed: {self:?}")
    }
}
impl Error for PurchaseError {}
impl From<InventoryError> for PurchaseError {
    fn from(error: InventoryError) -> Self {
        Self::Inventory(error)
    }
}

/// 价格与发放量由可信目录确定，而非由购买请求指定。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProductCatalog {
    products: BTreeMap<ProductId, Product>,
}

impl ProductCatalog {
    pub fn new(products: impl IntoIterator<Item = Product>) -> Result<Self, PurchaseError> {
        let mut catalog = BTreeMap::new();
        for product in products {
            if product.gold_per_unit == 0 || product.items_per_unit == 0 {
                return Err(PurchaseError::InvalidProduct(product.id));
            }
            if catalog.insert(product.id, product).is_some() {
                return Err(PurchaseError::DuplicateProduct(product.id));
            }
        }
        Ok(Self { products: catalog })
    }
}

impl Character {
    /// 在同一角色快照内校验整批价格与发放量；全部成功才同时变更金币及物品。
    /// 购买方只指定商品及件数。合成目录不代表原版价格、点券或支付协议。
    pub fn purchase(
        &mut self,
        catalog: &ProductCatalog,
        rules: &InventoryRules,
        lines: &[PurchaseLine],
    ) -> Result<u64, PurchaseError> {
        if self.native_bag.is_some() {
            return Err(InventoryError::NativeSlotStateRequired.into());
        }
        if lines.is_empty() {
            return Err(PurchaseError::EmptyBasket);
        }
        let mut total = 0_u64;
        let mut grants = Vec::with_capacity(lines.len());
        for line in lines {
            if line.units == 0 {
                return Err(PurchaseError::ZeroUnits(line.product));
            }
            let product = catalog
                .products
                .get(&line.product)
                .ok_or(PurchaseError::UnknownProduct(line.product))?;
            let cost = product
                .gold_per_unit
                .checked_mul(line.units)
                .ok_or(PurchaseError::PriceOverflow)?;
            total = total
                .checked_add(cost)
                .ok_or(PurchaseError::PriceOverflow)?;
            let quantity = product
                .items_per_unit
                .checked_mul(line.units)
                .ok_or(PurchaseError::QuantityOverflow(line.product))?;
            grants.push(ItemChange::Grant {
                item: product.item,
                quantity,
            });
        }
        let remaining = self
            .gold
            .checked_sub(total)
            .ok_or(PurchaseError::InsufficientGold)?;
        // 既有背包契约负责重复物品汇总、库存数量溢出及容量约束。
        // apply_batch 失败时不修改库存；成功后赋值余额不可能失败。
        self.inventory.apply_batch(rules, &grants)?;
        self.gold = remaining;
        Ok(total)
    }
}
