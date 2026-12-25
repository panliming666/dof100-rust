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

## 3145 六件装备的必要容量下界

独立源码核对（同一 C# 基线）：

- `CharStore.Bag.cs` `b4ca7e527c8e0766fa1117c7499dab8945ea894f`：
  `PlaceInBag(gear:true)` 使用 9..40+GetExpansionExtraSlots，独立实例每件占一个
  真实空位置，已有占用和 `LockedForCraft`（包括空锁）都不能使用。不将快捷栏空位
  当成六件装备空位。
- `CharStore.cs` `a18d884c9a224753b3c6bc0590763603508033bf`：
  原扩格为 stage×8，stage0..3。完整原始角色金钱字段 `GetGold/WithGold`
  是角色金钱而非账号点券。
- `TryAddQuestItems`（`CharStore.QuestCompletion.cs` 同上述 blob）：
  Gear=`QuestRewards.IsEquipment(id)||EquipmentMetadata.WornSlot(id)>=0`。
  因六件已证 cat1，真实原规则必须提供至少六个装备空位；原第七物品
  10165055 的 ItemCats4 仍不能独立证明最终 CategoryRange/gear/stack 语义，
  因为原 CharStore.CategoryRange 先检查实际 PVF/配置覆盖和特殊项目。保留待证。
- `WriteReceivedItems` 仅新位置清除历史元数据、按已知 `RepairCatalog.MaxDurability`
  创建耐久、特殊 rarity7 生成数据并完整反读保存库存。这里不提议任何实例/最终槽、
  物品耐久/属性或未证明的 PVF 内容。
- 真实 `PlanAndCommitQuest` 先验证完整成本/奖励及钱包上限，然后准备完整背包、
  钱包、任务、经验及角色级别，由 `CommitWithPassFact(...CommitQuestAndAdventure)`
  提交。普通低等级非特殊任务通过 `CommitQuestAndAdventure`
  （`CharStore.Adventure.cs` `0401b34151fa296c4ea684fe28107cf349c3e588`）
  调用原角色提交，而不是把装备或钱包独自写入另一个状态。

`assess_3145_equipment_headroom` 仅接受可信完整主包占用和锁投影、明确扩格0..3
与 job9/branch0；重复位置或未知投影拒绝。按装备位置的已占/已锁并集统计真实空位，
检查六件必要容量，不分配任何具体槽。六件空位足够仍**不能证明七项全部可发**，
也不能替代原资格、真实钱包、完整背包或实际事务；第七项及正式放置仍待原 C# oracle。

专项：`cargo test -p dof100-domain --test native_posttutorial_capacity`，
覆盖0..3扩格、恰六/缺一、已占且已锁的并集、快捷栏/未扩格不计、旧/未知/重复输入。

## 六件新装备的原始 metadata（非实际发放）

当前 C# `89c2ae96840ac2fd2b6a8e8f2e356e137809f520`，现有源码同一公开仓
资源原始数据独立解码、校验：

| 资源 | blob | 原 gzip B → JSON B | CRC32 | 总记录 |
|---|---|---:|---|---:|
| wear-sale.json.gz | 92734eb0c0187bc4fc62ca05dbca5252f5edd2ae | 289926 → 1699163 | 80208c62 | 82014 |
| equipment-meta.json.gz | 232d3b002d535c121039b42a251a81a2069b78b1 | 656605 → 4326620 | e6c73900 | 217751 |
| equipment-repair.json | e6ef26aedf248f5636f71d56974bfbac132f304e | 1484552 JSON | — | 59415 |

原件 `EquipmentMetadata.cs` `8e7b6bd04b4fb751b7eb116276b9d17953d064cc` 从
wear-sale 的[0]/[1] 得 worn slot/sale price，从 equipment-meta 的[0]/[1] 得
rarity/Lv；`RepairCatalog.cs` `c2801673cdd6217a756427ea8071c2b63b0426a1`
从原[price,grade,max] 得修理属性，未知 max 返回0而非猜值。
`CharStore.Bag.cs` `b4ca7e527c8e0766fa1117c7499dab8945ea894f` 的
`WriteReceivedItems` 真实新物品最大耐久>0时只在新槽初始化为原上限；同模板已有槽
不能重写现耐久。其 rarity7 神话创建分支对这些 rarity1 装备不适用。

