//! C64 legacy single-service purchase for the sixteen source personal cargo
//! upgrades. Other cash-shop services and successful native mixed carts
//! remain independent routes; this handler never grants generic cash items.
use crate::{
    personal_cargo::cargo_capacity,
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const PRODUCTS: [(u32, i64); 16] = [
    (100063, 60),
    (100064, 120),
    (100065, 240),
    (100066, 480),
    (100067, 960),
    (100068, 1920),
    (100069, 2100),
    (101062, 2100),
    (101063, 2250),
    (103662, 2500),
    (103663, 3000),
    (103664, 4000),
    (104889, 6000),
    (104890, 9000),
    (104891, 13000),
    (104892, 18000),
];

fn offer(product: u32) -> Option<(usize, i64)> {
    PRODUCTS
        .iter()
        .enumerate()
        .find_map(|(stage, &(id, cost))| (id == product).then_some((stage, cost)))
}
fn wallet(row: Option<&CharacterRecord>) -> Result<i64, StoreError> {
    Ok(row
        .map(CharacterRecord::state)
        .transpose()?
        .and_then(|v| v.get("cera").and_then(Value::as_i64))
        .and_then(|v| i32::try_from(v).ok())
        .unwrap_or(0)
        .max(0)
        .into())
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn wallet_packet(cera: i64) -> EntryPacket {
    let mut body = vec![1];
    body.extend((cera.clamp(0, i64::from(i32::MAX)) as u32).to_le_bytes());
    body.extend([0; 8]);
    packet(0, 53, body)
}
fn product_ack(product: u32) -> EntryPacket {
    let mut body = vec![1, 0];
    body.extend(u32::MAX.to_le_bytes());
    body.extend(product.to_le_bytes());
    body.extend([0; 14]);
    packet(1, 64, body)
}
fn rejected(code: u16, product: u32, total: u32, cera: Option<i64>) -> ExpansionResult {
    let mut body = vec![0];
    body.extend(code.to_le_bytes());
    body.push(0);
    body.extend(u32::MAX.to_le_bytes());
    body.extend(product.to_le_bytes());
    body.extend(total.to_le_bytes());
    body.extend(total.to_le_bytes());
    body.extend([0; 4]);
    let mut packets = vec![packet(1, 64, body)];
    if let Some(cera) = cera {
        packets.push(wallet_packet(cera));
    }
    ExpansionResult {
        prepared: None,
        packets,
    }
}

struct Cursor<'a> {
    data: &'a [u8],
    at: usize,
}
impl Cursor<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let end = self.at.checked_add(N)?;
        let value = self.data.get(self.at..end)?.try_into().ok()?;
        self.at = end;
        Some(value)
    }
    fn byte(&mut self) -> Option<u8> {
        Some(self.take::<1>()?[0])
    }
    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take()?))
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take()?))
    }
}
struct Line {
    product: u32,
    ability: u8,
    period: u8,
    plain: bool,
}
struct Cart {
    currency: u8,
    gift: u8,
    pc: u8,
    lines: Vec<Line>,
}
fn cart(body: &[u8]) -> Option<Cart> {
    if !(19..=65536).contains(&body.len()) {
        return None;
    }
    let mut c = Cursor { data: body, at: 0 };
    let currency = c.byte()?;
    let gift = c.byte()?;
    let count = c.byte()?;
    let pc = c.byte()?;
    if !(1..=64).contains(&count) {
        return None;
    }
    let mut lines = Vec::new();
    for _ in 0..count {
        let payment = c.byte()?;
        let ability = c.byte()?;
        let period = c.byte()?;
        let product = c.u32()?;
        if product == 0 || product > i32::MAX as u32 {
            return None;
        }
        let avatars = c.byte()?;
        if avatars > 64 {
            return None;
        }
        let mut unique = BTreeSet::new();
        for _ in 0..avatars {
            let item = c.u32()?;
            c.byte()?;
            if item == 0 || item > i32::MAX as u32 || !unique.insert(item) {
                return None;
            }
        }
        let packages = c.byte()?;
        if packages > 64 {
            return None;
        }
        let mut unique = BTreeSet::new();
        for _ in 0..packages {
            let item = c.u32()?;
            let group = c.u16()?;
            c.u16()?;
            if item == 0 || item > i32::MAX as u32 || !unique.insert((item, group)) {
                return None;
            }
        }
        let related = c.u32()?;
        let slot = c.u16()?;
        lines.push(Line {
            product,
            ability,
            period,
            plain: payment == 0 && avatars == 0 && packages == 0 && related == 0 && slot == 0,
        });
    }
    (c.at == body.len()).then_some(Cart {
        currency,
        gift,
        pc,
        lines,
    })
}

