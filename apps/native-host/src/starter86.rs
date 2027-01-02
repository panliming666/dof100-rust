//! Stage I newcomer pack. Only the first successful C34 for 3145 can issue it.
//! A native C160 consumes exactly one held box. Never auto-open its children.
use crate::{
    dark_remodel::{GiftPlan, Reward},
    stage_resources::Grant,
    store::{CharacterRecord, StoreError},
    tutorial_flags,
};
use dof100_domain::native_stage_starter_product_spec::{Product, ReceiptPresence};
use serde_json::{Value, json};

pub(crate) mod selection;
const JAR_BOX: i64 = 498000103;
const LEGACY_BOX: i64 = 498000108;
const HAMMER: i64 = 10007367;
const RENTAL_PACKAGE: i64 = 498000107;
const GIFT: i64 = Product::Starter.item_id() as i64;
pub(crate) const CAPSULE: i64 = Product::Level86.item_id() as i64;
pub(crate) fn enabled() -> bool {
    crate::campaign86::single_awakening()
}
// The legacy writer can return the original state on malformed expiry.
// A staged grant must not survive that rollback.
pub(crate) fn write_spend(
    state: &Value,
    expected: &[(i32, i64, i64)],
    now: i64,
) -> Result<Option<Value>, StoreError> {
    let next = crate::period_inventory::write_remaining_inventory(state, expected, now)?;
    if enabled() {
        let mut actual = crate::period_inventory::effective_inventory(&next, now);
        let mut wanted = expected.to_vec();
        actual.sort_unstable();
        wanted.sort_unstable();
        if actual != wanted {
            return Ok(None);
        }
    }
    Ok(Some(next))
}
pub(crate) fn is_box(item: i64) -> bool {
    if item == LEGACY_BOX {
        return crate::campaign86::k_profile();
    }
    matches!(
        item,
        GIFT | 498000101..=498000103 | 498000105 | 498000107 | 498000109..=498000112
    ) && enabled()
}
fn catalog() -> Result<&'static crate::stage_resources::StarterCatalog, StoreError> {
    crate::stage_resources::configured()?
        .map(|pack| &pack.starter)
        .ok_or(StoreError::InvalidRecord)
}
pub(crate) fn wear_rule(
    item: i64,
    job: Option<u8>,
) -> Option<crate::ordinary_armor_catalog::ArmorRule> {
    if !enabled() {
        return None;
    }
    catalog().ok()?.wearable(item.try_into().ok()?, job)
}

fn legacy_client_template(item: i64) -> i64 {
    match item {
        498100003 => 401030066,
        498100004 => 401010061,
        498100005 => 401020065,
        498100006 => 401040059,
        other => other,
    }
}

/// The growth PVF retains these four starter weapon instances under legacy
/// server IDs which the client also uses for unrelated stackable items. Keep
/// the server identity for rental/craft/repair compatibility, but project the
/// original weapon template on the wire.
pub(crate) fn client_template(item: i64) -> i64 {
    if enabled() {
        legacy_client_template(item)
    } else {
        item
    }
}

