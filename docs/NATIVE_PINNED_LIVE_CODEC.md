# NPL1 固定名称角色的受限当前态内部编码

独立 magic NPL1、version1、rules generation，与 NPB1 birth-only、ASCII NRB1及旧V1–5分离。只支持当前已实际实现的 sealed pinned Memory 角色：固定名称 profile + 原始出生身份/完整属性/技能/初始实例历史、真实教程完成标志、六件原装的现时携带/穿戴位置与其独立asset revision、role revision、唯一 live raw quests空。没有XP升级、掉落、修理、其他装备属性、锁变化、任务推进或真实客户端/线上账户；未来新增可变状态必须另行证实/扩展，不静默丢弃。当前不参与任何 SQL、迁移、客户端或生产状态恢复。

编码从实际 NativePinnedCommittedRoleRecord 读取，验证并通过 crate-private NPB1 helper 生成不可变出生历史，**不改变NPB1已提交角色必须revision0/实际教程false的对外限制**。内嵌完整NPB1（原始GB18030/profile hash/key/immutable birth）而不是只存seed。NPL1再明确记录外部role revision、asset owner/id/revision、next local instance、tutorial bool、六条有序live position/ID/template/qty/durability/attributes/lock及显式empty位置锁/原始accepted/completed counts，全LE以及CRC32；outer size≤128KiB，内嵌NPB1≤64KiB。解码外部完整pinned identity/profile/role revision严格比对，任何超界/未知tag/尾随/错误字段拒绝，CRC仅检损坏不证明真实性。返回ValidatedNativePinnedLivePayload只读表示，不是实际角色/真实提交/还原仓储。

已证原生闭合状态规则（a98d1cc memory_native_pinned_starter_move.rs 6d3aaa56，native_starter_move.rs 4bbafeb6，真实pinned教程唯一完成事务）：每次成功 starter Worn↔Bag move 同时加1 asset rev及role rev；教程一次只加1 role rev。因此严格 checked_add(role_rev = asset_rev + bool(tutorial))。六件ID/template/qty/current durability/attrs/锁/next与原出生一致，只可各自原内穿戴槽或合法唯一bag3–40。令k=当前bag件数，则可达 iff asset_rev≥k且(asset_rev−k)为偶数；额外为可行的两步往返循环。不是从现状态猜测历史：只取此偶数剩余作为内部revision witness，使用现有typed from_birth并真实apply至多6个单件目标bag位置，验证全部当前值、scope、next实例及非法重复位。编码实际记录时再与真实live starter全值比较，包括私有profile/空锁等；即使位置恢复初始，新的asset/role revision仍完整保留。不会回放无限次或把假历史/状态当真实回执；未来仓储须另外验证实际物理行、版本和事务。

专项4项：真实CJK/非BMP Memory birth→教程完成→starter move→穿回，role/asset revision区别及老NPB1拒；全部77规范职业真实Memory两件不同位置移动与返回；重算CRC篡改scope、asset/role错版、奇偶/下溢/overflow、真实item字段/非法位/重复bag；截断/损坏/错误profile/老格式互斥。实际联合CI待执行。无实际 SQL、用户账户或旧状态写入。
