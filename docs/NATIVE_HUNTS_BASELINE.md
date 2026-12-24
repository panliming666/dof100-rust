# 原版多目标狩猎进度领域基线

C# 固定基线 `9d4344c2ce1a3aacf115a51b5cdea5e283e961c0`，原 `EpicQuests.cs` (1d730f8)、`epic-quests-meta.json` (f082f9c)、`QuestObjectives.cs` 的目标匹配，以及 `tests/NativeHuntProgressRegression/Program.cs` 对照明确的 31 条元数据多目标任务与 Ekern 日常 2942，共32条；C# v5 合入 `87f828b`、`c3fa367c` 时已完成服务器自动回归。这里只独立实现数值事实与规则，不复制 QST、PVF、C# 源码或客户端资源。

- 每个目标按原目录位置独立递增；种类1/3、指定副本或允许列表、最低难度、精确怪物/任意怪物/首领、明确 boss-only 限制。区域类 13031 等合法首领击杀可同时增加普通怪与首领两个目标（原判据）。只有尚未达到目标数量的已匹配计数增加1；过量旧计数不能因此被修改。
- 业务剩余量仍是各 `max(0, goal - count)` 的普通和。N561/C33 的剩余量字段才以每槽9位、低位为第一目标的方式投影，两或三个目标，目标1..511、非负计数。三槽最大 0x07ffffff；常见初始值 #674=0x40201、#3520=0x219、#2942=0x203。两种报文共享6字节 `u16 QuestId + u32 PackedRemaining`（小端）字段；这里只编码字段，不生成成功回执或完整消息。
- `plan_credit` 只提出单个任务下一计数向量，不完成任务或发放奖励，不调用合成 QuestJournal，不读写 Character 或数据库。已接受/未完成/当前有效步骤/人物资格来自已核验业务状态；实际怪物或道具的合法性、owner/map/phase、重放和唯一事件必须由将来的可信服务事务判定，调用者必须原子提交所有受影响的任务和事件消费。参数命名不构成验证，不对原客户端自报或未可信事件开放。
- 原版2942必须来自 Ekern 已结算真实 run；17004要求实际 Sanctuary boss、原任务条件及账号事务。本阶段两项仅保留真实目标与合法投影，普通信用计划明确拒绝；未模拟这两项完成或把事件当成账户级结算。单目标任务、其它复杂区域/命名怪物匹配、任务接受/交付/重登持久化等不在本切片内。

## 独立云端回归（已执行）

```sh
cargo fmt --all -- --check
cargo test -p dof100-domain --test native_hunt_contract --locked --offline -j1
cargo clippy -p dof100-domain --test native_hunt_contract --locked --offline -j1 -- -D warnings
```

32 任务四种状态（全空、部分、达标、超量）、原6字节字段、不同目标计数、难度/副本/类型/boss 限制、联合槽贡献、资格与重放拒绝、计数封顶与旧超量保留、所有普通目录目标与错类型、特殊信用源不可用、非法数值/形状及最高9位组边界。本次在独立 Dot 云目录使用官方 Rust 1.100.1 (20ddd0171) 实际执行，构建前逐个核验 b527959 基础 72 个源码 Git blob 和草稿 5decc9c 的 4 个源码/测试 blob；格式化后 71 个非本模块基础 blob 完全不变。专项实际 **43/43 通过**，格式检查及严格 Clippy 全绿。本次只编译实际领域 crate 与专项，没有触发私有 GitHub Actions 或运行完整 workspace/真实 MySQL/原客户端，不能证明实际 C39/N561/C33 交互成功。
