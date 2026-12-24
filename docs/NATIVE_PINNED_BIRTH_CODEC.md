# NPB1 固定名称兼容配置的独立出生编码

独立于 ASCII NRB1 和旧角色 Snapshot V1–5 的内部 birth-only payload，**不是原始客户端数据包或真实角色恢复接口**。只接受已验证固定 NNC1 .NET10.0.16 Linux x64 ICU78.2 名称 profile ID，完整字符串和 SHA256 从不可变 profile 验证，不根据平台或数据库 collation 猜测，也不把其他profile/UTF8/ASCII角色自动转入此模式。

NPB1 magic、u16 version1、非零 rules generation u64、profile ID 长度+完整字符串与 binary 32-byte profile hash、realm/owner/role id/revision u64、slot、原 GB18030 raw name bytes、精确 decoded UTF8 spelling、ordinal ignore case key（每个 Unicode scalar class representative固定LE u32）、canonical career。名字长度由原已验证 pinned profile 保证，header由外部完整预期identity重算，不分配外部声明任意长度。两种独立 namespace 的相同原始出生属性 body 复用真实 NRB1 已验证 field serializer（迁出原函数体并逐行对照无变化），完整记录 time/XP/level/SP/TP/location/fatigue/day/initial skill order/6件完整 local实例/元数据/位置/耐久/属性/next号/明确原始空数组与live raw任务，结尾CRC；不保存Cera/账号余额。CRC仅检损坏，不提供认证。

`encode` 只接受 pinned Memory 已真正提交、revision0、live tutorial false、live raw quests空、live starter scope/ID/位置/耐久/属性与同一 profile+items 完全等于 fresh state 的角色。旧 immutable birth profile 不能掩盖真实live修改。`prepare_uncommitted` 对 sealed pinned 候选只准备待写bytes，并不证明版本仍当前、真实提交或账户钱包；未来事务必须在实际锁中重新验证。解码只返回 ValidatedNativePinnedBirthPayload（无committed role或 receipt 转换），校验 profile/identity/revision/generation/CRC/64KiB/原始字段完整字节/尾随；即使重算CRC，不符canonical raw/key/spelling/body仍拒，且拒绝ASCII NRB1 magic。两种格式无迁移或自动互认。

专项：实际pinned Memory出生77规范职业+两个别名，真实CJK/非BMP与大小写等价但拼写区别，准确profile/hash/原始字节，外部scope/profile/version不一致，过时候选不能实际提交，任意截断/checksum/body变更及重新CRC篡改姓名/比较key/角色状态，ASCII NRB1双向拒绝且共享实际原始 body字节一致、钱包0/最大值不进payload。当前pinned live修改事务尚未合入本基线，encode已有revision/tutorial/live starter严格拒绝，实际教程后拒绝专项待相关功能合入；实际CI尚待执行。无SQL/schema/旧档/真实账号。