/// Native wear requests echo the wire template. Normalize it back to the
/// retained starter instance before validating the authoritative bag.
pub(crate) fn canonical_template(item: i64) -> i64 {
    if !enabled() {
        return item;
    }
    match item {
        401030066 => 498100003,
        401010061 => 498100004,
        401020065 => 498100005,
        401040059 => 498100006,
        other => other,
    }
}
fn place(state: &Value, bag: &mut Vec<(i32, i64, i64)>, grant: &Grant) -> Option<i32> {
    let first = match grant.id {
        498100001 | 498100002 => 9,
        _ if grant.expires_at.is_some()
            && grant.id >= 100000000
            && !(498000107..=498000112).contains(&grant.id) =>
        {
            9
        }
        3330 | 10007367 => 121,
        id if i64::from(id) == crate::classic_jar::JAR && crate::campaign86::k_profile() => 65,
        498000001..=498000008 | 498000101..=498000103 | 498000105 | 498000107..=498000112 | 51 => {
            65
        }
        _ => return None,
    };
    let end = first + 31 + tutorial_flags::expansion(state);
    let slot = (first..=end).find(|s| {
        !bag.iter().any(|r| r.0 == *s) && !crate::terranium_sale::locked_for_craft(state, *s)
    })?;
    bag.push((slot, grant.id.into(), grant.count.into()));
    Some(slot)
}
pub(crate) fn issue(state: &Value, bag: &mut Vec<(i32, i64, i64)>) -> Result<bool, StoreError> {
    if crate::quests::ids(state, "completed_quests")?.contains(&3145) {
        return Ok(false);
    }
    let grant = catalog()?
        .quest_reward(3145, ReceiptPresence::ConfirmedAbsent)
        .ok_or(StoreError::InvalidRecord)?;
    Ok(place(state, bag, &grant).is_some())
}
pub(crate) fn gift(
    row: &CharacterRecord,
    body: &[u8],
    opcode: u16,
    now: i64,
) -> Result<Option<(GiftPlan, CharacterRecord)>, StoreError> {
    let package =
        opcode == 510 && body.len() == 3 && body[2] == 0 && crate::campaign86::k_profile();
    if row.level == 0 || !package && (opcode != 160 || body.len() < 6) {
        return Ok(None);
    }
    let opens = if package {
        1
    } else {
        u32::from_le_bytes(body[2..6].try_into().unwrap())
    };
    let slot = u16::from_le_bytes(body[..2].try_into().unwrap());
    let state = row.state()?;
    if !crate::bag_protection::category_position_open(&state, slot, (65, 120))
        || crate::terranium_sale::locked_for_craft(&state, slot.into())
    {
        return Ok(None);
    }
    let mut inventory = tutorial_flags::inventory(&state, now);
    let mut held = inventory
        .iter()
        .enumerate()
        .filter(|(_, i)| i.0 == i32::from(slot));
    let Some((at, &(_, source, count))) = held.next() else {
        return Ok(None);
    };
    if held.next().is_some()
        || !is_box(source)
        || package && source != RENTAL_PACKAGE
        || !(1..=60).contains(&opens)
        || count < i64::from(opens)
        || source != LEGACY_BOX && (count != 1 || opens != 1)
    {
        return Ok(None);
    }
    let expires = state["adventure_item_expiry"][slot.to_string()]
        .as_array()
        .filter(|v| v.len() == 2 && v[0].as_i64() == Some(source))
        .and_then(|v| v[1].as_i64());
    let catalog = catalog()?;
    if matches!(source, 498000101 | 498000102) {
        return selection::gift(row, body, source as u32, expires, now);
    }
    let rental = matches!(source, 498000109..=498000112);
    let fixed = package || body.len() == 6 || body.len() == 8 && body[6..] == [0, 0];
    let planned =
        if crate::campaign86::k_profile() && fixed && matches!(source, JAR_BOX | LEGACY_BOX) {
            Some(crate::stage_resources::OpenPlan {
                consume_box: source as u32,
                material: None,
                grants: vec![Grant {
                    id: crate::classic_jar::JAR as u32,
                    count: if source == JAR_BOX { 60 } else { opens },
                    binding: crate::stage_resources::Binding::Account,
                    expires_at: None,
                    upgrade: 0,
                    separate: 0,
                    extra: vec![],
                    flag: 0,
                }],
            })
        } else if rental {
            catalog.rental_choice(source as u32, expires, row.job, now, body)
        } else if fixed {
            catalog.open_fixed(source as u32, expires, row.job, now)
        } else {
            None
        };
    let Some(plan) = planned else {
        return Ok(None);
    };
    if plan.material.is_some() || (source == GIFT && plan.grants.len() != 15) {
        return Ok(None);
    }
    let mut next = state.clone();
    if count == i64::from(opens) {
        inventory.remove(at);
        if !tutorial_flags::clear_position(&mut next, &state, slot.into(), false, now) {
            return Ok(None);
        }
    } else {
        inventory[at].2 -= i64::from(opens);
    }
    if source == LEGACY_BOX && !take_hammers(&mut next, &state, &mut inventory, opens, now) {
        return Ok(None);
    }
    let mut deadlines = vec![];
    let mut rewards = vec![];
    for grant in &plan.grants {
        let existing = inventory.iter_mut().find(|r| {
            i64::from(grant.id) == crate::classic_jar::JAR
                && r.1 == crate::classic_jar::JAR
                && (65..=96 + tutorial_flags::expansion(&state)).contains(&r.0)
                && !crate::terranium_sale::locked_for_craft(&state, r.0)
                && r.2 > 0
                && r.2 <= i64::from(i32::MAX) - i64::from(grant.count)
        });
        let target = if let Some(stack) = existing {
            stack.2 += i64::from(grant.count);
            stack.0
        } else if let Some(slot) = place(&state, &mut inventory, grant) {
            slot
        } else {
            return Ok(None);
        };
        if let Some(until) = grant.expires_at {
            deadlines.push((target, grant, until));
        }
        rewards.push(Reward {
            item: grant.id.into(),
            count: grant.count.into(),
            kind: "etc".into(),
            model: 3,
            ability: 0,
            upgrade: grant.upgrade.into(),
            forge: grant.separate,
        });
    }
    let Some(mut candidate) =
        tutorial_flags::write_received_items(row, next, &inventory, now, |item| {
            crate::repair_catalog::max_durability(item as u32).ok()
        })?
    else {
        return Ok(None);
    };
    let mut after = candidate.state()?;
    for (target, grant, until) in deadlines {
        let item = grant.id;
        if rental {
            if !after["equipment_craft"].is_null() && !after["equipment_craft"].is_object() {
                return Ok(None);
            }
            after["equipment_craft"][target.to_string()] = json!({"Item":item,"GrowthUntil":until,"Upgrade":grant.upgrade,"Forge":grant.separate,"NoDisassembly":true,"NoEpicExchange":true});
            continue;
        }
        if !after["adventure_item_expiry"].is_null() && !after["adventure_item_expiry"].is_object()
        {
            return Ok(None);
        }
        after["adventure_item_expiry"][target.to_string()] = json!([item, until]);
    }
    candidate.state_json = crate::source_state_json::state(&after)?;
    inventory.sort_by_key(|r| r.0);
    let mut actual = tutorial_flags::inventory(&after, now);
    actual.sort_by_key(|r| r.0);
    if inventory != actual {
        return Ok(None);
    }
    Ok(Some((
        GiftPlan {
            slot,
            source,
            open_count: opens,
            inventory,
            rewards,
            new_avatar_slots: vec![],
        },
        candidate,
    )))
}

