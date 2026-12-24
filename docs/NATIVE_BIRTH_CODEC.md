# NRB1 独立原版已提交新角色编码

专用纯 birth-only codec，和当前合成角色 Snapshot V1–5 完全独立。输入只能是实际 MemoryNativeBirthRepository 成功提交后的 revision0 NativeCommittedRoleRecord，原始教程未完成与唯一 live 原始任务账本空。不能把未提交候选编码成已提交角色，不支持真实用户数据、网络、旧档导入或任意恢复。解码返回 ValidatedNativeBirthPayload（结构及事实已核，未认证/未提交），外部存储未来必须单独验证 row scope 和事务；不返回 NativeCommittedRoleRecord。

格式 magic NRB1、u16 version1、固定非零 rules generation u64、realm/owner/roleID/revision u64、slot u8、原始 ASCII name 及精确 comparison key 各自 u8 长度+原始 bytes、canonical job/grow 两字节，然后 created UTC i64。后续完整实际 profile（level/stage/cumulative-exp/natural-SP/TP/spSpent/gold/location/fatigue/date/tutorial/扩展 stage/仓库容量），按原顺序技能 count+id/rank/slot；六件实例 count、nextInstance、每件local ID/模板ID/内槽/actor槽/quantity/current dur/稀有度/等级/repair grade/sale/repair/max dur/weapon rule/attribute/no-lock；显式 carried装备/material/title/位置锁/bag/avatar/原始 accepted/completed 空字段，结尾 CRC32。Little endian数值；类型、ID、版本、范围来自严格现存领域规则。原版账号 Cera 属账户权威；不编码账户钱包或可变镜像。CRC 检测意外损坏，不证明来源或认证。

最大 64KiB，解码先校验长度、CRC、magic/版本/rules generation、revision0 与外部完整 expected identity（realm/owner/id/slot/名字含精确 key/规范化职业），再从 header 中唯一 creation timestamp 按实际固定原始规则独立重建全部 profile 与实例；只接受完整 canonical bytes 精确逐字匹配，不读取/分配外部 count 所声明的任意量，不忽略尾部、不修补、不接受未知 enum/tag/属性、不同顺序或部分字段。真实 data 全量持久字节被逐项验证，而非存种子然后不经对照生成。No decoder can reconstruct a live role or move existing legacy state. 后续已成长角色需独立版本及真实模型，当前不编码；实际教程推进后 revision>0 亦不可编码。

原版事实来源及真实已通过前置见 NATIVE_FRESH_ROLE_PROFILE、NATIVE_BIRTH_CANDIDATE、MEMORY_NATIVE_BIRTH。同一账号0与最大真实合成 Cera 产出相同角色 payload，钱包不属于角色字段。

专项：实际77规范职业和2个别名 Memory提交→NRB1→校验数据、完整scope/rules/revision、截断/CRC/超长/尾随、重算CRC后逐字节篡改全部确定性 body、非法created、ASCII原名及大小写key、真实钱包与旧V1–5隔离；实际联合CI待执行。未来MySQL schema/adapter另行实现，目前无数据库操作。

## 独立 SQL 出生事务准备入口

`prepare_uncommitted` 仅把 sealed candidate 编成待写 NRB1 字节，不能构造已提交角色；只有实际仓储锁内重新验证账户/名册/候选并真实提交后才可返回事务回执。既有 `encode` 仍只接受真实 Memory 已提交 revision0 且 live tutorial_finished=false，实际教程完成后的角色明确拒绝。账户点券仍不在 payload 内。
