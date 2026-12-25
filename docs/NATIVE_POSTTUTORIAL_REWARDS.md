# 原版教程后 job9 的 3145/4873 奖励布局（纯领域）

## 真实来源与当前边界

C# 当前原版提交 `e02ce8e6aba76243f2722bb5b179e6be2d972fac` 中
`100CN/02-开发源码/精灵的诗歌/src/FreshRoot/quest-rewards.json.gz` blob
`4dedd8123891b01720a86eb464bfce81cffe6690`。已对实际返回的 52,527 B gzip
独立完整解码，原数据 462,645 B，CRC32 `8a7e27a9` 与 ISIZE 一致。只保留精确验证的奖励字段，不迁移整个资源或历史版本资产。

| 任务 | Lv | Exp | Diff | Epic | Ign | Raw Gold | 固定总行 | 可选行 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 3145 | 1 | 278 | 1780 | 1 | 0 | -1 | 379 | 0 |
| 4873 | 1 | 103 | 30 | 1 | 0 | 0 | 0 | 0 |

EXP 字段仅描述源码，本模块不计算或授予经验。原 `QuestRewards.Resolve`
（`e184ba1d6ecb331aea3b97c583264d05bb008d99`）过滤当前 job/branch（-1 表示通配）。
3145 对 job9/branch0 的真实有序固定奖励为：

| Item | 数量 | Raw job/grow | ItemCats |
|---:|---:|---|---:|
| 10165055 | 1 | -1/-1 | 4 |
| 101010438 | 1 | 9/-1 | 1 |
| 400080187 | 1 | 9/-1 | 1 |
| 400130184 | 1 | 9/-1 | 1 |
| 400180184 | 1 | 9/-1 | 1 |
| 400230182 | 1 | 9/-1 | 1 |
| 400280189 | 1 | 9/-1 | 1 |

Cat1 是原 `QuestRewards.IsEquipment` 与 CategoryRange 9..64；Cat4 对应
CategoryRange177..232。原 `CharStore.TryAddQuestItems` 另检查
`EquipmentMetadata.WornSlot`、实际 `PlaceInBag`、锁、实例和容量，不能只凭
ItemCats 推断最终槽位、属性或可堆叠性。3145 的 raw Gold=-1 → 原 base gold 0；
4873 raw Gold=0 / Ign0 / Lv1 → 实际 GoldTable[1]=101（不是角色当前等级索引），
且原 NPC 任务无物品成本/奖励。无原历史86/90/95对应证明。

## 当前实现

- `job9_reward_layout` 仅返回原版 job9/branch0 两条静态来源布局；
  `validate_job9_reward_layout` 对独立源解析的固定道具列表检查精确顺序及数量，
  不可充当任务完成或背包放置凭证。
- `plan_4873_wallet` 是 item-free 4873 的纯钱包候选，要求可信同realm/owner/role
  revision/selection generation、当前玩家和Town、已完成教程和3145、真实 active4873、
  未完成4873、真实持久会面ready与独立原 hand-in 资格，当前 live role gold 不明则拒绝。
  Gold 是原非负 i32 且 checked add101；不使用 birth gold 或 account Cera。
  不提供实际发奖、EXP、任务状态、原子写入、成功通知或重放收据。
- 3145 原任务真实路线及经验规则由其它独立模块验证。此处不猜完整物品放置、初始
  钱包或原下游行为；后续必须使用统一真实live bag/wallet/role版本及原子提交，不能
  与旧 generic Character 另造第二份资产。用户原版阶段配置仍需独立权威准入。
- `quest-catalog.json` `f83c616e58d5e4420dc99a570ab70f9826e0999b`：
  3145 min1/no prerequisite；4873 min1/previous3145。原
  `npc-quests.json` `085ac5054c805870a726797ef4aae2e9bf46ce2c`：4873 meet NPC
  Data[1]，原始起始 NPC1247；`GameServer.NpcQuests.cs`
  `71ff64092a4747ad648d28fdb37937bdaf408019` 第一会面 Town38/0、已记录对话
  后可以在普通 Town hand-in；`NpcQuests.cs`
  `dbb813e8766a0d71b7e3ac47e3475039a910821e` 保存 NPC ready。
  `CharStore.QuestCompletion.cs` `b812c74f1558baefaf9cdee1e6679e78368ac9a0` 保持
  已接/未完成/合法原任务、成本、原奖励、钱包、任务记录、经验、物品的一致事务。
- 实际 C# job9 教程 oracle 已证完整教程后 Lv2 XP1248、Gold0、空任务/背包；
  原 3145→4873 post-tutorial 全流程持久奖励尚待单独真实 MySQL oracle。此处没有
  将资源元数据当作已实际领取或历史版本推论。

验证：`cargo test -p dof100-domain --test native_posttutorial_rewards`，
覆盖七项原始有序布局、Gold负一/零表索引、未知道具/职业、外角色/旧选择、未具资格、
未提供钱包、重复完成及 i32 边界；不需要数据库、网络或客户端。