// Legacy J boxes came with a hammer each. Only mutate the candidate so a
// missing key or full reward bag rolls back both sides together.
fn take_hammers(
    next: &mut Value,
    state: &Value,
    bag: &mut Vec<(i32, i64, i64)>,
    opens: u32,
    now: i64,
) -> bool {
    let mut remaining = i64::from(opens);
    for (slot, item, count) in bag.iter_mut() {
        if *item != HAMMER
            || *count <= 0
            || !crate::terranium_sale::material_slot(state, *slot)
            || crate::terranium_sale::locked_for_craft(state, *slot)
        {
            continue;
        }
        let spent = remaining.min(*count);
        remaining -= spent;
        *count -= spent;
        if *count == 0 && !tutorial_flags::clear_position(next, state, *slot, false, now) {
            return false;
        }
        if remaining == 0 {
            break;
        }
    }
    bag.retain(|r| r.1 != HAMMER || r.2 != 0);
    remaining == 0
}
// Exact [any quest clear] lists from the stage-I main and achievement tickets.
// Do not derive them from a level range or an event flag.
const MAIN: &[u32; 671] = &[
    62, 63, 677, 2002, 2631, 2632, 2670, 2671, 2672, 2673, 2674, 2675, 2676, 2677, 2678, 2679,
    2900, 2948, 2958, 2967, 2973, 3100, 3101, 3102, 3103, 3104, 3105, 3106, 3107, 3108, 3109, 3110,
    3111, 3112, 3113, 3114, 3115, 3116, 3117, 3118, 3119, 3120, 3121, 3122, 3123, 3124, 3125, 3126,
    3127, 3128, 3129, 3130, 3131, 3132, 3133, 3134, 3135, 3136, 3137, 3138, 3139, 3140, 3141, 3142,
    3143, 3144, 3146, 3147, 3148, 3149, 3150, 3151, 3152, 3153, 3154, 3155, 3156, 3158, 3159, 3160,
    3161, 3162, 3163, 3164, 3165, 3166, 3167, 3168, 3169, 3170, 3171, 3172, 3173, 3174, 3175, 3176,
    3177, 3178, 3179, 3180, 3181, 3182, 3184, 3185, 3186, 3187, 3188, 3189, 3190, 3191, 3192, 3193,
    3194, 3195, 3196, 3197, 3198, 3199, 3200, 3201, 3202, 3203, 3204, 3205, 3206, 3207, 3208, 3209,
    3210, 3211, 3212, 3213, 3214, 3215, 3216, 3217, 3218, 3219, 3220, 3221, 3222, 3223, 3224, 3225,
    3226, 3227, 3228, 3229, 3230, 3231, 3232, 3233, 3234, 3235, 3236, 3237, 3238, 3239, 3240, 3241,
    3242, 3243, 3244, 3245, 3246, 3247, 3248, 3249, 3250, 3251, 3252, 3253, 3254, 3255, 3256, 3257,
    3258, 3259, 3260, 3261, 3262, 3263, 3264, 3265, 3266, 3267, 3268, 3269, 3270, 3271, 3272, 3273,
    3274, 3275, 3276, 3277, 3278, 3279, 3280, 3281, 3282, 3283, 3284, 3285, 3286, 3287, 3288, 3289,
    3290, 3291, 3292, 3293, 3294, 3295, 3296, 3297, 3298, 3299, 3300, 3319, 3320, 3321, 3322, 3323,
    3324, 3325, 3326, 3327, 3328, 3329, 3330, 3331, 3332, 3333, 3334, 3335, 3336, 3337, 3338, 3339,
    3340, 3341, 3342, 3343, 3344, 3345, 3346, 3347, 3348, 3349, 3350, 3351, 3352, 3353, 3354, 3355,
    3356, 3357, 3362, 3367, 3372, 3377, 3382, 3387, 3392, 3398, 3403, 3408, 3413, 3418, 3427, 3428,
    3429, 3430, 3431, 3432, 3433, 3434, 3435, 3436, 3437, 3438, 3439, 3440, 3441, 3442, 3443, 3444,
    3445, 3446, 3447, 3448, 3449, 3450, 3451, 3452, 3453, 3454, 3455, 3456, 3457, 3458, 3459, 3460,
    3461, 3462, 3463, 3464, 3465, 3466, 3467, 3468, 3469, 3470, 3471, 3478, 3479, 3480, 3481, 3482,
    3483, 3484, 3485, 3486, 3487, 3488, 3489, 3490, 3491, 3492, 3493, 3494, 3495, 3496, 3497, 3498,
    3499, 3503, 3504, 3505, 3506, 3507, 3508, 3509, 3512, 3513, 3514, 3515, 3516, 3517, 3518, 3519,
    3520, 3521, 3522, 3523, 3524, 3525, 3526, 3527, 3528, 3529, 3530, 3531, 3532, 3533, 3534, 3535,
    3536, 3537, 3538, 3539, 3540, 3541, 3542, 3543, 3544, 3545, 3546, 3547, 3548, 3549, 3550, 3551,
    3552, 3553, 3554, 3568, 3569, 3570, 3571, 3572, 3573, 3574, 3575, 3577, 3578, 3579, 3580, 3581,
    3582, 3583, 3584, 3585, 3586, 3587, 3593, 3594, 3595, 3596, 3597, 3598, 3599, 3600, 3601, 3602,
    3603, 3604, 3605, 3615, 3616, 3617, 3618, 3619, 3620, 3621, 3622, 3623, 3624, 3625, 3626, 3627,
    3628, 3629, 3630, 3631, 3632, 3633, 3634, 3635, 3636, 3637, 3638, 3639, 3640, 3641, 3642, 3643,
    3644, 3645, 3646, 3647, 3648, 3649, 3650, 3651, 3652, 3653, 3654, 3655, 3656, 3657, 3658, 3659,
    3660, 3661, 3662, 3663, 3664, 3665, 3666, 3667, 3668, 3669, 3670, 3671, 3672, 3673, 3674, 3675,
    3676, 3677, 3678, 3679, 3696, 3697, 3698, 3699, 3708, 3709, 3710, 3729, 3730, 3731, 3732, 3733,
    3734, 3735, 3736, 3737, 3738, 3739, 3740, 3741, 3742, 3743, 3744, 3745, 3746, 3747, 3748, 3749,
    3750, 3751, 3752, 3753, 3754, 3755, 3756, 3757, 3768, 3769, 3770, 3771, 3772, 3773, 3774, 3775,
    3776, 3777, 3778, 3779, 3830, 3833, 3834, 3835, 3836, 3838, 3839, 3840, 3843, 3844, 3845, 3846,
    3849, 3850, 3851, 3858, 3859, 3860, 3861, 3864, 3865, 3866, 3867, 3868, 3869, 3870, 3871, 3872,
    3873, 3874, 3875, 3876, 3877, 3881, 3882, 3883, 3919, 3921, 3923, 3924, 3925, 3926, 3927, 3928,
    3929, 3930, 3931, 3933, 3934, 3939, 3940, 3941, 3942, 3944, 4391, 4539, 4740, 4741, 4742, 4743,
    4744, 4745, 4873, 4875, 4876, 4894, 4915, 5650, 5651, 5652, 5653, 5654, 5759, 5760, 5782, 5783,
    5928, 5929, 6250, 6875, 6880, 6924, 6925, 7339, 7340, 7341, 7342, 7343, 7344, 7345, 8702, 8703,
    8704, 8705, 8706, 8709, 8710, 8927, 8928, 8929, 8930, 8931, 8932, 8933, 10022, 10023, 10024,
    10025, 10026, 10100, 10103, 10104, 10105, 10106, 10107, 10108, 12735, 12746, 12786, 12791,
    12829, 13200, 13601, 13602, 13603, 13604, 13605, 13606, 13607, 13608, 13609, 13610, 13611,
    13612, 13613, 20698, 20699, 20700, 20701,
];
const ACHIEVEMENT: &[u32; 208] = &[
    6501, 6502, 6503, 6504, 6505, 6506, 6507, 6508, 6509, 6510, 6511, 6512, 6513, 6514, 6515, 6516,
    6517, 6518, 6519, 6520, 6521, 6522, 6523, 6524, 6525, 6526, 6527, 6528, 6529, 6530, 6532, 6533,
    6534, 6535, 6536, 6537, 6538, 6539, 6540, 6541, 6542, 6543, 6544, 6545, 6546, 6547, 6548, 6549,
    6550, 6551, 6552, 6553, 6554, 6555, 6556, 6557, 6558, 6559, 6560, 6561, 6562, 6565, 6566, 6567,
    6568, 6569, 6570, 6571, 6572, 6573, 6574, 6575, 6576, 6577, 6578, 6579, 6580, 6581, 6582, 6583,
    6584, 6585, 6586, 6587, 6588, 6589, 6590, 6591, 6592, 6593, 6594, 6595, 6597, 6598, 6600, 6601,
    6602, 6603, 6604, 6605, 6606, 6607, 6608, 6609, 6610, 6611, 6612, 6613, 6614, 6615, 6616, 6617,
    6618, 6619, 6620, 6621, 6622, 6623, 6624, 6625, 6626, 6627, 6628, 6629, 6630, 6631, 6632, 6633,
    6634, 6635, 6636, 6637, 6638, 6639, 6640, 6641, 6642, 6643, 6644, 6645, 6646, 6647, 6648, 6649,
    6650, 6652, 6653, 6654, 6655, 6656, 6657, 6658, 6659, 6660, 6661, 6662, 6698, 6713, 6714, 6715,
    6716, 6717, 6718, 6726, 6727, 6728, 6729, 6730, 6731, 6732, 6733, 6734, 6735, 6736, 6737, 6738,
    6739, 6740, 6741, 6742, 6743, 6744, 6745, 6746, 6747, 6748, 6749, 6750, 6751, 6752, 6753, 6771,
    6772, 7012, 7013, 7014, 7015, 7016, 7017, 7018, 7019, 7020, 7021, 7022, 7023, 7024, 7025, 7026,
];

