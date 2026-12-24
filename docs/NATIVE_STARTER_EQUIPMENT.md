# 原版 Lv1 创建角色初始穿戴纯计划（77 个合法职业组合）

固定授权 C# 原版证据 `52fbb902e8e284d7b50229f48349ddcd7e29ef99`；装备代理再核实较新 `928d7ed` 的相关资源 blob 未变。只提取明确技术数值，不搬运客户端资源。

- CharStore.CreationEquipment.Pvf.cs blob 45b9727e8ea7f2afdbcab1c84364fdfafa5c66fb 明确63组；CharStore.cs blob a18d884c9a224753b3c6bc0590763603508033bf L650–735，NewState、StarterWeaponForJob、StarterEquipmentForJob 和 ActorSlotForEquipSlot，明确14个普通未选branch0 fallback，9/10为显式branch0。共77 canonical 组合，只有这些组合可用，未知职业/分支不会落入原代码的宽松default；CharStore.Branch.cs blob 1ee7c34bd017954ea3dd9687c9c6732c535151fe 说明9/10原始low1归一0，纯计划只接受归一后的canonical，不解释原始创建包或觉醒高位。
- 原生成tuple顺序为武器/肩/衣/裤/腰/鞋，但实际内部槽顺序11/12/13/14/15/16中14是腰、15是裤；actor映射依次12/15/14/18/16/17。独立全量测试明确对照原始462件行的模板及槽，避免裤腰互换。
- wear-sale.json.gz 已CRC/长度确认 blob 92734eb0c0187bc4fc62ca05dbca5252f5edd2ae，61唯一模板的实际内槽和售价；equipment-meta.json.gz blob 232d3b002d535c121039b42a251a81a2069b78b1，61均稀有度0/最低等级1，最大耐久与实测 repair JSON blob e6ef26aedf248f5636f71d56974bfbac132f304e 一致，修理价格与grade1及耐久18..60逐模板保存。WeaponRules.Pvf.cs blob 88fa59599e4811a78845aeb4d786e9b07d94c592，36武器每项唯一对应职业mask，最低等级覆盖字段均0，只有401040091 lightflag1；WeaponRules.cs blob 86e7ce4d8138a321796f3210189e37fcbe269142 明确job0/9技能33、job11技能95条件。实际初始技能源 initial-job-skills.json blob ed772037e0d71df76f68483c576096b0c4b3df98 的男鬼剑0/1含33 rank1、女鬼剑11/4含95 rank1。计划这两组须独立同一canonical职业/分支、已证实际初始rank1技能，不从武器倒推技能，不自动发技能。其它组不附加该证明。
- 原NewState直接创建六穿戴tuple，空inventory，无显式装备附加/耐久属性记录；Packets.cs blob 95d9ca89daff35a5d07bf647985a7ee5d35be17d L11286 ApplyDurability153 缺少耐久记录时明确以RepairCatalog上限计算。因此纯新建计划标记 fresh 无显式记录和当前耐久=实际最大值；这不是允许删除或推断已有角色、未知旧状态的装备属性。没有生成任何实例ID或实际穿戴/背包写入，现有独立称号状态不复用为六装备槽。
- 纯模块要求真实canonical职业/分支与等级1，返回六条有元数据的穿戴计划。尚未接角色创建、技能/经验完整存档、六实例的真实持久化、装备修理、普通换装C19、实际原版客户端或网络，未引入schema、受保护资产或真实玩家数据。4项专项覆盖全部77组和61模板/36武器、未知组合及等级拒绝、light技能证据正反例；先保存源码，待统一CI实际验证。
