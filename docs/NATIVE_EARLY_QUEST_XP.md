# 3145 / 4873 原版早期任务经验观察

## 证据与限制

本模块只计算固定两条 source-proven 任务经验的原始数值与已知加成。**未实现任务领取、完成、奖励提交或角色升级，未声称九号职业教程后两条任务实际跑通。** 不向当前角色凭空注入经验、任务或资产。当前跨阶段等级封顶属于 Rust 的独立阶段策略；这里保持原版100CN的基础奖励计算。

C# 固定源 [375259ed58931bf68ed36d4b0079e44ec336194e](https://github.com/panliming666/dof100/tree/375259ed58931bf68ed36d4b0079e44ec336194e) 的 `FreshRoot/quest-catalog.json` blob `f83c616e58d5e4420dc99a570ab70f9826e0999b`、`quest-rewards.json.gz` blob `4dedd8123891b01720a86eb464bfce81cffe6690`，只读解压 462645B、CRC32 8a7e27a9 与 gzip ISIZE 匹配：

| 任务 | 原任务等级范围 | 前置 | reward Lv | raw Exp | Diff | Epic | Ign |
|---|---|---|---:|---:|---:|---:|---:|
| 3145 | 1..10000 | 无 | 1 | 278 | 1780 | 1 | 0 |
| 4873 | 1..10000 | 3145 | 1 | 103 | 30 | 1 | 0 |

同版 `epic-quests-meta.json` blob `f082f9c5d11b15968f54f1e8bbe731e5e82e2615` 的 DungeonClears 没有两条任务的 percentage-clear 覆盖，`QuestObjectives.cs` blob `abf06410c9613802664f4ee8b87ec746cfe04e1b` L41–49。两条任务原本非宠物、非活动、普通主线。源 `QuestRewards.cs` blob `e184ba1d6ecb331aea3b97c583264d05bb008d99` L67–93：Ign0 保留原始 Exp、不用 Diff，原角色等级 <100 且 Epic1、reward Lv<=10 应乘6；100级不乘。1668 / 618 是 **pre-modifier** 的纯计算，不是实际获得的角色经验。

- `CharStore.AdventureShop.cs` blob `01c3497df5344d46104de007af08e0f8394cd6a3` L160–166：真实未过期任务经验药且角色≤94，source basis×110/100 的整数截断。
- `CharStore.GrowthContract.cs` blob `6da7117df0348edb925c564eb4a0b2a4523332fd` L11–27：真实账号未过期成长契约84且原角色<100加同一 basis×20/100，不与任务经验药相乘。两个开关未知时拒绝，不擅自补 false。
- `CharStore.QuestCompletion.cs` blob `b812c74f1558baefaf9cdee1e6679e78368ac9a0` L129–230、290–327：真实接受、目标、材料、资产和 quest completion 事务；经验后还可能根据完整先后任务集合触发 `QuestCatalog.NextStoryLevel`。该层未核全时不输出最终角色 XP 或假造无 catch-up。100级的独立账号经验也不是本模块职责。
- 金币/资产独立归属：3145 raw Gold−1、job9 7条固定奖励，Sel空；4873 raw Gold0 (不是字面零)、原 GoldTable[1]=101，Fix/Sel均空。另行资产/金币模块核分类、实例、实际容量及事务，不由本模块入账。

原 job9 教程实测 [51716557836/job159872911429](https://github.com/panliming666/dof100/actions/runs/51716557836/job/159872911429) 74 PASS，返城时 Lv2/XP1248、Gold0、空原接受/完成/背包。现有早期连续主线测试是 job0；本模块不假定 job9 已通过 3145、已与 4873 的 NPC 对话，且不把前置 ID 当作实际完成凭证。

## 接口

`native_early_quest_xp_definition` 返回两条不可误认成实际 offer 的 source metadata。`observe_native_early_quest_xp` 需要同一真实观察上下文的 job9/raw grow0、原始 current `OriginalLevelXp`、实际已判定的两个加成状态（明确 Some(true/false)，None 拒绝）。返回 raw definition、当前 XP、pre-modifier amount、各自真实规则的描述性加成及 after-known-modifiers amount；永远不会发经验、推进等级、接受任务、准备房间、完成任务、写数据库或创建 receipt。低于100的明确 boundary 是 CharacterCatchUpUnresolved；已100的 boundary 只表明原角色 XP 路径关闭，并不授予账号经验或推断其数量。

以后由同一持久角色、可信当前场景及真实任务/结算证据，原子完成全部原版副作用；真实完成 3145 后才能启用 4873；阶段 policy 进入同一次角色版本校验和提交。既有 NPT1/Stage12、角色存档、资产以及历史教程固定1248证据均不变。
