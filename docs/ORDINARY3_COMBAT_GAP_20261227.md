# 普通地下城3的C39后续开发清单

固定参考为C# `dev` 提交 `68d38fbd5e2a26e6cbef6a500325a27299ddac1f`。本文件来自源码及已生成JSON读取；没有本地编译、测试、数据库或客户端执行，也没有放开Rust普通地下城3战斗。当前教程C39/C43实现和普通3的C16/C37入口是不同的已实现范围，入口恢复本身不证明普通3击杀、掉落或结算已经恢复。

## 原路线与可以复用的部分

默认地下城3使用 `Packets.cs:51–100` 的6房 `58548..58553`，共32只怪物，原等级均为5，monster code为1..12。末房58553有8只怪，actor430/code12的wire type为3。`StoryEntry.NoCombatExp(3)`为false。

原4条故事布局来自 `SirocoQuestChain.Layouts.Value`，不是默认6房的别名：

| Quest | 房间 | 原目标 |
|---|---|---|
| 3145 | 76121..76126，6房 | First76121，Boss/Target76126，Maze1 |
| 3146 | 76131..76136，6房 | First76131，Boss76136，Target0，Maze2 |
| 7939 | 655811..655814，4房 | First655811，Boss/Target655814，Maze3，Secondary |
| 7940 | 655815..655818，4房 | First655815，Boss/Target655818，Maze4，Secondary |

现有C39的当前角色归属边界、短体/越界actor、已确认击杀复报N38、经验公式、成长技能/SP退款、副职业等级通知、满级冒险团经验/熟练度、实际耐久写入和后置账号通知，可以作为公共实现复用。复用时要保留原提交点差异：`AddExp→SaveRosterRow`直接保存；只有真实发生耐久变化的 `CombatWear→CommitCharacterState` 才走缺失切装引用清理。教程完成函数与7115固定金币不是普通3的完成或掉落规则。

账号agent已提供 `NativeOrdinaryThreeRoomOracle.Metadata()`，覆盖26张地图的真实actor/code/level/kind/special/friend、原 `RoomMonsterCount`，并补每map `Packets.IsBossRoom`、每actor `Packets.RoomBossPlacement` 原调用结果。后续应复用这一份实际导出，避免根据wire type重新猜boss或友方。其C45开发还区分了普通6房清怪/相邻门控与4条故事布局的门控，C39的击杀集合要与该实现使用同一份run状态。

## 首次普通击杀已经有真实掉落

`GameServer.StoryDrops.cs:157` 的 `IsStoryDropRoom` 根据故事地下城索引判断。地下城3在该索引中，所以即使没有已接受任务、没有活动故事布局，也会进入 `RollStoryDrops`。把教程无掉落N38直接用于普通3会丢业务。

现有生成资源 `story-drops.json.gz` 的Lv5行是：Rates `[1,15,986,60,250,0,0]`，Gold `[5,44,13]`，Range `[5,3,3]`。在默认倍率、单人、难度0下，普通怪三类基础概率依次为金币9.86%、stack0.6%、装备0.5%；wire type3的boss依次为65.07%、2.4%、42%。这些数值来自 `RollStoryCategory` 的不同category倍率，不应把同一个倍率套到三类上。

`DungeonRewards.StoryLoot` 还会并列调用世界材料规则。Lv5适用6个材料：3030的850/10000，3028、3027、3142、3151、3156各830/10000，每项独立抽取。`AppendMonsterItems` 又为code3追加卡片3619的5000/1000000，为code5追加卡片3610的2000/1000000。其他附加分支要按实际地图/职业/任务/活动输入核对，不能只采样到一次空掉落就将其删掉。

所需最小输入是原 `StoryRules` 的Rates/Rarity/Type/Difficulty/Party/Gold/Ranges/Gear/Stacks、原 `StoryMaterials` 与相关monster独立掉落行、原repair/item category资料，以及全部26房的原actor数据。上述是已有生成资源或源码字段；无需查询或编辑原PVF。

随机数应由服务端可信来源提供，并记录每种原抽取的边界。原路径包含 `Next(10000)`、`Next(1,1000001)`、带上下界的金币浮动、stack相对权重和 `NextInt64(weight)`；现有只描述武器/防具磨损的 `CombatEntropy` 不足以表达它。组件对照可给原 `StoryLoot(...,Random,...)` 显式输入，完整派发仍应独立验证，不能将某次整包掉落作为生产规则。

## 地面物品与C43必须一起补

