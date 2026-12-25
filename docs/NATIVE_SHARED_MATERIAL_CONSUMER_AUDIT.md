# 共享晶块/灵魂：原版入口迁移证据与边界

这是原版 source 审计与当前 Rust 已有消费路径回归，并非已接通共享事务。

固定源 C# dev `162ac3aa86e5c161f977b28e744dbd36a1045c69`；真实合成 MySQL RED [run51742608766](https://github.com/panliming666/dof100/actions/runs/51742608766/job/159956801871)，测试源 `6835930e`、30 PASS/15 RED，`tests/NativeAccountFixedMaterialsMySqlRegression/Program.cs`。两同账号角色原材料独立，C21 只能扣选角自身；不应将此当作共享已完成。共享12白名单、固定格363..374：3033,3034,3035,3036,3037,3262,10100115,10100116,10099773,10099774,10099775,10158124。历史非固定格的旧材料不是自动迁移依据；普通材料/金币/装备/专业状态不因这一变更共享。

## 已证入口

- C21 赛丽亚：`CharStore.SeriaShop.cs`4008ad5b L38–51，每个3033..3036消耗3037×5，原角色交易。四种固定产品要在同一账户扣/增；其他11个商品仍原角色背包/金币或活动规则。Rust `seria_shop.rs`旧 Character 聚合与固定背包栈、`storage/seria_shop.rs` 旧仓储不可并行成为新共享余额。
- C238 副职业生产：`GameServer.ExpertJobs.cs`b158e6f1 L42–66 当前已选角色/账号/Town/专业，8B recipe,count,catalyst；`CharStore.ExpertJobs.cs`c1847214 L31–72 检查 learned、rank、1..999、catalyst=65535、乘法/槽唯一，过滤非法固定晶块位置，再 ConsumeQuestItems，确认产物可放入背包，完成专业经验推进后角色提交。原 `ExpertJobs.Pvf.cs`cb32c271，2600082 每份3262×3（另2610024×20、2610038×3、10015515×2）；2600105/2600107/2600281..2600285/2600615..2600619 等每份3262×5。先完整验证所有成本/产物/角色，再共享扣费和角色材料、产物、专业经验同一事务。
- C593 附魔：同上 handler L67–86 + CharStore L78–146，角色专业1、已学配方，等级≥learn/guaranteed、耐久≥1、两个不同合法真实槽均未锁，卡片匹配且装备单件/部位/规则/已有属性合法；本地先选卡−1，再扣配方材料。 `EnchantCards.Pvf.cs`a218aa76，10015132=(3227×30,3167×40,3262×10)、10015151=(×40,×60,×20)、10159564=(×35,×50,×15)。本地材料不可共享；黄金晶块需账户 CAS；已验证装备附魔变更、机器耐久−1和专业经验与新账户材料一起提交。不得先消耗卡片或账户余额后才发现装备不合法。现 Rust 尚无该原专业/附魔 handler。
- C80 强化：`GameServer.EquipmentCraft.cs`42c8a484 L67–119，当前玩家/Town、实际目标槽/物品，保护券有效约束；普通 NPC Kiri 分支 method0 + material=-1 或实际来源3037，`KiriUpgrade.Pvf.cs`d714de71 L10–49 原3037强化消耗表从10、20等，价格另有原等级、品级、部位、折扣，当前 Kiri 要 Town39/0、Lv≥17、完成3156、接近 NPC。不能外推到增幅/portable/ticket/勋章。实际 `PortableReinforcement.Pvf.cs`9fec3c2e L74–203 `KiriReinforce→ReinforceOrdinary(paid=true)`，list0/3、真实模板/部位/actor映射、目标未锁、完整耐久、旧状态/非成长/Type0、保护券合法。显式源须未锁且唯一合法3037格，自动源−1与合法固定格367优先，其他合法格按槽序；略过坏格，旧错误格不应因共享池足额而放行；金币足额后从候选扣3037，完全满足才继续。预先保留破坏产物3243角色背包容量，原始随机与修正、成功或失败的等级/保护券/销毁/称号、`SaveUpgrade(row,root,bag,key,next,destroyed,cost:gold,passType:16)` 同一持久事务；失败实际仍可能扣原费用（不能和验证拒绝混为一谈）。增幅返回3244、Klonter产物3242和保护券不在共享表，不能扩大。Rust 当前仅有 starter repair，不存在原强化实例/随机/完整费用和原C80处理，不能用成本纯函数代替完整实际行为。另 Klonter `CharStore.Klonter.cs` NPC26/shop35，3242×quantity 需要3037×1000×quantity，数量/容量/锁与角色产物原子；3242本身不共享。
- C34 任务交付：`CharStore.QuestCompletion.cs`b812c74f L117–165,L178–208,L229–231，先实 active/未完成/eligible/step/remaining 后依据真正任务种类取得成本 (PetProgress、ExpertJobs、NpcQuests、QuestCollectionDrops)，实际扣除和产物、金币、EXP、前置状态同提交。原材料查询 C33/N561 必须与同一共享账户快照一致。Rust 目前397条原收集定义中72条成本触及白名单（3033:3,3034:63,3035:63,3036:2,3037:6,3262:1；其余六魂在该表0），如649金币150000与3033/3036各1000，676需3037×100、677×200、12829需3262×100。现 `native_collection_quests.rs` 只已验证角色 BAG proposal，未锁逆序扣减和位图，不是最终任务事务。不能把这些72条全部说成实际可接受/完成；C31/33/34/561 实际权属门仍要保留。
- 领取 C43：`GameServer.DungeonRewards.cs`2ad445e6 L18–130，真实 GroundDrops key、当前地图、Dungeon/owner；特殊币/活动分支先行，普通 GrantDungeonLoot 使用 `pickup:{DungeonEnteredAt.UtcTicks}:{drop.Key}` 原收据，再检查提交变化，成功才标 Picked/N39/N14。共享入口需将这张事件收据与账户信用原子提交，重复 key 仅同 receipt，不双增；不授权任何客户端传来的物品或数额。
- C26/C235 分解：`CharStore.Disassembly.cs`49b3df33 L76–164，先验证互异未锁真实装备/分解资格、机器/提取器，删除在私有候选，验证每份材料容量后才提交。五色无色/金色产物中实际共享项需走账户信用；原输出随机量/机器经验、称号6537及活动/史诗碎片独立规则不能省略。不得把分解原史诗碎片集合（已有账号AdventureData）等同新六种灵魂。
- 装备材质转换：`CharStore.Adjustments.cs`6eb6a177 L112–154 原普通分支500000金币、对应材质80、10099775传说灵魂1，未锁合法真实目标/材料，最后保持其余属性、同步登记。只传说灵魂移到账户；普通材质与金币仍需同角色事务，特殊转换器分支不自动改。
- C25 罗杰/梅尔文：Rust已证31条、43材料与共享12零交集。此闭域无需改成本账户，不能把原全部材料统一搬到新账本。

