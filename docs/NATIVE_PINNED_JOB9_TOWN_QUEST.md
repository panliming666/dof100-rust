# NTQ1 原版初装移动后首任务承接（纯候选）

依赖已实测 NTW1 canonical moved role rev25、唯一 current starter state move rev1。原 3145 首任务规则使用已有 `native_early_accept3145.rs`，本候选在**真实 moved revision25** 构造 scope 并调用原规则，不用 NPT1 历史 revision24 重置角色，也不把历史初装当当前装备。完整已接/完成任务来自经过验证的 NTW1 历史；只支持原 3145、追加一条、无child或任务完成，当前 role26/quest rev1。明确 trusted Town38/0、ready、no active run、entry rev0、原任务资格、真实当前角色/选择代次需要外层独立校验。replay仅按实际 current role26 的原 no-op 合同，不生成新写入。

NTQ1 编码保存 canonical NTW1 + 固定原任务 marker/版本/长度/CRC32，派生当前唯一 moved starter、3145 已接，历史 NPT1 不另存当前角色资产。XP1248/技能表/已付SP0/原zero gold不变，材料余额、entry、钱包或账号权限不在本候选；不修改 NPT1/NPQ1/NPQ2 或 schema15，不执行 MySQL/真实客户端/C31 ACK/C16支付/伤害/奖励。后续实际构建必须同一原 authority 的 role/account/world/entry CAS，且 paid successor 另证。没有将本纯候选宣称为可玩任务链。

`cargo test -p dof100-storage --test native_pinned_job9_town_quest_codec`（真源合成完整教程路径、NTW1移动派生与当前首任务/replay/修CRC篡改负例）。
