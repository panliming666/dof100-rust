# 普通 3 战斗输入固定与实现边界

固定 C# 参考：`dev` 的 `68d38fbd5e2a26e6cbef6a500325a27299ddac1f`。本轮只读源码、读取原始 gzip JSON、编辑、格式化和提交；运行验证由 GitHub Actions 执行。先前差距调查为 `ORDINARY3_COMBAT_GAP_20261227.md`（e67c72d）。

## 本次新增的可审计出口

`NativeOrdinaryThreeCombatOracle.Metadata()` 直接调用和读取原 C#：

| 输入 | 取值方式 |
|---|---|
| Lv5 普通掉落表 | 读取原程序集 `FreshRoot.story-drops.json.gz`；保留该等级 Rates/Gold/Range、全部 Rarity/Type/Difficulty/Party，按原等级窗口导出 Gear/Stacks |
| 世界材料 | 原 `DungeonRewards.StoryMaterials` 字段，保留 Min/Max/Rate 和原数组顺序 |
| 怪物独立掉落 | 原 `IndependentByMonster` 中基础六房实际 monster code 的行 |
| 任务书籍 | 原 `StoryBookSources` 中实际 code 的行及原引用 `StoryBookPools`，保留率、池顺序和权重 |
| 物品规则 | 原 `CharStore.CategoryRange`、`DungeonRewards.IsEquipment`、`EquipmentMetadata.Rarity/WornSlot`、`RepairCatalog.MaxDurability` |
| 其他附加 provider | 对六房全部 32 个实际 actor 调用原 IndependentMaterials/Fragments/Stones/Books，使用最小合法随机值并记录每次随机调用与结果 |
| 核心组件对照 | 调用原 `StoryLoot` 和原附加 provider，记录随机接口、上下界、实际返回值、最终物品列表 |

原地图/actor/好友/boss 资料继续复用已由 Actions 导出的 `ordinary3-room-catalog.json`，本次不改查原 PVF。

组件随机 trace 是输入：Rust 应逐项消费并核对抽取接口及边界，不能只比较最后一次随机物品结果。生产随机值须来自宿主的可信随机源。原方法明确接受 `Random` 参数，测试使用记录该参数调用的子类，不替换原算法。

## 新确认的实际依赖

1. 基础六房的 `IsStoryDropRoom` 在没有 accepted quests、没有 active route 时仍为 true。导出器通过原私有方法直接记录这一事实。
2. 原 Lv5 窗口为 `[2,8)`，有 192 行 Gear、2 行 Stacks。两个 stack 是 6002（等级 5、权重 900）与 6004（等级 3、权重 800）；总权重 1700，不能按两种物品均匀抽取。
3. Rarity 累积阈值为 700000、964900、990000、1000000、1000001、1000002、1000003、1000004。原抽取为 `[1,1000001)`，因此本等级常规抽取只能到 rarity 0..3。stack 没有对应稀有度时回退到原 rarity 0 池，仍使用 900/800 权重。
4. 默认难度 0、单人普通怪的金币/stack/gear 原阈值分别为 986/60/50（分母 10000）。boss 则分别取 floor(986×6.6)=6507、240、4200。金币浮动抽取 `[-13,14)`，以原整数除法生成实际数量。
5. 六种世界材料独立抽取；code3 和 code5 还分别调用卡片 3619、3610 的百万分率原行。
6. 除先前调查明确的卡片外，**code12 boss 还有任务书籍掉落**：`DungeonRewards.StoryBooks.Pvf.cs` 的原行为 `Rate2300/Pool0`（分母 1000000），Pool0 为 10149045..10149052 各权重12500。原表 code9 也有同一行，但 Actions 导出的实际六房 `Monsters` 不含9；该行仅用于组件契约对照。书籍不能被当作无规则的附加 provider 删除。本次输入出口保留了实际行、池、物品类别和强制命中的原结果。
7. 无 active route 的 boss 仍可能追加原宠物任务 2112 的 1065，条件包括本局已付疲劳、原 EntryPetSerial、实际装备宠物及未达五朵；Lv17+活动角色还可能追加 JewelPouch。它们需要独立上下文，不能从常规掉落表中推断。

组件样本覆盖固定种子的普通怪/boss、全部命中/全部未命中、金币专用分支、三大 category 概率两侧、rarity 边界、stack 权重899/900/1699、六种材料概率两侧、两张卡概率两侧和两类书籍概率两侧。最终样本数由原出口打印，不以采样到空掉落作为系统不存在的依据。

## 后续生产实现的提交点

