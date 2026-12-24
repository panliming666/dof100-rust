# 原版阵营任务可信状态 V5（阶段 A，待验证）

固定 C#57de1c829bbfd0afaaf9f5be7b69d5b619ecd869 的 CharStore.FactionChoices.cs f98ce0b0：原3868/3869、answer+ready及legacy同答权限；本仓原已验证 native_faction_question.rs 9b5d4ac0。此阶段只建立可选、明确初始化的原版角色任务状态及纯候选，不从合成 QuestJournal 或默认角色属性推断原版。完整可信原accepted/completed列表保存原顺序，单列表不允许重复/零/>29999（原N342索引边界），允许旧accepted/completed跨表重复以保留原状态；原job限定0–15，grow原字节不臆测改造，prior choice限定3870–3874；两答案严格校验合法编号，历史无答案与独立ready保留原值。状态绑定实际账号角色。原答题纯规划可返回同时记录answer+ready的**脱离存档候选**；同答重放无候选、改答拒绝，不自动完成、改变职业或发奖。阶段 A generic checked_replacement 禁止已有Some被删或任意改写；明确初始化/恢复及普通资产保存仍可用。阶段 B 才审查原子写答案、实际CAS及隔离测试。

快照保持原 V4 前缀、CRC及原字段不变；角色无此状态时编码继续逐字输出V4，V1–4读取None，不扫描、不迁移任何旧数据。仅显式Some编码V5，尾部按固定LE布局：presence tag1、job u8、grow u8、accepted/completed 各u32 count+u16 IDs、choice tag+可选u16、两组 answer tag+可选u8+ready bool，头部账号角色为真实身份。V5无state tag0无效（应当用V4），限制计数/ID/重复、严格tag/boolean/choice/answer/截断/CRC/trailing，不写MySQL schema、不使用真实库、网络或客户端。MySQL现有整blob由后续统一仓储回归判断，不声称已经测试。

专项：domain native_faction_state 四个具名；storage native_faction_snapshot 五个具名（Unix包含真实SnapshotFile重开），额外既有codec全部测试保留，仅未知version5改为6。固定原V4字节fixture根据原fc349d2确定字段生成，用真实codec断言当前None输出逐字相同；另V1–4读兼容、V5前缀/回读、畸形和普通资产CAS防擦除。初稿尚未实际fmt/编译/测试；等待统一CI。