| Item | 原内部穿戴位 | 稀有度 | 等级要求 | 卖价 | 修理原价 | grade | 耐久上限／新物品初始 |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 101010438 | 11 | 1 | 5 | 720 | 4000 | 5 | 45 |
| 400080187 | 13 | 1 | 5 | 648 | 3600 | 5 | 40 |
| 400130184 | 15 | 1 | 5 | 576 | 3200 | 5 | 34 |
| 400180184 | 12 | 1 | 5 | 504 | 2800 | 5 | 32 |
| 400230182 | 14 | 1 | 5 | 432 | 2400 | 5 | 26 |
| 400280189 | 16 | 1 | 5 | 432 | 2400 | 5 | 26 |

`job9_3145_equipment_metadata` 只返回六个真实同版固定装备模板的纯描述。
复用原内部装备位枚举，但不把这些奖励误当初始 Lv1 装备、不分配实例或最终背包/穿戴
位置，不创建任何属性包、不改变现装备耐久或实际角色资产。10165055 在上述三表无行，
原 ItemCats4 仍不能证明实际 `CategoryRange`/stack capacity 的所有优先覆盖；
`ModCatalog.cs` `39e7f2b87c326bf19d7b9e8cdf71d8c7962cfb08` 还有实际安装作品
规则，因此仍待同版实际原始判据，不用邻号、旧版本或缺失记录推断。

专项 `cargo test -p dof100-domain --test native_posttutorial_equipment_metadata`，
只验证真实六个键、原穿戴位、耐久/修理/卖价及未证输入拒绝。

## 第七项真实运行分类与整包容量形状（补充实际 oracle）

C# 实际隔离 MySQL 8.4 oracle run51739917156/job159948199035 真实通过158项，
`OBS C34 item` 直接证实 10165055 在当前无相关 MOD 覆盖的源实现中：

- CategoryRange177..232，未扩格实际 BagRange177..208；当前实现 StackCapacity
  2147483647（int.MaxValue fallback），SeparateCopies=false，WornSlot=-1、
  rarity=-1、requiredLevel=0、MaxDurability=0，原新物品无耐久记录。
- 真实 C34 3145 该项实际在177，六件装备实际在10..15，耐久均为各原最大值。
  此次 slot9 已被实际随机剧情卡占用，不能把任何实际落位或随机卡/金币当固定配置。
  此角色实际 3145 领取金币不增；下一合法 4873 真实钱包从1132到1233（+101），
  背包不变，重放不写。以上是一次实际合成角色流程而非全版本随机结论。
- `CharStore.SpiritStones.cs` blob `07f198715ac02ccf4d918019807018727e757c21`：
  SplitLimit 原配置、活动物品、MOD限额等优先；StackCapacity 特定规则后才
  fallback int.MaxValue。不得称该数是原物品未取得的 PVF stack-limit 字段。
  `CharStore.JarGuidance.cs` `d22af00531ba0b683cfee259793c26c9456bd536` 的
  SharedStone 仅490024545或490022159，10165055不适用期限相等的合并限制。
- `CharStore.Bag.cs` `b4ca7e527c8e0766fa1117c7499dab8945ea894f` 原 PlaceInBag：
  普通可堆叠在实际合法范围、未锁同模板且数量<=cap-1时可以合并，否则需要空且未锁
  位置；六件 gear 仍独立占位，两个类别互不争夺槽。
  `CharStore.cs` `d080d6d69761aa63a473188e27867a36c65bdd3d` 原 GetInventory
  过滤过期/归并固定槽，保留有效角色库存观察；WithInventory最终按槽排序。
  此候选不推断漏掉或未知的真实库存、锁、过期记录。

`job9_3145_quest_item_metadata` 只有独立可信已核验当前CN100无相关规则覆盖时才
返回该实证描述。新 `assess_3145_reward_capacity` 要求完整当前有效主包/锁、原
角色scope、已知扩格0..3、原职业及规则；在六装备容量前置基础上验证10165055
实际可合并或有空位的必要容量形状。未知数据、重复/畸形库存、超过封闭数值范围等拒绝。
不选择具体合并槽或新槽、不分配实例、不创建属性、不写角色、任务或钱包，也不把
`fits_capacity_only` 视为领取或原事务成功。真实角色统一 allocator/metadata写入及
当前版本/原资格/同原子存档仍待接入。

专项：`cargo test -p dof100-domain --test native_posttutorial_quest_item_capacity`，
四组覆盖实证分类、原扩格、满栈/可合并/锁空位、非法位置、装备独立容量与未知状态。
