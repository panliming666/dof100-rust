//! Original C409 read-only query for the return-title quest 6539.
//! Does not award a title, advance the return counter, or touch any assets.
use crate::{
    quest_progress::NativeQuestProgressCatalog,
    store::{CharacterRecord, StoreError},
};
use std::io;

pub(crate) fn response(
    row: Option<&CharacterRecord>,
    owner: bool,
    phase: &str,
    body: &[u8],
) -> Result<Vec<u8>, StoreError> {
    let title_id = body
        .get(..4)
        .map_or(0, |v| u32::from_le_bytes(v.try_into().unwrap()));
    let accepted = row.filter(|row| {
        owner
            && phase == "Town"
            && row.level >= 10
            && title_id == 6539
            && body.len() == 10
            && u16::from_le_bytes(body[4..6].try_into().unwrap()) == 1
            && u32::from_le_bytes(body[6..10].try_into().unwrap()) == 0
    });
    // C# 原生 C409 的拒绝帧是 [0, 7, 0, quest_id...]。
    // 20 是通用业务失败码，客户端在这里按回城称号查询的固定帧解析，
    // 使用 20 会在商店/城镇 UI 并行刷新时走到空指针路径。
    let mut result = match accepted {
        Some(_) => vec![1],
        None => vec![0, 7, 0],
    };
    result.extend(title_id.to_le_bytes());
    if let Some(row) = accepted {
        let remaining = NativeQuestProgressCatalog::pinned()?.return_title_remaining(row)?;
        result.extend(remaining.to_le_bytes());
        result.extend([0; 4]);
    }
    Ok(result)
}

pub(crate) fn publish(body: &[u8], send: impl FnOnce(&[u8]) -> io::Result<()>) -> io::Result<()> {
    send(body)
}

#[cfg(test)]
mod tests {
    use super::response;

    #[test]
    fn rejected_c409_uses_native_failure_code() {
        let mut request = Vec::new();
        request.extend(6539u32.to_le_bytes());
        request.extend(1u16.to_le_bytes());
        request.extend(0u32.to_le_bytes());
        assert_eq!(
            response(None, false, "Town", &request).unwrap(),
            [0, 7, 0, 0x8b, 0x19, 0, 0]
        );
    }
}
