//! R AradForge export [add skin storage]: [template, tab, account, days, ids].
//! C507/203 carries the slot only. Never trust a client skin ID or duration.
use super::*;
use std::sync::OnceLock;
const ROLE: &str = "growth_skin_vouchers";
#[derive(Deserialize)]
pub(crate) struct Voucher(pub i64, pub u8, pub bool, pub i64, pub Vec<i32>);
fn catalog() -> &'static [Voucher] {
    static DATA: OnceLock<Vec<Voucher>> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("skin_vouchers_s.json")).expect("skin voucher catalog")
    })
}
pub(crate) fn find(item: i64) -> Option<&'static Voucher> {
    if !crate::campaign86::s_profile() {
        return None;
    }
    let list = catalog();
    list.binary_search_by_key(&item, |r| r.0)
        .ok()
        .map(|i| &list[i])
}
pub(crate) struct Rights {
    managed: &'static BTreeSet<i32>,
    grants: BTreeMap<i32, (bool, i64)>,
}
impl Rights {
    pub(crate) fn read(state: &Value, old: Option<&InstantEmotes>, now: i64) -> Self {
        static MANAGED: OnceLock<BTreeSet<i32>> = OnceLock::new();
        let managed =
            MANAGED.get_or_init(|| catalog().iter().flat_map(|r| r.4.iter().copied()).collect());
        let mut grants = BTreeMap::new();
        let role = state[ROLE].as_object();
        let acct = old.map(|e| &e.vouchers);
        for &id in managed {
            let local = role.and_then(|m| m.get(&id.to_string()));
            let shared = acct.and_then(|m| m.get(&id)).copied();
            let active = |v: &i64| *v == 0 || *v > now;
            if local.is_some_and(|x| x == 0) && shared != Some(0) {
                grants.insert(id, (false, 0));
            } else if let Some(end) = shared.filter(active) {
                grants.insert(id, (true, end));
            } else if let Some(end) = local.and_then(Value::as_i64).filter(active) {
                grants.insert(id, (false, end));
            } else if shared.is_none()
                && local.is_none()
                && state["skin_choices_cn"].as_object().is_some_and(|m| {
                    m.values()
                        .any(|a| a.as_array().is_some_and(|v| v.iter().any(|x| *x == id)))
                })
            {
                // Existing R choices were made using the public catalog. Retain them.
                grants.insert(id, (false, 0));
            }
        }
        if let Some(ids) = old.and_then(|e| e.account.as_ref()) {
            for &id in ids {
                grants.insert(id, (true, 0));
            }
        }
        Self { managed, grants }
    }
    pub(crate) fn permits(&self, id: i32) -> bool {
        !self.managed.contains(&id) || self.grants.contains_key(&id)
    }
    pub(crate) fn view(&self, id: i32) -> (bool, u32) {
        self.grants
            .get(&id)
            .map(|&(a, t)| (a, t.min(i64::from(u32::MAX)) as u32))
            .unwrap_or_default()
    }
}
// Preserve R choices before replacing the selected slots. Do not import
// entries backed by a timed ledger, even after that entitlement has expired.
pub(crate) fn retain_legacy(state: &mut Value, old: Option<&InstantEmotes>) {
    let Some(old) = old else {
        return;
    };
    let Some(choices) = state["skin_choices_cn"].as_object() else {
        return;
    };
    let ids = choices
        .values()
        .filter_map(Value::as_array)
        .flatten()
        .filter_map(Value::as_i64)
        .filter_map(|i| i32::try_from(i).ok())
        .filter(|&id| {
            id > 0
                && !old.vouchers.contains_key(&id)
                && !old.account.as_ref().is_some_and(|v| v.contains(&id))
                && state[ROLE].get(id.to_string()).is_none()
                && catalog().iter().any(|r| r.4.contains(&id))
        })
        .collect::<Vec<_>>();
    if state[ROLE].is_null() || state[ROLE].is_object() {
        for id in ids {
            state[ROLE][id.to_string()] = serde_json::json!(0);
        }
    }
}
// A permanent right never becomes timed. Timed renewals extend the active
// end; expired entries start again at use. Each multi-face pack is atomic.
pub(crate) fn grant(
    rule: &Voucher,
    state: &mut Value,
    old: &mut InstantEmotes,
    now: i64,
) -> Option<bool> {
    if now <= 0 {
        return None;
    }
    retain_legacy(state, Some(old));
    let mut changed = false;
    let mut local: BTreeMap<i32, i64> = match &state[ROLE] {
        Value::Null => BTreeMap::new(),
        v => serde_json::from_value(v.clone()).ok()?,
    };
    let ledger = if rule.2 {
        &mut old.vouchers
    } else {
        &mut local
    };
    for id in &rule.4 {
        if ledger.get(id) == Some(&0) || old.account.as_ref().is_some_and(|a| a.contains(id)) {
            continue;
        }
        let end = if rule.3 == 0 {
            0
        } else {
            let until = ledger
                .get(id)
                .copied()
                .unwrap_or(0)
                .max(now)
                .checked_add(rule.3.checked_mul(86400)?)?;
            u32::try_from(until).ok()?;
            until
        };
        ledger.insert(*id, end);
        changed = true;
    }
    if !rule.2 && changed {
        state[ROLE] = serde_json::to_value(local).ok()?;
    }
    Some(changed)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn starter86_legacy_selected_and_expired_are_disjoint() {
        let mut state = serde_json::json!({"skin_choices_cn":{"2":[3],"3":[410000000,0,0,0]},"growth_skin_vouchers":{"3":1799999999}});
        let old = InstantEmotes::default();
        retain_legacy(&mut state, Some(&old));
        state["skin_choices_cn"] = serde_json::json!({});
        let rights = Rights::read(&state, Some(&old), 1800000000);
        assert!(!rights.permits(3));
        assert!(rights.permits(410000000));
        assert!(!rights.permits(410000001));
    }
    #[test]
    fn starter86_skin_catalog_roundtrip_scope_and_expiry() {
        let catalog = catalog();
        let pinned = AradCatalog::pinned().unwrap();
        assert_eq!(catalog.len(), 240);
        assert!(catalog.windows(2).all(|w| w[0].0 < w[1].0));
        let now = 1800000000;
        let mut ids = BTreeSet::new();
        for r in catalog {
            let mut state = serde_json::json!({});
            let mut old = InstantEmotes::default();
            assert_eq!(grant(r, &mut state, &mut old, now), Some(true));
            let reloaded = read_emotes(
                &serde_json::json!({"AdventureAccounts":{"a":{"Emotes":old}}}),
                "a",
            )
            .unwrap();
            let state: Value = serde_json::from_str(&state.to_string()).unwrap();
            let rights = Rights::read(&state, Some(&reloaded), now);
            let other = Rights::read(&Value::Null, Some(&reloaded), now);
            let end = Rights::read(&state, Some(&reloaded), now + r.3 * 86400);
            for &id in &r.4 {
                assert!(ids.insert(id));
                assert!(
                    pinned
                        .skins
                        .iter()
                        .any(|v| v.kind == r.1 && v.ids.contains(&id))
                );
                assert!(rights.permits(id));
                assert_eq!(other.permits(id), r.2);
                assert_eq!(end.permits(id), r.3 == 0);
            }
            let mut state = state;
            assert_eq!(grant(r, &mut state, &mut old, now + 1), Some(r.3 > 0));
            if r.3 > 0 {
                assert!(Rights::read(&state, Some(&old), now + r.3 * 86400).permits(r.4[0]));
            }
        }
        assert_eq!(ids.len(), 250);
    }
}
