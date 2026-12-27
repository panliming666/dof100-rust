//! Source FestivalName and MailReceiptAsync restricted to the fixed Journey
//! reward table. No item IDs or amounts are taken from client input.
use crate::{
    store::{CharacterRecord, StoreError},
    town_entry::EntryPacket,
};
fn name(item: i64) -> Result<&'static str, StoreError> {
    Ok(match item {
        2660671 => "闪亮的雷米援助",
        490026073 => "土罐的特制金币",
        490026175 => "抗疲劳秘药 (30点)",
        490026176 => "装备提升礼盒",
        490026180 => "土罐的附魔宝珠自选礼盒[武器]",
        490026181 => "土罐的附魔宝珠自选礼盒[防具]",
        490026182 => "土罐的附魔宝珠自选礼盒[首饰]",
        490026183 => "土罐的附魔宝珠自选礼盒[特殊装备]",
        490026184 => "王者契约礼包 (7天)",
        490026186 => "纯净的黄金增幅书",
        490026187 => "宠物饲料礼盒 (50个)",
        490026188 => "华丽的徽章自选礼盒",
        490026189 => "灿烂的徽章自选礼盒",
        490026190 => "稀有克隆装扮变更券",
        490026191 => "阿拉德流浪旅人称号礼盒",
        490026231 => "无尽之斗神之吼秘药礼盒",
        490026232 => "无尽之精神刺激灵药礼盒",
        490026323 => "装备品级调整箱礼盒 (2个)",
        _ => return Err(StoreError::InvalidRecord),
    })
}
pub(crate) fn receipt(
    out: &mut Vec<EntryPacket>,
    row: &CharacterRecord,
    letters: &[(i64, i32)],
) -> Result<(), StoreError> {
    let mut groups: Vec<(i64, i64)> = Vec::new();
    for &(item, count) in letters {
        if let Some(group) = groups.iter_mut().find(|g| g.0 == item) {
            group.1 += i64::from(count);
        } else {
            groups.push((item, i64::from(count)));
        }
    }
    let entries = groups
        .iter()
        .map(|(item, count)| Ok(format!("{} ×{count}", name(*item)?)))
        .collect::<Result<Vec<_>, StoreError>>()?;
    if entries.len() == 1 {
        crate::mailbox_commands::activity(
            out,
            &format!("阿拉德流浪之旅 · {} 已寄到「{}」邮箱", entries[0], row.name),
            true,
        )?;
    } else {
        for group in entries.chunks(3) {
            crate::mailbox_commands::activity(
                out,
                &format!(
                    "阿拉德流浪之旅 · 已寄到「{}」邮箱  {}",
                    row.name,
                    group.join("、")
                ),
                false,
            )?;
        }
        crate::mailbox_commands::activity_short(
            out,
            &format!(
                "阿拉德流浪之旅 · 共 {} 封奖励邮件已寄到「{}」邮箱，明细见消息栏",
                letters.len(),
                row.name
            ),
        )?;
    }
    Ok(())
}