| 块 | 原源要求 | 当前状态 |
|---|---|---|
| XP/wear 公共底层 | 复用已验证教程计算，但保留 `AddExp` 与实际 `CombatWear` 的独立保存点 | 已仅公开原 helper；新纯计划给宿主返回角色/世界/响应，独立原 C# core 命令验证 |
| 基础六房击杀 | 原 actor/重复/好友/passive 过滤、真实 KilledByMap 与 RoomKills、掉落登记、N38、N31 | 已实现当前 owner、无 active route/无 accepted objectives 的默认六房；其他任务回调仍须独立计划 |
| 随机组件 | 原概率、权重、附加卡片和书籍、每次随机抽取边界 | 已用 Actions 原始资源实现；172 个原随机调用 trace 逐接口/上下界/物品对照 |
| C43 物品写入 | 原 `GrantDungeonLoot → PlaceInBag → WriteReceivedItems`，保留槽锁/满包/分栈/期限/属性/切装清理及 receipt | 已实现原六房未计时掉落池；完整原物品规则逐种入包/重复对照待 Actions |
| C43 文档依赖 | `OperatingRules().Pickup` 来自原 `operating-settings-v1` native document；可能生成 Cera、物品、收尾邮件与播报 | 接线必须读取并核对文档；空配置范围需要明确，不能静默忽略启用规则 |
| 标题与挑战 | 金币7/77/777/1777可能推进6541；白装可能推进6542；金币收入挑战和 Journey 有独立副作用 | C43包含两类标题与账号收入挑战；Journey389由独立模块继续恢复，当前须显式 inactive |
| boss后 | N31后并不等于结果已发布，普通C46/卡片/继续/免费牌/回城另有业务 | 仍属后续块，不把入口/C45/未结算退场通过作为完整战斗通过 |

本次可审计的最小交付是 Source 输入出口及本清单。不得在已选择普通3但尚未恢复真实掉落、回执与后置条件时把空 N38/空 C43 当作原版成功响应。

## 基础六房 C39 纯计划

`combat_supported` 明确限制无任务目标的基础六房，不替任务支线执行空回调。`plan39` 从宿主 `LootRandom` 获取真实随机值；`plan39_with_outcome` 仅供独立组件已验证后，把原 `Random.Shared` 的结构化物品结果交给整段 core 对照，并不接收协议字节。

`NativeOrdinaryThreeCombatOracle.Read(...)` 导出 `Game.OrdinaryThreeCombatFlow`，与 `Game.OrdinaryThreeCombat` 原始掉落元数据分开。16 个持久夹具实际经过 C4/C16/C37，再调用原 `DispatchCoreAsync`：65 条 C39 覆盖六房全 32 怪、重复/无效 actor、失去 owner、等级提升、满级冒险经验、70/100 边界、玩家死亡/已开始结算仍可报告、首领清场及免费复活 N32→N31。逐命令保存完整物理角色、world、owner roster、runtime、全部原帧及真实新增地面记录。

默认六房对等级 1..100 的原 `ActivityRecommended` 为 false；本范围没有普通任务收集/狩猎及宠物任务 2112，也没有推荐活动的破罐/粉尘/宝石追加条件。启用任务、活动或其他副本类型需要对应源逻辑后再扩大准入。C43 及结算尚在下一块实现，未由 C39 响应替代。

## C43 原地面回执与仓位

`ordinary3_pickup::plan43` 接受可信宿主地面记录；客户端只提供 key，不提供物品/数量。新物品使用原 CategoryRange/StackCapacity/SeparateCopies、仓扩、锁与 first-fit 顺序，复用独立的 received-item writer；不借移除 API 写入新增物品。EAF实测补齐首领任务书的14天 VoucherDays：按原 raw 库存和 expiry 保留旧复制、过期重收时重定日期，不把书籍当未计时。新耐久采用原 MaxDurability，清理旧裸槽属性时仅空位重定位原穿戴 seal/durability，保留其他槽和角色字段。固定材料只作暂态视图，物理角色不写入共享槽。

receipt 按 key 存在判断，值为 false 也已记账。已记账而未标 picked 的物品没有新库存增量时按原 Fail22；金币 replay 仍发 ACK43/N39/N14 且不重复加币/挑战。普通物品首次成功按 ACK43→N39→实际增量 N14→N53 排序，picked 重复省去 N14。原金币分支不写 `PickedDrops`/`Op43Count`，与 7115 固定金币分支分别处理。

`NativeOrdinaryThreePickupOracle.Read(...)` 提供 28 个原真实持久 family，并逐种测试原元数据全部物品的首次与重复拾取。涵盖满堆/满包/锁/扩容、空槽旧字段、特殊库存保留与序列化、receipt true/false、重复槽、标题完成与上限、钱包溢出、短体/未知 key/错误阶段/旧地图、真实 world trigger 与 stale 保存拒绝。每命令输出选中角色和物理 SQL 前后、全部 globals/runtime/帧，以及实际 Journey389、运营规则和完整 auction-mailbox 前后。7金币仅是标题原分支的独立边界夹具，不声称 Lv5 普通随机表会抽到7。

本块显式要求原 `VisibleTogether(389)==false`、原 `OperatingRules().Pickup` 空且无既有运营发件队列/播报。Journey 的金币/装备拾取不要求 recommended，不能由普通3非推荐地图推断其不存在。其原文档计划与持久事务由独立后续块接入；本子集不作为默认活动全链已贯通的结论。
