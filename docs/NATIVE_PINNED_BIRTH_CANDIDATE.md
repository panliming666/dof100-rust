# 固定名称 profile 原版角色出生候选

这是纯、不可提交的 `NativePinnedBirthCandidate`，不是角色创建成功、账号/角色仓储、C5 ACK、登录、网络、数据库或迁移。旧 ASCII `NativeBirthCandidate`、Memory 已提交角色与其账户点券合同不变。固定 profile 仍只代表实际 .NET10.0.16 Linux x64 ICU78.2（C# run51658062007，实际 Rust 名称编解码/分配计划均已通过），绝非 Windows/NLS/未知世界。

`plan_native_pinned_birth_candidate` 将已核验完整的 pinned realm、真实 canonical GB18030 raw 名称及全局等价关系、原版角色身份候选、初始职业/技能/经验和六件独立初始穿戴以及可信服务时钟一次性冻结。只复用现有 `NativePinnedRosterView/Allocation`、`NativeFreshRoleProfile`、`NativeBirthItemLedger`，不新增玩法或客户端字段。

候选封闭，原始 request 保存在 allocation 中。身份 realm/profile/owner/name raw/job/branch、两期望版本、实际名单 index/slot/ID 和 nextID 完整绑定；同等价键但 raw 改变的请求并不是同一个请求。`revalidate` 使用当前可信完整 view Replan 对比原候选，再校验完整 original profile/ledger；从原进程读取可信时钟明确绑定在 immutable profile 中，不读取新时钟或客户机字段。

账号点券状态始终未观察，`commit_blocker = ExistingAccountWalletNotObserved`，角色金币0不等于账号点券0。没有任何 apply/commit 方法、可写权威或通用 Character 转换。后续真实提交须另行批准并验证单一 profile authority、当前钱包版本、全量原子新增和实际回执，不能同时开 ASCII/pinned 双写或自动迁移。

验证覆盖真实 C# canonical CJK/非 BMP /全角 case 的名称、实际 raw/revision/realm/owner/slot/ID discrepancy、当前 exact revalidate、所有77合法职业组合及两个9/10 alias 与现有整个 ASCII birth profile+ledger 差分、错误职业与时钟、不可能提交的 wallet blocker、旧观察未变及内部错误 profile/ledger。无实际客户端或持久化验收声称。