## 事务与测试要求

单一账户余额源；角色固定格只是同账户版本与当前角色版本的投影，不落第二份可独立修改数量。每次原本由该角色事务消费/产出的白名单项，均要在同一数据库事务中校验账户、真实事件/角色版本、普通材料、锁、原产物容量/属性/奖励和角色状态；失败或未知提交不发布成功，不提前消耗，不允许重试重复扣费。角色A/B跨并发同账户余额竞争、跨账户隔离、锁、溢出、原费用/非白名单、重启、事务失败与重复收据为必验。文档仅列明确核过的入口，不声称全部消费者已穷尽或所有旧角色已迁移。后续实际源核定后扩充。

## 实际原版测试复用入口（源码定位）

以下是原已存在的 C# true-MySQL regression 源，不把源码 fixture 本身当作本轮运行证明：
- `tests/NativeKiriLegalCubesRegression/Program.cs`698a06f3：武器101040585、Lv100、槽9/满耐久48、+0→1确定成功，3037×10，原价354600；明确 source367 或自动−1；错格10仅有/混合/合法库存不足拒绝，合法与混合只扣真正固定格、金币精确、一次世界 revision。这个测试应保留旧错格负例并将真实 canonical 来源改成账号视图，证明原 target/锁/费用不受影响。
- `tests/NativeReinforcementDurabilityRegression/Program.cs`bc405088：同武器，bag/worn 两种、ordinary/portable 两种，真耐久47/0拒绝并零写，48或原版缺记录默认为满耐久成功；portable490021325独立道具×1，不扣普通金币和共享3037。
- `tests/NativeExpertFixedCubesRegression/Program.cs`b881736b：低阶附魔师 recipe2600141 生产 C238，3033×10（固定363）、普通2610030×1→2610034×1，当前合法qty0/9拒；100合法成功仅扣10；实际专业经验0或1，机器耐久不变，金币不变。共享账户测试务必包含颜色3033，而不只高阶金晶3262。
- `tests/NativeEnchantFixedMaterialMySqlRegression/Program.cs`96f2e70a：recipe10015132、卡3600、装备101011021、金晶3262×10，原合法固定368和旧材料区121..176可用，其他错位拒或保留。原 ordinary 3227×30/3167×40、card×1、机器耐久−1，经验12..15、装备其他属性/extension/技能/穿戴/金币不变，一次实际提交。共享迁移的历史合法金晶处理必须有明确一次性迁移及收据，而非把来源未知的旧角色堆叠在每次消费时并入账户；若相冲突需真实测试和人工确认。
