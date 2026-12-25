# NTD1 原版分解后角色历史证据（纯编码）

真实原版源码/日志见 `NATIVE_PINNED_JOB9_STARTER_DISASSEMBLY.md`。仅从独立已验证 NTW1 + sealed 原C26角色/账户材料候选 + complete且2520/389双有效关闭证明准备；无实际事务、真实活动变更、登录权限或ACK。明确同 realm、100-stage、实际配置rev；真实事务仍需当前唯一账号角色 owner lease、role/entry/material/activity/world CAS和所有原条件的权威验证，不将历史数据与权限混用。

NTD1 固定72B header，LE: magic4、rules generation8、role revision26 u64、asset revision2 u64、NTW1 length u32、consumed local instance ID u64、item400180181 u32、bag cell9 u16、实际原roll 5–10 u8、reserved0 u8、账户材料前/后版本各u64（严格相邻）、历史已验证活动config revision u64；接唯一 canonical NTW1历史凭证及CRC32。原唯一肩甲消耗、当前剩5个真实完全相同实例，allocator保持、不复用已消耗ID；历史6件不可作为当前装备。两个固定原结算delta（3037×roll、10100115×1）由已确认源码唯一派生；账户realm/owner从同一个已验证原role继承，没有账户余额、玩家密码/授权令牌或第二当前资产视图。独立当前账号材料行可在之后合法变化，历史回执只证明编码结构，绝不用于重发/覆盖。CRC只是完整性检查，不是签名或不可篡改证明，结构合法的值仍须真实存储/原事务证据；prepare才从sealed candidate确认源结果。

后续真实角色仓储通用投影应以实际当前装备slice读5/6项，而非返回固定6件的历史类型。保留旧NPT/NTW/NTQ/NPQ/API/schema15（本次不接入任何实际数据库/真实角色/活动/账户修改），有完整后继任务/活动和真实owner authority后独立新schema或授权版本才可接入。无真实grant/ACK，不声明已完成实际材料获取。测试验证不同有效账户余额同scope/revision不影响相同角色证据bytes，说明完全不存余额镜像，而非可忽略事务内实际余额比较。

`cargo test -p dof100-storage --test native_pinned_job9_consumed_codec`。
