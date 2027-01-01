use super::*;
use dof100_domain::native_stage_starter_product_spec::{Product, ReceiptPresence};
use serde::Serialize;
#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binding {
    #[serde(rename = "[trade]")]
    Character,
    #[serde(rename = "[account]")]
    Account,
    #[serde(rename = "[free]")]
    Free,
}
#[derive(Deserialize)]
struct Item {
    id: u32,
    quantity: u32,
    weight: Option<u32>,
    flag: Option<u8>,
    #[serde(default)]
    extra: Vec<i32>,
}
#[derive(Deserialize)]
struct Group {
    mode: String,
    items: Vec<Item>,
    category: Option<[u8; 2]>,
    upgrade: Option<u8>,
    separate: Option<u8>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Node {
    #[serde(rename = "type")]
    kind: String,
    attach_type: Binding,
    usable_period_days: u8,
    pools: Vec<Group>,
    job: Vec<Vec<String>>,
    #[serde(default)]
    sealing_removal: Vec<Vec<u32>>,
}
#[derive(Deserialize)]
pub struct StarterCatalog {
    nodes: BTreeMap<u32, Node>,
    gift: u32,
    quest: u32,
}
/// A single immutable grant. Store the absolute deadline with the instance.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Grant {
    pub id: u32,
    pub count: u32,
    pub binding: Binding,
    pub expires_at: Option<i64>,
    pub upgrade: u8,
    pub separate: u8,
    pub extra: Vec<i32>,
    pub flag: u8,
}
#[derive(Debug, Clone, Copy)]
pub enum Choice {
    Open,
    Category([u8; 2]),
    One([u8; 2], usize),
}
#[derive(Debug)]
pub struct OpenPlan {
    pub consume_box: u32,
    pub material: Option<(u32, u32)>,
    pub grants: Vec<Grant>,
}
fn deadline(now: i64, days: u8) -> Option<Option<i64>> {
    const MAX: i64 = 2_145_823_200;
    if !(1..MAX).contains(&now) {
        return None;
    }
    let base = match days {
        0 => return Some(None),
        15 => now + 86400 - (now + 7200).rem_euclid(86400),
        30 => now,
        _ => return None,
    };
    Some(Some((base + i64::from(days) * 86400).min(MAX)))
}
const JOBS: [&str; 16] = [
    "[swordman]",
    "[fighter]",
    "[gunner]",
    "[mage]",
    "[priest]",
    "[at gunner]",
    "[thief]",
    "[at fighter]",
    "[at mage]",
    "[demonic swordman]",
    "[creator mage]",
    "[at swordman]",
    "[knight]",
    "[demonic lancer]",
    "[at priest]",
    "[gun blader]",
];
impl StarterCatalog {
    pub(super) fn load(dir: &Path) -> io::Result<Self> {
        read(
            dir,
            "starter-tree.json",
            "a41a5553b1e19e0d0947363049b721abe52224f0fa033e61470393943fd04378",
        )
    }
    pub(crate) fn wearable(
        &self,
        item: u32,
        job: Option<u8>,
    ) -> Option<crate::ordinary_armor_catalog::ArmorRule> {
        let node = self.nodes.get(&item)?;
        if item != 498100001 && node.usable_period_days != 30 {
            return None;
        }
        if let Some(job) = job {
            let class = *JOBS.get(job as usize)?;
            if !node
                .job
                .iter()
                .flatten()
                .any(|j| j == "[all]" || j == class)
            {
                return None;
            }
        }
        let (internal, actor) = match node.kind.as_str() {
            "[weapon]" => (11, 12),
            "[shoulder]" => (12, 15),
            "[coat]" => (13, 14),
            "[waist]" => (14, 18),
            "[pants]" => (15, 16),
            "[shoes]" => (16, 17),
            "[amulet]" => (21, 19),
            "[wrist]" => (22, 20),
            "[ring]" => (23, 21),
            "[support]" => (18, 22),
            "[magic stone]" => (19, 23),
            "[title name]" if item == 498100001 => (17, 13),
            _ => return None,
        };
        Some(crate::ordinary_armor_catalog::ArmorRule { internal, actor })
    }
    /// C160 uses a category, a color and the complete set of selected IDs.
    /// Match the exact PVF group before deriving any equipment records.
    pub(crate) fn rental_choice(
        &self,
        id: u32,
        expires_at: Option<i64>,
        job: u8,
        now: i64,
        body: &[u8],
    ) -> Option<OpenPlan> {
        if !(498000109..=498000112).contains(&id)
            || !matches!(body.len(), 14 | 18 | 22 | 30)
            || body[body.len() - 2..] != [0, 0]
        {
            return None;
        }
        let category = [body[6], body[7]];
        let node = self.nodes.get(&id)?;
        let pool = node.pools.iter().find(|p| p.category == Some(category))?;
        let mut ids = body[8..body.len() - 2]
            .chunks_exact(4)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
            .collect::<Vec<_>>();
        // Four legacy weapon IDs collide with consumables in the preview list.
        // Translate the N client selection before validating the original grant.
        if id == 498000109 && ids.len() == 1 && crate::campaign86::n_profile() {
            ids[0] = match ids[0] {
                401030066 => 498100003,
                401010061 => 498100004,
                401020065 => 498100005,
                401040059 => 498100006,
                other => other,
            };
        }
        let choice = match pool.mode.as_str() {
            "choose_one" if ids.len() == 1 => {
                Choice::One(category, pool.items.iter().position(|i| i.id == ids[0])?)
            }
            "category_bundle" => Choice::Category(category),
            _ => return None,
        };
        let source = Grant {
            id,
            count: 1,
            binding: node.attach_type,
            expires_at,
            upgrade: 0,
            separate: 0,
            extra: vec![],
            flag: 0,
        };
        let plan = self.open(&source, job, choice, now, &mut |_| 0)?;
        let mut expected = plan.grants.iter().map(|g| g.id).collect::<Vec<_>>();
        expected.sort_unstable();
        ids.sort_unstable();
        if ids != expected
            || ids.windows(2).any(|v| v[0] == v[1])
            || plan
                .grants
                .iter()
                .any(|g| g.expires_at.is_none() || g.count != 1)
        {
            return None;
        }
        Some(plan)
    }
    /// GiftCatalog.ReadSelection. The category and the complete product list
    /// must agree. This also applies the per-piece PVF job restrictions,
    /// including classes which share an avatar model.
    pub(crate) fn appearance_choice(
        &self,
        id: u32,
        expires_at: Option<i64>,
        job: u8,
        now: i64,
        category: [u8; 2],
        ids: &[u32],
    ) -> Option<OpenPlan> {
        let node = self.nodes.get(&id)?;
        let mut pools = node.pools.iter().filter(|p| p.category == Some(category));
        let pool = pools.next()?;
        if pools.next().is_some() || node.kind != "[booster selection]" {
            return None;
        }
        let choice = match (id, pool.mode.as_str(), ids) {
            (498000102, "choose_one", [pet]) if pool.items.len() == 2 => {
                Choice::One(category, pool.items.iter().position(|i| i.id == *pet)?)
            }
            (498000101, "category_bundle", _) if ids.len() == 8 => Choice::Category(category),
            _ => return None,
        };
        let source = Grant {
            id,
            count: 1,
            binding: node.attach_type,
            expires_at,
            upgrade: 0,
            separate: 0,
            extra: vec![],
            flag: 0,
        };
        let mut plan = self.open(&source, job, choice, now, &mut |_| 0)?;
        if plan.material.is_some() || plan.grants.len() != ids.len() {
            return None;
        }
        // Match one-to-one while preserving the order sent by the client.
        for (index, selected) in ids.iter().enumerate() {
            let offset = plan.grants[index..]
                .iter()
                .position(|g| g.id == *selected)?;
            plan.grants.swap(index, index + offset);
            let grant = &plan.grants[index];
            let kind = &self.nodes.get(selected)?.kind;
            if ids[..index].contains(selected)
                || grant.count != 1
                || grant.expires_at.is_some()
                || grant.upgrade != 0
                || grant.separate != 0
                || if id == 498000101 {
                    !kind.ends_with(" avatar]") || grant.extra != [3, 0]
                } else {
                    kind != "[creature]" || !grant.extra.is_empty()
                }
            {
                return None;
            }
        }
        Some(plan)
    }
    pub(crate) fn open_fixed(
        &self,
        id: u32,
        expires_at: Option<i64>,
        job: u8,
        now: i64,
    ) -> Option<OpenPlan> {
        let node = self.nodes.get(&id)?;
        if node.pools.iter().any(|p| p.mode != "fixed") {
            return None;
        }
        let source = Grant {
            id,
            count: 1,
            binding: node.attach_type,
            expires_at,
            upgrade: 0,
            separate: 0,
            extra: vec![],
            flag: 0,
        };
        self.open(&source, job, Choice::Open, now, &mut |_| 0)
    }
    pub fn item_count(&self) -> usize {
        self.nodes.len()
    }
    /// Called for the original quest transition only. Never compensate an old save.
    pub fn quest_reward(&self, quest: u32, receipt: ReceiptPresence) -> Option<Grant> {
        if quest != self.quest
            || receipt != ReceiptPresence::ConfirmedAbsent
            || self.gift != Product::Starter.item_id()
        {
            return None;
        }
        Some(Grant {
            id: self.gift,
            count: 1,
            binding: self.nodes.get(&self.gift)?.attach_type,
            expires_at: None,
            upgrade: 0,
            separate: 0,
            extra: vec![],
            flag: 0,
        })
    }
    /// Input must come from the owner's current inventory. One plan consumes one
    /// box, the listed key if any, and grants all children in the same transaction.
    pub fn open(
        &self,
        source: &Grant,
        job: u8,
        choice: Choice,
        now: i64,
        rng: &mut impl FnMut(u32) -> u32,
    ) -> Option<OpenPlan> {
        let node = self.nodes.get(&source.id)?;
        let class = *JOBS.get(job as usize)?;
        if source.count == 0
            || node.pools.is_empty()
            || source.binding != node.attach_type
            || source.expires_at.is_some() != (node.usable_period_days > 0)
            || source.expires_at.is_some_and(|t| t <= now)
        {
            return None;
        }
        let mut grants = Vec::new();
        for p in &node.pools {
            let items: &[Item] = match (p.mode.as_str(), choice) {
                ("fixed", Choice::Open) => &p.items,
                ("random" | "weighted", Choice::Open) => {
                    std::slice::from_ref(draw(&p.items, |x| x.weight.unwrap_or_default(), rng)?)
                }
                ("category_bundle", Choice::Category(c)) | ("choose_one", Choice::One(c, _)) => {
                    if p.category != Some(c) {
                        continue;
                    }
                    if source.id == 498000109
                        && [0, 3, 4, 7, 8, 5, 10, 2, 6, 14, 15, 1, 11, 12, 9, 13][job as usize]
                            != c[0]
                    {
                        return None;
                    }
                    if let Choice::One(_, index) = choice {
                        std::slice::from_ref(p.items.get(index)?)
                    } else {
                        &p.items
                    }
                }
                _ => return None,
            };
            for item in items {
                let child = self.nodes.get(&item.id)?;
                if p.category.is_some()
                    && !child.job.is_empty()
                    && !child
                        .job
                        .iter()
                        .flatten()
                        .any(|j| j == "[all]" || j == class)
                {
                    return None;
                }
                grants.push(Grant {
                    id: item.id,
                    count: item.quantity,
                    binding: child.attach_type,
                    expires_at: deadline(now, child.usable_period_days)?,
                    upgrade: p.upgrade.unwrap_or(0),
                    separate: p.separate.unwrap_or(0),
                    extra: item.extra.clone(),
                    flag: item.flag.unwrap_or(0),
                });
            }
        }
        let material = match node.sealing_removal.first().map(Vec::as_slice) {
            None | Some([_, _, 0, ..]) => None,
            Some([_, id, count, ..]) => Some((*id, *count)),
            _ => return None,
        };
        (!grants.is_empty()).then_some(OpenPlan {
            consume_box: source.id,
            material,
            grants,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::deadline;
    #[test]
    fn each_box_gets_the_next_service_reset_but_equipment_uses_creation_time() {
        const DAY: i64 = 86400;
        let reset = 20000 * DAY - 7200;
        assert_eq!(deadline(reset - 1, 15), Some(Some(reset + 15 * DAY)));
        assert_eq!(deadline(reset, 15), Some(Some(reset + 16 * DAY)));
        assert_eq!(deadline(reset + 1, 30), Some(Some(reset + 1 + 30 * DAY)));
        assert_eq!(deadline(reset, 0), Some(None));
        assert_eq!(deadline(reset, 1), None);
        assert_eq!(deadline(i64::MAX, 30), None);
    }
}
