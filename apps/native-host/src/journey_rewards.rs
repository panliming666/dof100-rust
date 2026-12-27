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

/// Construct the original post-commit response from the actual committed
/// auction document, not from a client-supplied gift or a speculative plan.
pub fn committed_notifications(
    document: &serde_json::Value,
    row: &CharacterRecord,
    now: i64,
    points: i32,
    total: i32,
    letters: &[(i64, i32)],
) -> Result<Vec<EntryPacket>, StoreError> {
    let mut out = Vec::new();
    let mailed = !letters.is_empty();
    if mailed {
        out.push(crate::ordinary3_cards::unread_mail(document, row, now)?);
        receipt(&mut out, row, letters)?;
    }
    crate::mailbox_commands::activity(
        &mut out,
        &format!("阿拉德流浪之旅 · 探索度 +{points}，累计{total}。"),
        !mailed,
    )?;
    Ok(out)
}

/// The original AlarmMailboxAsync catches its N99 failure. The failed
/// transport invalidates CurrentPlayer, so the receipt and progress notices
/// are suppressed, but the caller still attempts its C680 ACK on that closed
/// transport. All other direct writes propagate the first failure.
pub fn publish_claim_prefix(
    notifications: Vec<EntryPacket>,
    request: &[u8],
    ok: bool,
    mut send: impl FnMut(&EntryPacket) -> std::io::Result<()>,
) -> std::io::Result<()> {
    if request.len() < 4 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "journey event id",
        ));
    }
    for packet in notifications {
        if packet.class == 0 && packet.opcode == 99 {
            if send(&packet).is_err() {
                break;
            }
        } else {
            send(&packet)?;
        }
    }
    let mut reply = vec![0; if ok { 45 } else { 7 }];
    if ok {
        reply[0] = 1;
        reply[1..5].copy_from_slice(&request[..4]);
    } else {
        reply[1..3].copy_from_slice(&19u16.to_le_bytes());
        reply[3..7].copy_from_slice(&request[..4]);
    }
    send(&EntryPacket {
        class: 1,
        opcode: 680,
        body: reply,
        compressed: false,
    })
}
