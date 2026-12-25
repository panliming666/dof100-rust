# 初期主线经验补级的否定证明（3145 / 4873）

本模块只判定已观察、完整已计划普通九号职业角色在原任务已计算基础/加成经验、记录任务完成之后，是否**确定没有**额外主线补级。不授权任务完成、角色经验、奖励、身份或数据写入，不计算正向补级，不改现有 NPT1、Stage12 或其他经验模块。

## 固定原版依据

C# 固定 [375259ed58931bf68ed36d4b0079e44ec336194e](https://github.com/panliming666/dof100/tree/375259ed58931bf68ed36d4b0079e44ec336194e) 的 `CharStore.QuestCompletion.cs` blob `b812c74f1558baefaf9cdee1e6679e78368ac9a0` L290–327：原任务先处理真实奖励经验和全部任务/资产计划，若非子任务、无 percentage clear、存在非零奖励且等级<100，才调用 `QuestCatalog.NextStoryLevel`。它用该次计划角色的实际当前等级及 completed/accepted，不用申请时的旧等级；最终提交与其他任务、账号、资产副作用同事务。

`QuestCatalog.cs` blob `74291da6512baf9be7bfac9447f6a397a1b5280f` L17–30 确认完整 catalog 由 main、blade 补充和 neo special 三部分组成；L271–304 只取原版 epic direct successors（`Previous`/任一完整 `OtherPrevious` 包含当前已完成 quest），排除已完成、跨等级范围、不满足当前资格/任务/限制/隐藏等条件，选择最小实际 floor。特定 source quest 的 override 列表不包含 4873/3146。

实际扫描主目录 `quest-catalog.json` blob `f83c616e58d5e4420dc99a570ab70f9826e0999b` 的全部 2926 条及所有 `Previous`/`OtherPrevious`：唯一 3145 后继为 4873（Min1），唯一 4873 后继为 3146（Min3）。补充 `blade-quest-catalog.json` blob `36336296238de1a94cbb3a9d7c87a3193f53a115` 的16条无上述后继；Neo 补充在 C# source 明确是 special，不是 epic。 `LevelStory.Pvf.cs` blob `87065e5867906eb12d6e4a7b93bafabe7e0fb6f0` L5 的补级排除为4740..4745，不包含此处。两条是该固定当前100CN原始源，不代表其他历史版本。

因此只要实际观察的 post-base 等级已达1（完成3145后）或3（完成4873后），无论实际后继是否仍可用，那些条件只能去掉唯一候选，无法提高 floor。没有必要伪造全局 quest eligibility。反之，若完成4873后的等级<3，候选可能提高等级，本模块不具备完整实际资格/角色上下文，返回未解决而非给经验。

## 调用要求

`observe_no_native_early_catch_up` 需要完整的 after-base 当前角色 XP（不是 raw offer、教程历史快照或事先推测经验）、明确普通 job9/raw-grow0、已记录本任务与实际完整 active/completed 观察。初期闭域的 completed 必须是3145单条或3145/4873两条、accepted 空或唯一潜在后继，缺失/重复/其他状态拒绝；并非完整普通任务 eligibility 校验。仅返回 no-increase observation 与 source 后继 floor。source base/加成由独立经验观察模块描述，实时状态和真实 reward commit 只能由后续同一角色权威核对。不输出正向补级值、最终实际 XP 或成功回执。

现有 C# job9 tutorial [实际 74 项测试](https://github.com/panliming666/dof100/actions/runs/51716557836/job/159872911429) 完成时真实 XP1248。若未来已证同一角色完整3145合法提交，则仅源基础经验增加1668已足以达至少2916/Lv3（其它非负加成未计算）；再完整4873合法提交增加源基础618则至少3534/Lv4。两条是条件下界，不等于真实该任务运行结果。测试只用这些边界作为合成输入，不声称实际九号职业教程后 quest 已取得完整 oracle，也不模拟全部原版成长副作用。
