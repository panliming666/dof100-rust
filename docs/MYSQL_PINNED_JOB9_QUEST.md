# Schema13：原版100CN职业9首次 C31 同角色事务

来源 C# actual run51739035423/job159945370163：首接 raw=[3145]、world25→26、
XP1248/金币0、其它角色标量及全部资产不变；重复有效接取 raw=[3145]、world26→26
无写入；4873前置未完成拒绝。该轮后续 Boss 结算断言未通过，故本阶段绝不实现
普通战斗、ready、交付、奖励、经验或装备发放。

独立新 fixture DB/user `dof100_rust_pinned_quest_test`、schema13/mode9，
明确 CN100（stage100/epoch0 不允许更早历史阶段或调级）。复用原 Stage12
同一个 private realm/owner/role SQL锁、实际 C5、真实教程逐怪事务和 NER1/NEA1。
新角色只有一个 live_payload：教程期间 NPT1，已实际验证完成的同角色首先 C31
变为 NPQ1，历史 NPT1 保留为不可变证据，不再是当前 XP 权威。原 NPT1、NPT2
只读返回观察和旧 schema9–12 均保持原语义，不自动迁移或共享可写 realm。

NPQ1 当前 closed job9 角色：roleRev25/questRev1，唯一 raw accepted [3145]、
completed空、not ready、当前XP1248、金币0、22技能/paid0、六件原资产；
内部格式严格历史绑定/当前字段/CRC32，拒绝其它状态/任意恢复。只接受真实
锁内同一 owner/profile/stage/world/角色版本、独立可信 fixture 当前选角观察，
复用已证明 C31 原始规则；不从原始 body 获得权限。首接 role/world CAS 后
全量读回、已知COMMIT才返回明确持久结果；原活动接受状态用新当前凭据重复接取
无写，旧凭据/其它角色/stage/未知状态拒绝。无 C31 ACK、实际登录、网络或部署。

同既有隔离 runner：初始化 `tests/fixture_pinned_job9_quest_v13.sql`，
使用专用 socket/password/marker 环境变量，执行
`--test pinned_native_job9_quest mysql_pinned_job9_quest_contract -- --ignored --exact --nocapture`，
实际同数据目录 mysqld 重启后 `mysql_pinned_job9_quest_restart` 同命令。
验收必须真实各1项 pass + MYSQL84_V13_PINNED_JOB9_QUEST_CONTRACT_PASS /
MYSQL84_V13_PINNED_JOB9_QUEST_RESTART_PASS，不接受0个过滤测试。
