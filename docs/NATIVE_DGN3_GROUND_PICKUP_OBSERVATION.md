# 原版 DGN3 地面拾取意向观察（非发奖）

源 C# `GameServer.DungeonRewards.cs` blob2ad445e6 L18–23 检查当前 Dungeon、selected owner 和同 map；L44–57 普通金币先由真实存储确认 `pickup:{DungeonEnteredAt.UtcTicks}:{key}`，然后才标 Picked，已拾取重放不再加钱；L97–136 普通背包先真实提交并定位实际变化格，再保留 saved slot 和 Picked，重放无额外 item delta。真实独立合成隔离 MySQL C43 oracle run51740551797/job159950215857（27/27）用 map16408 key770001/item3221×1/slot121 和 key770002/gold5 验证实际流水及重放；它们不是 DGN3 原版掉落表，不得加入本账本。

本模块仅根据既有唯一来源 `NativeDgn3GroundLedger` 检查 key、当前 supplied run/visit 必须已加载、realm/entry/death revision 及所有已观察死亡匹配，从原版 source-generated record 提取物品和数量。不会读 C43 的任意 item/count/slot 或任意外部 key；不接 wire/parser、login/session/transport/auth/fence。本纯输出不是真实角色权限、真实存储回执、付款或已拾取状态，不能作为成功授权。

`Unpicked` 只有金钱/普通物品意向；`PreviouslyObservedPicked` 是独立观察的描述，必须逐字匹配同源 record/realm/entry/map/key 与 gold/bag kind（saved slot 仅历史描述、非现在背包或分配依据），不会构造/验证真实持久回执。Unknown/OutcomeUnknown fail closed，不重试、不生成已提交结论。源 session ground key 仍未修改，也没有真实拾取、SQL、资产/经验、金币、活动、素材、通知或 ACK；原始记录即使描述已拾取仍保留，无新地面状态权威。Host 必须自行持有唯一实际 current run/lifecycle；旧 whole observer 副本不产生权限。原 receipt 使用真实 entry UtcTicks，不能用本地 run ID 替代，恢复或重连另行验证。

测试复用真实 source-numbered synthetic route/roll 的现有 ground ledger fixture：source gold & stack、独立 C43 fixture key 不可注入、source row/kind/realm 不符、unknown/uncertain、错误 map/visit/loaded/epoch/entry、回访原记录描述仍对应原 key，全部保持 ledger 不变。无真实 client/数据库或已拾取成功回包。专项待实际 CI。
