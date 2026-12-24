# 原生新建装备穿脱（窄领域计划）

从已验证的新建职业 profile 和六件 birth ledger 构建一份独立的合成选角状态。入口只接受可信 host 已选定角色 owner/id、本地 revision 与实际本地实例身份，不解析 C19。支持六件已证原职业初始装备的一件脱至空格或穿回自身空穿戴位；状态始终保留相同 instance ID、数量1、属性来源、实际耐久和 next=7。没有通用资产恢复或创建接口。 

原证据 C# dev 23b92a1：
* GameServer.cs blob fb9a1000aa120d3a96779eb9129c1edc900e3076 的 MoveEquipmentItemspace：两位置交换、自动目的位置、原始模板/槽位预期要求。
* CharStore.SkillSeal.cs df1c84f9707291aea83eb0bd67a2a56179f93fd9 的 FreeEquipmentSlot 与 CommitEquipmentMove：自动首个空且未锁9..40；明确格3..40（新角色额外格0），两侧锁、完整资产移动。CharStore.Bag.cs b4ca7e527c8e0766fa1117c7499dab8945ea894f 的 AllowedBagPosition 支持装备快捷格3..8。
* WeaponRules.cs 86e7ce4d8138a321796f3210189e37fcbe269142，已合并 starter catalog 的真实模板、职能 mask、Lv1、原始技能等级；仅同 immutable fresh profile，不接受客户端宣称技能，光剑重穿仍校验实际初始技能。
* 根基于实际全绿的 fresh-gear/career/birth plan；I/O之外抽象本地 revision 非原版网络序号，无 C19 ACK。原始六个模板位置内11..16 对应 actor12/15/14/18/16/17。

故意未支持非空目的位置交换、额外装备、属性转移复杂记录、其他持有栏、扩容、旧状态、成长技能与战斗耐久写入。零耐久和锁仅模块内部构造明确的合成负例，验证移动不重置已知0耐久以及位置锁不部分写，不提供公共属性恢复/伪造能力。无 Character/schema/存档/数据库/客户端/实际账号。此状态机并非真实玩家资产或仓储事务；未来接入唯一角色级实例账本后再验证持久化及原版交互。
