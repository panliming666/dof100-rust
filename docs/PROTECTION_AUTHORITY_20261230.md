# 四保护编辑的正池与旧缓存权威

固定 C# `fd72e69992bcdf9cf46257469944832420df8a28`，本候选从 Rust `646c80a80` 与独立只读名字显示切片组成。原保护 Source15、HTTP/C4 117 帧、既有锁恢复及普通 C19 专项均保留；新增 Source10 不重写原夹具，也不替换为零池或短名字。

源 `BagProtectionAndRewards.cs:61 PlanProtection`、`:86 SetProtection`、`:124 HandleBagProtectionAsync`：已有规范键和缺失清除直接返回原行，不访问持久 CAS；真实更改走 `CommitCharacterState`，随后 `ApplyTicketRow` 在 ACK 前采用当前角色，保留其它角色的旧缓存。源端使用原账户/角色创建、原正池事务、真实 HTTP/C8/C4、原 C19 卸装、原完整 Dispatch。固定池计数 3033×23；同值旧 revision 通过原 +1/-1 事务形成，外部兄弟/当前角色变更也使用原提交。没有补造权限、等级、会话 marker 或隐藏令牌。

10 个场景覆盖：正池装备保护保存、兄弟角色外部变更后的当前位置保护保存、同值但池 revision 已旧的无操作、真实编辑拒绝、缺失清除无操作、真实 C7/C4 刷新后清除、当前角色 raw stale 拒绝、raw stale 的已有/缺失无操作、重选后新建保护。Source 实际 4 次保存、2 次拒绝、4 次无操作。4 个无操作在本轮自建隔离库临时移开 world 表时仍成功，复原后比对全部持久物理状态和缓存权威，证明它们没有查询/刷新该隐藏账本。

SQL 精确对比每步原 Selected 原串、完整物理角色/世界/文档、当前/兄弟 RequestedRoster 原串及隐藏 revision。TCP 使用真实认证连接、两次卸装、四种编辑和真实 C7/C4，完整比较每条编辑回应并以真实 C637 屏障收敛后缀；各步物理状态也精确对照。新增 TCP 不将其丢弃的登录前置帧计作新的完整 C4 比对证据。

新增宿主真实差异：保护 publication 返回 Source 正池逻辑 Selected，而已有通用城镇休息后缀严格要求宿主物理 Selected。原执行已保存并发出回应后，后缀会 RevisionConflict 并关闭连接。仅 game 四保护桥改为：保存采用 prepared.character 物理行；无保存时，只有原 Selected 逐字属于原可信 snapshot 的物理行才保持它。Source logical After 继续供既有 publication 的 RequestedRoster、accepted 与回应使用。即使发送失败，也先恢复宿主物理表示再传播原错误。没有改 town_rest guard、core Publication、隐藏令牌或原 CAS，也没有读取新 SQL 来洗掉旧缓存。

实际结果：原 Source10/4 saves/2 denied/4 offline-noop；Native SQL10 与真实 TCP10 全过，`ResourcesCleaned=true`。受影响 `--lib --test protection_authority --test protection_authority_tcp --test protection_category_boundary --test stored_name` 严格 Clippy 全过。全 targets 旧测试的独立 lint 不计本功能通过，也没有为此放宽检查或修改其它模块。

重放入口 `tools/local-parity/protection-authority-native.ps1` 默认 Plan。Execute 使用 SourceFixture+SHA256、IncludeTcp、LoginProof+SHA256、隔离 MySQL 管理配置和独立 target。原 Source10 SHA256：`f8828c657a0b0f08258090f2322fee8c49fa425c2e49fc74de98e15cb4d8ea5c`；同目录登录凭证摘要 `05c86abc54948db4957d7b7db6b7ef183a771449a7c5585c14fbe74be5fe2963`。登录凭证仅留私有目录，未提交。本块使用精确目标 `actual_fd72_protection_authority_sql`、`actual_fd72_protection_authority_tcp`；保留原 Source 导出入口 `tools/local-parity/protection-authority-source.ps1`，使用固定原程序集可避免重复构建 FreshRoot。

未知类别明确为剩余范围：纯原源 4 个模型调用证明 item31 的源类别为 65..120，源支持当前位置锁新建/重复和清除，装备锁拒绝。Native 新建/重复仍明确返回 Unmapped，实现不冒充原 Fail20；不增加其生产类别映射或资格。清除不依赖类别。独立 `tools/csharp-protection-category-oracle` 与精确测试 `actual_fd72_protection_unimplemented_category_boundary` 的 4 个结果均已实际对照，仅为显式边界记录，不作为该物品保护端到端支持。Source4 SHA256 `41c662e93630e60d62403ec3102db14c37757c6ac9e138e9d08489853c0db813`；可选 CategoryFixture+SHA256 供 Native runner 复验。其余未审计 CategoryRange 前置、Mod 覆盖和全部旧档形状继续独立推进；此记录不宣布整个保护卡完成。