pub struct ExpansionResult {
    pub prepared: Option<PreparedSessionCommand>,
    pub packets: Vec<EntryPacket>,
}

/// The caller has already checked the active online owner. The personal
/// cargo branch uses the source's legacy homogeneous service path; the
/// native cart's explicit invalid-payment cases are separately rejected.
pub fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
) -> Result<Option<ExpansionResult>, StoreError> {
    let Some(first) = body
        .get(7..11)
        .and_then(|v| v.try_into().ok())
        .map(u32::from_le_bytes)
    else {
        return Ok(None);
    };
    let Some((stage, price)) = offer(first) else {
        return Ok(None);
    };
    let amount = wallet(selected)?;
    let Some(cart) = cart(body) else {
        return Ok(Some(rejected(20, 0, 0, selected.map(|_| amount))));
    };
    if cart.lines.iter().any(|l| offer(l.product).is_none()) {
        return Ok(None);
    }
    let count = cart.lines.len();
    let total = if count > 1 { count as u32 } else { 0 };
    if cart.currency > 2 || cart.gift != 0 || cart.pc > 1 {
        return Ok(Some(rejected(20, first, total, selected.map(|_| amount))));
    }
    let plain = cart.lines.iter().all(|line| line.plain);
    if cart.currency == 1 || !plain {
        return Ok(Some(rejected(20, first, total, selected.map(|_| amount))));
    }
    let initial = &cart.lines[0];
    if count > 32
        || cart.pc != 0
        || !cart.lines.iter().all(|line| {
            line.product == initial.product
                && line.ability == initial.ability
                && line.period == initial.period
        })
    {
        // A valid native cart may advance several stages atomically and
        // carries separate service-day/cart side effects; do not fake it.
        return Ok(None);
    }
    if price * count as i64 > amount {
        return Ok(Some(rejected(11, first, 0, Some(amount))));
    }
    let Some(selected) = selected else {
        return Ok(Some(rejected(20, first, 0, Some(amount))));
    };
    if count != 1 {
        return Ok(Some(rejected(20, first, 0, Some(amount))));
    }
    let state = selected.state()?;
    if usize::from((cargo_capacity(&state) - 8) / 16) != stage {
        return Ok(Some(rejected(20, first, 0, Some(amount))));
    }
    let Ok(snapshot) = store.account_snapshot(&selected.account_id) else {
        return Ok(Some(rejected(20, first, 0, Some(amount))));
    };
    if !snapshot.characters.iter().any(|row| row == selected) {
        return Ok(Some(rejected(20, first, 0, Some(amount))));
    }
    let mut state = state;
    let left = amount - price;
    state["personal_cargo_expansion_stage"] = json!(stage + 1);
    state["cera"] = json!(left);
    let mut candidate = selected.clone();
    candidate.state_json = state.to_string();
    let Ok(saved) = store.save_native_cera_debit_stage(&snapshot, &candidate, price) else {
        return Ok(Some(rejected(20, first, 0, Some(amount))));
    };
    let capacity = cargo_capacity(&saved.character.state()?);
    let mut expansion = vec![1, 0];
    expansion.extend(capacity.to_le_bytes());
    let packets = vec![
        product_ack(first),
        packet(0, 66, expansion),
        wallet_packet(left),
    ];
    Ok(Some(ExpansionResult {
        prepared: Some(saved),
        packets,
    }))
}
