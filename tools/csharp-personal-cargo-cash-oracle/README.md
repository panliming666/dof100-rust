# C1 个人仓库16档扩容：原路由补全凭据与缓存语义

此工作改进已有`personal_cargo_expansion`，不新增另一套购买组件。固定Source c1a8d2be81b08db83ca07f8595bc9188253f1f09，依据`GameServer.cs:3511..3666`、`CharStore.BagReceipts.cs:200..228`和`CharStore.Gifts.cs:125..169`。原68工作流及30条历史TCP断言保持原pin，不作为新c1门禁。上游fd72的新箱子绑定规则另作独立工作，不在这里重标Source。

实际宿主现在传递原logical Selected、旧requested fixed revision、CurrentPlayer与可信时钟；严格原串CAS与hidden fence各自检查。不凭新快照重造旧凭据，也不以整个角色对象相等替代Source的StateJson条件。Source允许raw相同、Level头已经外部改变的旧Selected保存，并以原Selected.Level写回；由真实原CommitCharacterState的61→60见证及完整SQL/网络断言证明此边界。

容量直接升级，每次同一事务扣点券并镜像所有durable同户角色；CommitCharacterState的缺失换装引用清理保留。返回后仅更新当前ID的roster/原凭据，旁角色的旧raw、Level等头及fixed token保持，晚些时候原C4再刷新。CommitOutcomeUnknown继续显式传播，避免把不明确结果伪成确定未保存。原直接API保留严格physical对象比较，实际游戏入口使用新增`execute_requested`。

SourceCore64包含16档各成功/重复、16条余额不足、数量/顺序、原没有Town限制的有效Dungeon上下文、异常旧档默认/最终档、精确钱包、同值hidden、旧raw、角色/世界触发器、换装清理、满普通背包与旧Level回写。预计24成功、152完整帧，SQL逐角色/世界全量比较与两线程原凭据并发胜者1。FullDispatch/NativeTCP11包括真实HTTP、585、8、C4、C637完成屏障、旁缓存、重复、旧raw/hidden、重选、Level旧头、副角购买和余额不足，预计6成功5拒绝、28帧。

三个exact位于`personal_cargo_cash`、`personal_cargo_cash_tcp`；独立workflow仅匹配`feat/prd-resume-personal-cash-20261229`。本地现金runner `-Suite personal-cargo-cash`使用`RUST_PERSONAL_CARGO_CASH_*`、`CSHARP_PERSONAL_CARGO_CASH_SOURCE_JSON`和loopback33360两库`dnf100_personalcash_*`，默认Plan、显式Execute、固定离线四包、共享FreshRoot锁。复用独立target，关闭增量编译。原完整状态及帧断言保留，非canonical固定行穿插的旧logical原串仍记录为独立待证范围。

当前候选已完成编译检查，实际Source/SQL/TCP执行结果单独记录，不以编译或用例数量代替功能通过。
