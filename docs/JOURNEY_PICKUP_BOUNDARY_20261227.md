# 旅程活动与普通地下城拾取

参考 C# dev `68d38fbd5e2a26e6cbef6a500325a27299ddac1f`，本次只从原 C# 方法和已生成表读取，无原 PVF 查询/编辑。

## 调用前提

`GameServer.DanjinJourney.cs::UpdateJourneyAsync(Pickup)` 要求正 count、非 Postgres、实际 CurrentPlayer、角色等级至少 1、owner 相同、VisibleTogether(389)、有效 DungeonEnteredAt、没有 ForestRun。
Pickup 不要求 ActivityRecommended=true，也没有按 tutorial dungeon ID 提前排除。
item=0 记 Progress[7] 一次；非零 item 先要求 EquipmentMetadata.WornSlot>=0，再记 Progress[10] 一次，rarity4 额外 Progress[3]+1、rarity7 额外 +10，其余品质不增加该项。
count 只作为正数 gate，不将同一次拾取乘以物品数量。

`Day<当前已存Day`、Progress/Taken 不是长度 12、Version=long.MaxValue 时不更新。此写入口没有套用 Journey UI 的完整 ReadableJourney 检查；负历史进度或其它旧字段不应被未经源依据的 UI 校验替代。
前进日界线归零 TodayProper/TodayMonsters；前进周界线归零 WeekLogins/WeekProper/WeekGrowth/WeekRaids，历史 Progress 与领取标记保留。

## C43 的实际边界

普通 gold：`DungeonRewards.cs` 先独立 GrantDungeonLoot、更新 Selected、标记 GroundDrop.Picked；仅正数量且钱包实际增加才调用 Journey(item0)。
普通物品：先成功 GrantDungeonLoot，确认存在新主背包 delta，设置 Picked/Slot，再调用 Journey(item)。
已有 Picked 或物品 receipt 重放没有新 delta 时不再次调用。

角色/收益写入先于 Journey 的独立 auction-mailbox 文档提交。
有效文档的 SaveAuctionState 失败只记录日志，继续 ACK43 / Ground39 / wallet；拾取保留成功，Journey 未增加，重复拾取也不自动补记。
文档加载/类型损坏导致 EnsureAuctionState 抛异常则发生在 ACK 前，是另一种边界；不要将其当作普通 null-save 反馈。

成功文档更新不发独立 Journey 协议包，仅在 JourneyShown 存在、同角色、Refresh=false 时置 Refresh=true。
后续城镇 PublishJourney/原界面请求负责发送 N1292/N1785，C43 不应额外插入这两包。

## 教程路径

7115 两个固定金币走 `GameServer.Tutorials.cs::HandleFixedTutorialGoldAsync`，该方法没有 Journey 调用。
`PickModCoinAsync` 虽调用 Journey，但兑换币的 WornSlot<0 会拒绝 Pickup 事实。
这是调用路径和原物品元数据造成的差异，纯 Journey 计划本身不按 tutorial ID 整体屏蔽；后续独立 Oracle 直接验证两类路径。

## 模块/API 与资源

新增纯模块计划为 `journey.rs`：`plan_pickup(document,row,context,item,now)` 返回可选文档变更及待标记的 JourneyShown；提交失败保持原文档/原 shown，角色和 Drop 已提交结果交由调用方保留。
context 的 visible389 必须来自实际活动配置，不能固定 false；入场戳、Forest/current owner 同样来自可信会话。

`NativeJourneyMetadata.Read()` 输出原 EquipmentMetadata 的全部可穿戴 WornSlot/Rarity、原 JourneyBook/Festival/Auction 默认对象；建议资源路径 `apps/native-host/resources/native-entry/journey-catalog.json`，来源为 Actions 实际导出 `.Journey`。
已有 `NativeFestivalCatalog::require_supported` 只接受默认 Journey。支持首次拾取后，选角/邮箱读取还需独立允许并校验原 Journey 数据，避免角色获得进度后重选被拒绝；准入接线由主代理统一处理。
