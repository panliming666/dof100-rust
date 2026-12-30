# 2026-12-30 既有普通本人展示修正

固定源 C# `fd72e69992bcdf9cf46257469944832420df8a28`，Rust 起点 `269ef4a79879197e65013e18e94b39062a74039f` (#455)。本批仅 existing selected-owner display，保留原资格、交易/奖励、存档、活动开关和副本运行。未增加 PRD 独立叶：16/196/53/345/3 仍保持。D073、D082–084 尚无真实特殊副本运行验收。

- 遗忘之地剩余次数：固定源 `CharStore.LostLand.cs::LandLeft`，同日日期空值、原 i32 数值范围、旧日/未来日惰性读取及等级边界，现有 `entry_dungeons::land_count` 仅用于展示。隔离实际模块测试3/3，原基线两项对应红；单独完整 lib 两次资源失败不计通过；本批最终组合 lib 定向3/3通过。
- 暗黑痕迹剩余次数：固定源 `CharStore.DarkRewards.cs::DarkUsed` 的原字面预检，`town_exit::reward_counts_body` 保持已选角色、源字段和原日期/范围拒绝。仅显示，绝不影响真实奖励资格；候选 `0ba3b2eb` 实际 native-host `town_exit` 定向测试与严格Clippy通过，9原始形态、2资格拒绝观察，存档无改动。
- 6581/6582 称号簿 N561：固定源 `CharStore.GetAvatarInventory` / `GetWornAvatars`、`TitleBook.Remaining`，现有 N561 显示复用源一致的 typed reader；仅这两个展示，既有完成/领取路径不改，8合成存档边界、5相关局部测试及严格Clippy通过，最终组合 lib N561专项通过。不把 F168 的该展示重复记为F169实际领取。

全量回归待全部功能完成后执行。本批不使用真实账号/数据库/远程服务，也不以显示修复替代特殊地图、活动或业务完成。另有 F169 合法技能重置称号候选单独做专用隔离SQL，避免阻塞本批普通显示修复。
