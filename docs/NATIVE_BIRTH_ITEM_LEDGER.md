# 原版新建角色的角色级装备实例出生账本（纯领域）

依据已实际合入的 [原版Lv1初始穿戴](NATIVE_STARTER_EQUIPMENT.md) 与初始职业/技能计划（Rust dev `280e3ac0449773b6b2702b15b45bb66121544b5a`）。C# 固定 `52fbb902` CharStore.cs blob a18d884c9a224753b3c6bc0590763603508033bf L650–735 的 NewState 是六个 `[internal slot, template]`，初始空携带物品、无显式装备属性/锁/耐久记录；原C#并没有持久装备实例ID字段。L796 GetEquipment 允许真实空列表，不凭空补发新手装。Packets.cs blob95d9ca89daff35a5d07bf647985a7ee5d35be17d L11286 的已证初始耐久为最大值。

- 仅从真实已验证 NativeStarterEquipmentPlan 构造独立 fresh ledger。六穿戴槽内11..16按固定顺序使用本地非零实例ID1..6，next_instance=7；这是 Rust 每个未来角色内部的确定性出生约定，不是原版客户端或真实全局角色ID，也不与 skill slot/actor slot 混用。每件量1，准确模板/内槽、当前耐久=max，初始属性是已证 fresh 无显式记录，未锁。
- 携带装备、材料聚合视图独立且初始明确空，称号明确已知空；佩戴的六件装备不混入携带库存。不存在继承旧状态、自动恢复或生成未知记录的构造。完整验证核对同一canonical职业/分支、槽唯一、实例唯一且小于next、精确1..6/next7内部约定、对应原版模板、数量/耐久/属性/锁。没有公开未核验 restore、通用发物品、移动、售出或继续分配接口。
- 将来扩展应使用此设计的一份**角色级权威实例域**与一个单调 counter，bag/worn/title只由有类型位置或受控投影区分，不能让新旧两套 counter 同时独立可写。当前旧 NativeBagState/NativeWearState/Character/V1–V5 不改，不创建第二个live allocator；此值只是合成/待真实创建集成的纯计划。将来全身6槽与其它真实装备需要独立 schema/迁移设计和全角色 cross-ID 校验；未知旧数据保持未知，现有称号、位置锁和实例号保留。
- C# SkillSeal.cs blob df1c84f9707291aea83eb0bd67a2a56179f93fd9 TransferEquipmentRecords 原样迁移 unsealed/durability/equipment_craft/change_ability，实际旧裸slot仅在无bag占用、存在真实worn、无canonical记录时才迁移；SkillSwitchCN.Move 另处理引用。未来真实动作须完整保留实际记录和引用/锁，缺字段不得当 fresh/零属性；本模块未实现这些行为。
- 3项实际待验回归：从已合原版职业技能+starter plan遍历77 canonical组合（light两组使用真实初始技能计划，不自造证明），逐项实际模板/槽/本地ID/耐久/已知空携带和称号；不同职业即使模板相同也不能用其证明交叉校验；私有损坏样例覆盖重复ID/槽、未知位置/模板、数量、耐久、锁、越界/过大counter、非canonical ID。纯固定六条路径不存在实际可达到的大数overflow，仍检查整数转换/递增，拒绝伪造next。无真实角色/物品创建、存储/网络、用户数据。当前仅保存源码，待统一真实CI。
