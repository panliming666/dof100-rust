# NTW1 原版教程后单件初装移动（纯候选）

固定原始 C# 证据：

- 建角六件表 `100CN/发行对照/建角六件.tsv` blob a13c102856cf8566c9a9c3bd40af8cd09069e5e2，job9/branch0 肩甲400180181、internal12、初始耐久32。对应原 `CharStore.CreationEquipment.Pvf.cs`45b9727e。
- 原 C19 真 MySQL 初装测试 `tests/NativeStarterWearMySqlRegression/Program.cs`680c23de（不同职业，共用原穿脱处理）验证从正确 actor slot 脱下到首空主包9及实例、耐久和锁不变；Rust原 `NativeStarterMoveState` 和 NPL1/NPL3 已有实际同源移动合同。
- 原 job9 真教程结束 oracle 已验证 Lv2/XP1248、Town38/0、空任务/背包。NTW1只接受现有 NPT1 历史 terminal rev24、完整教程 ledger rev23、job9 canonical branch0、初装状态原样、可信独立选角已回城/ready/no active run，entry revision0；不把描述字段当客户端身份认证。

编码仅保存原 NPT1 不可变历史凭证及精确单次移动事件，派生唯一当前 starter state，绝无第二套当前装备/账号材料账本。移动后唯一变更为肩甲原实例位置 actor15→主包首空9，原已知耐久32、数量1、实例ID及其他五件、历史XP/技能/任务均不变；角色版本25与移动状态版本1不同。NTW1独立 magic、generation/role revision、边界长度、CRC32、精确还原/重编码验证，CRC不是签名或实际权限。真实后续持久化须当前身份/连接/角色/entry/account/world revision，同一原锁原子CAS，回执只能在真实commit后发布。

当前仅纯候选，不替换或修改 NPT1/NPQ1/NPQ2、当前schema15/真实服务器、不推进任务或写玩家，不发晶块/灵魂、无C26/删除装备；后续需能完整承接真实原角色状态和任务流程的新权威版本，而非绕过已有原规则。实际 job9 C19→C26可拆条件仍需单独原版实证。

`cargo test -p dof100-storage --test native_pinned_job9_town_move_codec`（独立合成出生/真实原教程轨迹同源纯测试，不是原客户端或MySQL新移动）。 
