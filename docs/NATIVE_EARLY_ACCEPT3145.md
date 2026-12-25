# 原版3145 C31完整账本只读候选

C# 100CN dev30f2da79add3efad9f385814be0827d74a3b972e：

- `GameServer.cs` 632e62c48e27666dd98dda260954061579959c91 原 C31 body>=4 从 offset2 读 quest u16。CurrentPlayer、PastQuests.CanAcceptKnownQuest、CharacterEligible、CanAccept 等原检查不得由客户端提供。若已完成，原服务清理陈旧已接记录并失败20/刷新；本闭域候选拒绝相互矛盾账本，保留真正持久化 owner 做异常清理。
- 普通未完成：若未接按原顺序 append requested ID；随后 EpicQuests.AddNextSteps 对完整 active list 补原步骤（8736未完成并行子任务优先，然后按 active 顺序补当前顺序子任务）。复用 Rust 已有 `native_quest_steps::missing_child_entries`，不复制算法。3145原始任务本身无子任务，past-quests.json 622432cf0a97ad399bd2f1d886b05739189b0034。
- `CharStore.cs` a18d884c9a224753b3c6bc0590763603508033bf 的 CommitQuestList 相同列表返回原 row；新增5654/派系/pet有各自副作用，不从本候选授权。PersistAcceptedQuests 调用真实 CommitQuestList 失败恢复当前 Selected 的 raw accepted；只有成功才 ACK31。3145 本身不是特殊副作用接受；如未来其他追加步骤涉及额外副作用，真实 owner 仍须完成原子原生条件/资产校验。
- Scope = owner/character/revision；必须由真实同角色完整原始 accepted/completed 快照和原资格提供。未知溢出、缺失、重复/矛盾旧账本拒绝，不清历史或生成其他状态。新/重复接取候选均为 immutably planned list，不建立会话/角色、版本或真实已接任务，未接 SQL/C31/N561、Stage12，也不使用合成 QuestJournal 作为原生权威。真实角色账本的新提交/版本 CAS 和实际回执仍待接入。
- 合同测试中的抽象 ledger 向量只验证纯追加顺序，不声称这些任务已在真实低等级角色同时接取。无真实客户端或奖励。命令 `cargo test -p dof100-domain --test native_early_accept3145 --locked`，提交时等待真实 CI。