`RollStoryDrops` 按原run的 `GroundDrops.Count` 分配scene，`scene=2000+count`，`key=200000+scene`，把map、物品和数量保存到ground记录。`Packets.GroundDeath` 在N38中发布这些记录。复报已杀actor只重发空的9字节N38，不重抽物品、经验或耐久。

普通3应走 `GameServer.DungeonRewards.cs:16` 的 `HandleDungeonPickupAsync`：

- 未知key回Fail22；短体在故事掉落分支被消费；已有key还要核对当前Dungeon、角色账号和drop.Map。
- 金币经原run/key的 `GrantDungeonLoot` 回执入账，标记Picked，再发Ack43、PickupGold N39和钱包N14。
- 普通物品经同一类持久回执放包，保存Picked和实际槽位，按源顺序发Ack43、地面移除N39、实际最终数量N14，以及收尾钱包N53。重复Picked不再放包或增加物品。
- 锁格、满包、分栈/合栈、期限与切装清理、卡片/装备分类及账号固定材料要使用原写路径。物品拾取失败需要保留可重试地面记录。金币到账与收入挑战同事务，角色物品与世界共享余额同事务。

## 故事3146是独立对象命令

`QuestObjects.Pvf.cs:68` 定义 `(Dungeon3,Map76131,code13099)→Quest3157/Count1/Collection=false`。这条C39的开头是32位对象code，不是16位monster actor。`QuestObjects.IsObjectReport` 要求至少70字节、owner为FFFF、6..35为零、body37为1。

`HoldStoryObject` 能在真实DungeonSelect阶段保留该次提前报告，C37的 `ResumeStoryObjectAsync` 只在同角色、同run、同route、同map且当前有效时重试。需要保留原 `PendingStoryObject`，并新增或等价保存 `SirocoChainQuest` 与按map/code记忆的 `DestroyedQuestObjects`；不能用普通 `KilledByMap` 顶替对象回执。

命中后走 `FinishObjectStep→PlanAndCommitQuest`，自动完成子3157并推进同父3146的下一子任务3054。原metadata明确 `3146.Required=[3157,3054]`、`SubMapClear(3146,3054,76136)`。对象不增加Kills、不发monster经验或把13099截断成N38 actor。成功响应包括真实任务物品差量、压缩N342、N21和N561。该任务写入及对象计数要在失败/重试测试里一起核对。

## 清房、boss和结算分开

普通C39末尾先 `RecordStoryRoomAsync`，然后按当前布局/房间、原敌人数、实际击杀集合、`StoryFullClear` 和任务条件决定N31。3145/7939/7940可能保存目标完成标记；3146会保存地图子任务3054，并要求 `QuestClearReady(3146)`。故事友方退场可走 `sceneRemoval`：它与教程友方“计数但经验为零”的分支不同，不能只替换最后一行教程完成调用。

默认6房的boss清理设置 `SettlementStarted` 并发N31，不自动标记 `tutorial_finished`。原普通分支与教程C117也不同：教程C117可追加RoomKills和调用教程完成，而普通3的C117只走普通boss确认响应。C46随后进入 `PublishSettlementResult`、清图奖励、任务/卡片和后续C70/C71/C72流程；本次 `tutorial_finish::plan46` 对普通3不准入，不应复用成空响应。账号agent另做未结算普通3的C42退场/虚弱/标题返回，不能据此宣称已完成boss后的翻牌出口。

## 分块交付与验证

| 次序 | 开发块 | 需要的实际证据 |
|---|---|---|
| 1 | 原输入固定及公共击杀底层 | 复用26房metadata；导出原StoryRules/材料/独立掉落；组件逐输入比原StoryLoot与XP/wear |
| 2 | 默认6房C39和地面记录 | 首杀、复报、错actor、清房、N38完整内容、跨房地面key/当前map检查、SQL失败前不发布run状态 |
| 3 | 通用C43 | 金币、材料、stack、装备、卡片、满包/锁格、重复回执、实际余额/物品/共享池与frame顺序 |
| 4 | 4故事布局与对象 | 3146提前C39→C37重放、3157→3054、其它目标完成、友方退场、原任务响应及失败重试 |
| 5 | 普通boss结果及退出 | N31→C117→C46完整结算、翻牌/继续/回城、免费牌未领取、重发、奖励幂等、虚弱和进城外观后置 |
| 6 | 全链路与回滚 | 实际C4→教程退出→普通3C16/C37→战斗/拾取/跨房→结算→C42；角色/world/document触发器、stale owner、同run回执、foreign隔离 |

所有运行验证继续放在GitHub Actions。上述清单尚未执行普通3战斗测试；教程专项通过、普通3入口通过及普通3完整战斗通过必须分别记录。
