# 原版任务对象 3425 与金币候选（内部纯领域）

## 实际同版基准

C# 固定提交 `689c4dcd9d131a68b383b790340253a401647240`，实际隔离 MySQL 专项 `tests/NativeQuestObjectWalletMySqlRegression/Program.cs`（blob `290dc81faf7bacc2d54647efacafbaf7e0f952e1`）：

- 合成原版 Lv48、job0、grow0，已完成 3332/3346，接受 3347 后激活第一子任务 3425。
- 实际 C16 选择 dungeon61、maze5、首房 76330 → 目标房 76331（x1,y0），普通入场扣疲劳一次，实际 C37 加载。
- 目标地图对象 109001851（kind3、count1、非采集）与 3425 精确绑定。
- 实际合法 C39 提交后，仅完成子任务 3425、保留父任务并激活 3426；持久金币增加 3132，EXP 与物品不变。N342/N21/N561 保留，成功通知中恰一条 N14 包含实际保存的绝对金币值。错误房间、坏 envelope、重复消息不增加金币。

相关原版文件及 blob：

| 原版文件 | blob |
| --- | --- |
| QuestObjects.Pvf.cs | 230ff5aa0f08c1a4ad69becf8e06b5045ea22034 |
| GameServer.QuestObjects.cs | 93698f8a48c97dc82c6f6252b29f4448b17e4b25 |
| CharStore.QuestCompletion.cs | b812c74f1558baefaf9cdee1e6679e78368ac9a0 |
| GameServer.QuestRewards.cs | 1da3cff4755d1e1ee5e2d3bffed0614d966e4b7d |
| EpicQuests.cs | 1d730f8bf5ca2879e2069c15e69ad8b34e86fbfe |
| epic-quests-meta.json | f082f9c5d11b15968f54f1e8bbe731e5e82e2615 |
| quest-catalog.json | f83c616e58d5e4420dc99a570ab70f9826e0999b |
| QuestRewards.cs | e184ba1d6ecb331aea3b97c583264d05bb008d99 |

## Rust 当前边界

`native_quest_object::plan_object_step` 只规划已证普通难度0、未结算、精确角色档案与真实入口对应的一个 child delta。参数是可信服务快照与经过原版对象校验的证据，绝不是客户端自报字段；复用 `MapStepEntry`、`child_eligibility` 和 `next_step`。检查范围包括同账户/角色/入场代次、地图/路线/对象、存活/已加载、真实资格、重复及原始前置、原版 i32 非负钱包与溢出。同组以外所有任务/道具/经验不在此 delta。

由于尚无完整高等级角色存档，拒绝其他等级、职业、成长及难度；不把固定样例奖励推导为全等级公式。C# 的合法早报缓存与结算后特例尚未迁移。无实际 C39 parser/handler、NPL3 高等级角色构造、数据库写入、金币发放、物品、经验或通知发包；纯候选不能当成执行回执。后续须真实准入及可靠对象验证、原任务全量与同版本快照、原子持久化与幂等收据，再使用现有 N14 编码从提交后钱包发包。不能由本候选直接触发奖励。

测试入口：`cargo test -p dof100-domain --test native_quest_object_contract`。