pub(crate) fn coupon(
    row: &CharacterRecord,
    item: i64,
    old: &[u32],
) -> Result<Vec<u32>, StoreError> {
    let list: &[u32] = match item {
        498000002 => MAIN,
        498000003 => ACHIEVEMENT,
        _ => return Err(StoreError::InvalidRecord),
    };
    let quests = crate::quests::NativeQuestCatalog::pinned()?;
    let state = row.state()?;
    let active = crate::quests::accepted_ids(&state)?;
    let completed = old
        .iter()
        .copied()
        .collect::<std::collections::BTreeSet<_>>();
    let mut route = Vec::new();
    for &id in list {
        if !quests.knows_quest(id)
            || quests.awakening(id) > 0
            || id == 3145
            || dof100_domain::native_stage_starter_product_spec::known_excluded_from_general_coupon(
                id,
            )
        {
            return Err(StoreError::InvalidRecord);
        }
        if completed.contains(&id)
            || (crate::quests::northmyre(id)
                && completed.iter().copied().any(crate::quests::northmyre))
        {
            continue;
        }
        if quests.character_eligible_state(row, &state, id, &active, &completed)? {
            route.push(id);
        }
    }
    Ok(route)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::growth_equip_ticket::plan;
    const NOW: i64 = 1798300000;

    #[test]
    fn starter86_legacy_weapon_wire_aliases_are_exact() {
        assert_eq!(legacy_client_template(498100003), 401030066);
        assert_eq!(legacy_client_template(498100004), 401010061);
        assert_eq!(legacy_client_template(498100005), 401020065);
        assert_eq!(legacy_client_template(498100006), 401040059);
        assert_eq!(legacy_client_template(498100007), 498100007);
    }
    fn role() -> CharacterRecord {
        CharacterRecord{id:1,account_id:"trial".into(),slot:0,name:"test".into(),level:1,job:2,state_json:json!({"level":1,"job":2,"grow_type":1,"gold":999,"inventory":[[65,GIFT,1]],"equipment":[],"created":1700000000,"tutorial_finished":true,"accepted_quests":[],"completed_quests":[3145],"skills":[]}).to_string(),favorite_slot:0,other:Default::default()}
    }
    fn position(r: &CharacterRecord, id: i64) -> i32 {
        tutorial_flags::inventory(&r.state().unwrap(), NOW)
            .into_iter()
            .find(|i| i.1 == id)
            .unwrap()
            .0
    }
    #[test]
    #[ignore = "requires private 86 I indices"]
    fn expiry_rollback_cannot_grant_a_free_level() {
        assert!(enabled());
        let state = json!({"inventory":[[65,CAPSULE,1],[66,498000103,1]],"adventure_item_expiry":{"66":[]}});
        let remaining = [(66, 498000103, 1)];
        assert_eq!(
            crate::period_inventory::write_remaining_inventory(&state, &remaining, NOW).unwrap(),
            state
        );
        assert!(write_spend(&state, &remaining, NOW).unwrap().is_none());
    }
    fn open(r: &CharacterRecord, id: i64) -> CharacterRecord {
        let mut body = (position(r, id) as u16).to_le_bytes().to_vec();
        body.extend(1u32.to_le_bytes());
        gift(r, &body, 160, NOW).unwrap().unwrap().1
    }
    #[test]
    #[ignore = "requires private 86 K indices"]
    fn starter86_k_fixed_package_and_jar_exchange() {
        if !crate::campaign86::k_profile() {
            return;
        }
        let starter = open(&role(), GIFT);
        let slot = position(&starter, RENTAL_PACKAGE) as u16;
        let [lo, hi] = slot.to_le_bytes();
        assert!(gift(&starter, &[lo, hi, 1], 510, NOW).unwrap().is_none());
        assert!(
            gift(
                &starter,
                &[position(&starter, JAR_BOX) as u8, 0, 0],
                510,
                NOW
            )
            .unwrap()
            .is_none()
        );
        let (plan, next) = gift(&starter, &[lo, hi, 0], 510, NOW).unwrap().unwrap();
        assert_eq!(plan.rewards.len(), 4);
        assert!(gift(&next, &[lo, hi, 0], 510, NOW).unwrap().is_none());
        assert_eq!(
            next.state().unwrap(),
            open(&starter, RENTAL_PACKAGE).state().unwrap()
        );
        let jars = open(&next, JAR_BOX);
        let items = tutorial_flags::inventory(&jars.state().unwrap(), NOW);
        assert!(
            items
                .iter()
                .any(|r| r.1 == crate::classic_jar::JAR && r.2 == 60)
        );
        assert!(
            items
                .iter()
                .all(|r| !matches!(r.1, HAMMER | LEGACY_BOX | JAR_BOX))
        );
        let mut old = role();
        let mut state = old.state().unwrap();
        state["inventory"] = json!([
            [65, LEGACY_BOX, 60],
            [66, crate::classic_jar::JAR, 2],
            [121, HAMMER, 59],
            [122, HAMMER, 1]
        ]);
        state["sort_lock"] = json!({"122":true});
        old.state_json = state.to_string();
        let all = [65, 0, 60, 0, 0, 0];
        assert!(gift(&old, &all, 160, NOW).unwrap().is_none());
        state["sort_lock"] = json!({});
        old.state_json = state.to_string();
        let one = open(&old, LEGACY_BOX);
        assert_eq!(
            one.state().unwrap()["inventory"],
            json!([
                [65, LEGACY_BOX, 59],
                [66, crate::classic_jar::JAR, 3],
                [121, HAMMER, 58],
                [122, HAMMER, 1]
            ])
        );
        assert!(gift(&one, &all, 160, NOW).unwrap().is_none());
        let (_, done) = gift(&old, &all, 160, NOW).unwrap().unwrap();
        assert_eq!(
            done.state().unwrap()["inventory"],
            json!([[66, crate::classic_jar::JAR, 62]])
        );
        assert!(gift(&done, &all, 160, NOW).unwrap().is_none());
    }
    #[test]
    #[ignore = "requires private 86 I indices"]
    fn starter_claim_and_expiring_boxes() {
        if !enabled() {
            assert!(!is_box(GIFT));
            return;
        }
        let mut bag = vec![];
        assert!(issue(&json!({"completed_quests":[]}), &mut bag).unwrap());
        assert_eq!(bag, [(65, GIFT, 1)]);
        assert!(!issue(&role().state().unwrap(), &mut bag).unwrap());
        let mut full = role();
        let mut state = full.state().unwrap();
        for slot in 9..=40 {
            state["inventory"]
                .as_array_mut()
                .unwrap()
                .push(json!([slot, 20008, 1]));
        }
        full.state_json = state.to_string();
        let body = [65, 0, 1, 0, 0, 0];
        assert!(gift(&full, &body, 160, NOW).unwrap().is_none());
        let r = open(&role(), GIFT);
        assert_eq!(
            tutorial_flags::inventory(&r.state().unwrap(), NOW).len(),
            15
        );
        assert!(gift(&r, &body, 160, NOW).unwrap().is_none());
        let slot = position(&r, 498000107);
        let end = r.state().unwrap()["adventure_item_expiry"][slot.to_string()][1]
            .as_i64()
            .unwrap();
        assert!((NOW + 15 * 86400..=NOW + 16 * 86400).contains(&end));
        let mut use_box = (slot as u16).to_le_bytes().to_vec();
        use_box.extend(1u32.to_le_bytes());
        assert!(gift(&r, &use_box, 160, end).unwrap().is_none());
        let next = open(&r, 498000107);
        for id in 498000109..=498000112 {
            let idx = position(&next, id);
            assert_eq!(
                next.state().unwrap()["adventure_item_expiry"][idx.to_string()][1],
                end
            );
        }
        let next = open(&next, 498000105);
        let bag = tutorial_flags::inventory(&next.state().unwrap(), NOW);
        assert!(bag.iter().any(|i| i.1 == 3330 && i.2 == 600));
    }
    #[test]
    #[ignore = "requires private growth N indexes"]
    fn starter86_rental_durability_and_repair_prices() {
        if !enabled() {
            return;
        }
        use crate::repair_catalog::{max_durability, repair_price};
        for (item, max) in (498100003..=498100017).zip([
            45u16, 45, 45, 48, 48, 48, 40, 34, 45, 45, 45, 45, 45, 45, 45,
        ]) {
            assert_eq!(max_durability(item).unwrap(), max);
            assert!(repair_price(item, 0, 10, false).unwrap().is_some());
        }
        assert_eq!(
            repair_price(498100003, 20, 10, true).unwrap(),
            repair_price(401030066, 20, 10, true).unwrap()
        );
        assert_eq!(max_durability(498100018).unwrap(), 0);
    }
    #[test]
    #[ignore = "requires private growth N indexes"]
    fn starter86_sword_previews_preserve_rental_grants() {
        if !crate::campaign86::n_profile() {
            return;
        }
        let mut row = role();
        row.job = 0;
        let mut state = row.state().unwrap();
        state["job"] = json!(0);
        row.state_json = state.to_string();
        let r = open(&open(&row, GIFT), 498000107);
        let slot = position(&r, 498000109);
        let end = r.state().unwrap()["adventure_item_expiry"][slot.to_string()][1]
            .as_i64()
            .unwrap();
        for (preview, grant) in [
            (401030066u32, 498100003),
            (401010061, 498100004),
            (401020065, 498100005),
            (401040059, 498100006),
            (401000066, 401000066),
        ] {
            let mut body = (slot as u16).to_le_bytes().to_vec();
            body.extend([1, 0, 0, 0, 0, 0]);
            body.extend(preview.to_le_bytes());
            body.extend([0, 0]);
            assert!(gift(&r, &body, 160, end).unwrap().is_none());
            let (plan, next) = gift(&r, &body, 160, NOW).unwrap().unwrap();
            assert_eq!(plan.rewards.len(), 1);
            let idx = position(&next, grant);
            let after = next.state().unwrap();
            let max = crate::repair_catalog::max_durability(grant as u32).unwrap();
            assert_eq!(max, crate::repair_catalog::max_durability(preview).unwrap());
            assert!(max > 0);
            assert_eq!(after["durability"][idx.to_string()], max);
            let packet = crate::ordinary3_pickup::item_update(&after, idx, grant, 1, max).unwrap();
            assert_eq!(packet[14..16], max.to_le_bytes());
            let craft = &after["equipment_craft"][idx.to_string()];
            assert_eq!(craft["GrowthUntil"], NOW + 30 * 86400);
            assert_eq!(craft["Upgrade"], 10);
            assert_eq!(craft["Forge"], 5);
            assert!(gift(&next, &body, 160, NOW).unwrap().is_none());
            body[6] = 4;
            assert!(gift(&r, &body, 160, NOW).unwrap().is_none());
        }
    }
    #[test]
    #[ignore = "requires private 86 I indices"]
    fn starter_rental_selection() {
        if !enabled() {
            return;
        }
        let mut r = open(&open(&role(), GIFT), 498000107);
        for (id, category, items) in [
            (498000109, 4, vec![404000058u32]),
            (
                498000110,
                0,
                vec![400100084, 400150076, 400200076, 400250082, 400050092],
            ),
            (498000111, 0, vec![400300126, 400320131, 400310127]),
            (498000112, 0, vec![400350143, 400340224]),
        ] {
            let mut body = (position(&r, id) as u16).to_le_bytes().to_vec();
            body.extend([1, 0, 0, 0, category, 0]);
            for i in &items {
                body.extend(i.to_le_bytes());
            }
            body.extend([0, 0]);
            let mut bad = body.clone();
            bad[8..12].copy_from_slice(&1u32.to_le_bytes());
            assert!(gift(&r, &bad, 160, NOW).unwrap().is_none());
            let (plan, next) = gift(&r, &body, 160, NOW)
                .unwrap()
                .unwrap_or_else(|| panic!("{id} {body:?}"));
            assert_eq!(plan.rewards.len(), items.len());
            let state = next.state().unwrap();
            for i in items {
                let slot = position(&next, i.into());
                let craft = &state["equipment_craft"][slot.to_string()];
                assert_eq!(craft["GrowthUntil"], NOW + 30 * 86400);
                if id == 498000109 {
                    assert_eq!(craft["Upgrade"], 10);
                    assert_eq!(craft["Forge"], 5);
                }
                assert!(crate::craft::growth_expired(
                    &state,
                    slot,
                    i.into(),
                    NOW + 30 * 86400
                ));
                assert!(
                    !crate::ordinary3_pickup::item_update(&state, slot, i.into(), 1, 0)
                        .unwrap()
                        .is_empty()
                );
            }
            r = next;
        }
    }
    #[test]
    #[ignore = "requires private 86 I indices"]
    fn starter_level_coupon_slot_and_awakening_flow() {
        if !enabled() {
            return;
        }
        let r = open(&role(), GIFT);
        for id in 498000002..=498000005 {
            assert!(plan(&r, position(&r, id), id, NOW).unwrap().is_none());
        }
        let slot = position(&r, CAPSULE);
        let mut body = (slot as u16).to_le_bytes().to_vec();
        body.extend(3u32.to_le_bytes());
        body.extend((CAPSULE as u32).to_le_bytes());
        let req = crate::golden_growth_capsule::recognize(&r, &body, NOW)
            .unwrap()
            .unwrap();
        let mut high = crate::golden_growth_capsule::consume(&r, &req, NOW)
            .unwrap()
            .unwrap();
        assert_eq!(high.level, 86);
        assert_eq!(
            high.effective_experience().unwrap(),
            dof100_domain::native_level_progression::experience_for_level(86).unwrap()
        );
        assert!(
            crate::golden_growth_capsule::consume(&high, &req, NOW)
                .unwrap()
                .is_none()
        );
        for id in 498000002..=498000005 {
            let slot = position(&high, id);
            let tx = plan(&high, slot, id, NOW).unwrap().unwrap();
            assert!(tx.newly_completed > 0);
            high = tx.character;
            assert!(plan(&high, slot, id, NOW).unwrap().is_none());
        }
        let state = high.state().unwrap();
        assert_eq!(state["ex_equip_slot_stat"], 3);
        let done = crate::quests::ids(&state, "completed_quests").unwrap();
        assert!(
            [674, 649, 676, 675, 650, 677, 3944, 6577]
                .iter()
                .all(|q| done.contains(q))
        );
        assert!(done.iter().all(|q| !(60001..=60012).contains(q)));
        let mut old = high.clone();
        let mut legacy = state.clone();
        legacy["completed_quests"] = json!([674, 649, 675, 650]);
        old.state_json = legacy.to_string();
        let catalog = crate::quests::NativeQuestCatalog::pinned().unwrap();
        let flags = catalog.completed342_plain(&old).unwrap();
        assert_eq!(&flags[680..682], &[1, 1]);
        legacy["ex_equip_slot_stat"] = json!(0);
        old.state_json = legacy.to_string();
        assert_eq!(
            &catalog.completed342_plain(&old).unwrap()[680..682],
            &[0, 0]
        );
        assert_eq!(state["gold"], 999);
        assert_eq!(state["grow_type"], 1);
        for id in 498000007..=498000008 {
            high = crate::awakening_ticket::plan(&high, position(&high, id), id, NOW)
                .unwrap()
                .unwrap()
                .character;
        }
        assert_eq!(high.state().unwrap()["grow_type"], 33);
    }
}
