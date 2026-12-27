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

## 已实现的纯入口与 CAS

`NativeJourneyCatalog::plan_fact` 同时覆盖 Login、Fatigue 和 Pickup：可见活动下原 C4 先记录 Login，C16/C45 的真实疲劳 delta 后记录 Fatigue，普通3没有推荐标记也不跳过这两类。
`publish_decision` 负责原 Town/current/可见/period-cache 前置，随后需要时先独立记录 Login；`projection` 生成原 N1292（37B）、N1785（78B）和可选的分解总量同步文档。
源 UI 的 ReadableJourney 比写入入口更严格。typed 的负历史进度等可以在原 UpdateJourney 写入并保留，但 UI 会隐藏；这不等于角色选角失败。旧 Day/Week 的窗口 At(day) 可以只做投影而不保存。

`store/journey.rs` 提供 `JourneyDocument{revision,document}` 与 `load_journey_document / commit_journey / prepare_journey_fact / commit_journey_projection`。
这组方法仅操作固定 `auction-mailbox` 文档，不读取或更新 world/角色/账号表；Store 在 open 时已校验 schema。独立 SQL 专项临时隐藏这三张表仍成功读取并提交文档，另用三张表的 UPDATE 触发器保证零写。
文档 expected revision 来自共享 auction gate 下的可信缓存；提交只比较 revision，不要求 payload 和数据库物理文本相等。C71 确认队列后可出现 runtime 与 persisted 不同 payload、同一 revision；下次 Journey 保存应沿用原 runtime 文档，而不是重新 load 最新物理文本覆盖它。

事实成功时采用 PreparedJourney.shown；事实写失败保持旧 shown 并继续已成功 C43 的原 ACK。
窗口发布先清 shown，必要时独立保存 Login，再同步 Dismantled：第二次文档写失败不撤回首写，不发布本次窗口，shown 保持空。无 sync change 的窗口提交辅助方法不打开 SQL。
文档加载/纯解析错误与写失败分别处理；不要把 malformed 类型当作普通写失败继续发 ACK。

## 远端专项

| 真实源族 | 规模 | Rust PASS |
|---|---:|---|
| UpdateJourney 原事实、旧数据、日周、可见性、失败 | 92 | `NATIVE_JOURNEY_FACTS_CSHARP_PASS` |
| 原 PublishJourney 窗口与分步文档同步 | 70 | `NATIVE_JOURNEY_PROJECTION_CSHARP_PASS` |
| 事实 doc-only CAS、触发器、stale、零世界/角色依赖 | 92 | `NATIVE_JOURNEY_TRANSACTION_PASS` |
| UI 登录与同步两次实际 SQL，第二次失败保留首写 | 70 | `NATIVE_JOURNEY_PROJECTION_TRANSACTION_PASS` |
| 实际入口后的 C43 活动调度与固定教程调用路径 | 10族/22次 | `NATIVE_JOURNEY_PICKUP_BOUNDARY_CSHARP_PASS` |

事实与 UI SQL 两项 exact 串行复用隔离 `RUST_JOURNEY_TEST_DATABASE`，前缀 `dnf100_journey_rust_`。仅 AlreadyInitialized 时打开既有 schema，每例重置 authority；源读取统一限制 512MiB。
普通3 C43 的 ground 输入明确记录为来自原掉落表的 authority fixture，掉落生成本身由普通3战斗专项验证；7115 对照由实际 C39 发布固定金币，不把受信测试输入称作本次随机掉落。
源码变更本地只做格式化和静态检查，执行结果由主代理的 GitHub Actions 统一报告；本文件不把候选专项的存在视作运行通过。
# C71共享缓存的真实Source与SQL衔接

`NativeJourneyCardHandoffOracle.Read(connection,log,output,prototype)` 独立输出 `Game.JourneyCardHandoff`，原C4/C16普通3/C37后使用实际C71冻结单人结算轮、原满背包领取和真实SQL故障制造两种缓存差异，再在同一GameServer执行原Journey Fatigue5：

- 确认写失败后，原 `DeliverStoryCardMailAsync` 成功确认角色队列，只在内存移除StoryCardDeliveries marker，SQL文档revision及payload都保持先前状态。
- 邮件文档保存失败后，原缓存的NextId已经增加，持久文档仍旧NextId；后续Journey保存承接这个真实跳号，不悄悄从SQL加载回旧值。

两条都导出完整Setup每步真实物理角色、内存/SQL文档及revision，随后Journey的原物理角色、world和两个文档视图/Shown/空帧。`CacheBefore` 与 `PersistedBefore` 在同一DocumentRevision下确有不同；Source的Journey新保存只动文档并使两个After相同。

第三个Journey真库专项 `actual_csharp_journey_card_runtime_cache_handoff_revision_only_cas` 使用同一 `RUST_JOURNEY_TEST_DATABASE`，允许已初始化后open。它把Source持久视图导入SQL，把同revision的Source缓存视图传给 `JourneyDocument`/纯事实计划；必须与实际SourceAfter一致。额外用SQL读视图计算一次，强断言该结果与Source不同，证明重读会错误恢复marker或丢失NextId跳号。实际CAS只比revision、不比旧payload；保存后旧revision重试仍拒绝，世界/角色/账户UPDATE拒写触发器保持打开，全部其它权威和外账号不变。标记 `NATIVE_JOURNEY_CARD_HANDOFF_TRANSACTION_PASS`，Source标记 `CSHARP_JOURNEY_CARD_HANDOFF_SOURCE_PASS`。全部只由Actions执行。

