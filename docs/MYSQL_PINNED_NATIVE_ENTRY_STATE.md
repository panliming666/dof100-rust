# schema11 原版选角当前状态权威（仅合成只读前置）

独立一次性 MySQL8.4 Unix socket DB/user `dof100_rust_pinned_entry_test`，schema11/mode7/realm11001。沿用既有同一个私有角色仓储及原 NPL3 role payload/revision 和实际 SQL 角色事务，不复制 CharacterRepository、不迁移 schema9/10、无真实账户。显式 fresh schema11 保留 schema10 真实共享文档初始化/读/CAS 约束。

同一物理角色行新增 `entry_revision` 和严格内部 NER1 canonical bytes：realm/owner/id、实际出生 timestamp、版本、**当前**疲劳日/限额/余额、显式当前二号通知集合，以及 CRC32。当前闭合 scope 仅允许真正新生初始状态及 entry revision0，任何未经真实受支持变更的非零状态拒绝；出生材料只能在真正 C5 插入时构造，之后从数据库当前字段读取再核验（不会用出生值补缺失、损坏或旧状态）。实际原 C5 插入 NPL3 和 NER1 同一事务，真正完整回读/COMMIT 后才回执。熟悉的原角色事务只修改自己的 NPL3 字段，保持同一行 entry payload，仍依赖同一个 realm 锁/world 版本、全量回读校验。

同一物理账号行新增 `entry_flags_revision` 和 NEA1 canonical identity-bound bytes，真正 fresh fixture 显式 provision 当前账号教程 flags[] rev0、明确已知 RoomControl 缺失/零额度；不由角色 tutorial_finished 推断，不对旧账号自动生成。realm 的实际持久政策明确指定闭合 synthetic 已知启动器缺失 Legacy(2,false)，并结合实际账号 RoomControl 证据，拒绝未知/不支持状态。无 runtime 修改 entry、账号 flags、perk 的权限或通用 setter。

## 原始行为依据

C# 原版 CharStore.NewState a18d884，DailyFatigue a5b1a438 日界中国06:00。原版 SoloPerks 08865620 文件确实缺失时 Legacy(2,false)，GmPanelRates.Perks 6c4f0c6 只在实际额外 RoomControl/diamond ledger 情况改变疲劳；既有真实无额度条件不改当前余额。原版 N426 role notices 0..254，N715 独立 account flags <16，不等同普通角色教程。
实际 C# 原版 MySQL oracle run51716557836 job159872911173：40断言，job9+10每117实际帧，C4 230B、Legacy type128/maxU32、当前156，N426/N715各1字节（实际空状态）；ACK 前当前值和 SelectBurst 后 N36 刷新分别处理。实际教程 oracle job159872911429 74断言；16敌人分别78 EXP，总1248，C475仅补到原版阈值若不足，非固定发1000。Rust旧有受限固定Lv2服务不是该完整逐怪 EXP oracle 的替代。

## 真实准入与验证

Entry11 仍使用已有可信主机签发列表。实际一个 realm/owner 锁，批量读取并验证当前 NPL3、每角色 NER1、每账号 NEA1、明示 Legacy 政策及当前共享文档。实际待选角凭证比较全量角色和各分量版本/account/world/doc，当前显示索引解析。 `observe_selection_entry_phase` 复用真实只读准入，可信主机 UTC 只供纯日刷新计划，公开实际 pre-ACK 数据和 hypothetical post-refresh 数据；**不提交日刷新、不发成功 ACK、不标记 Selected/online/Town，不实现实际登录或网络**。即使纯计划因未来日期发生变化，底层实际 当前日/版本仍不变。真正 post-ACK/active Town 流程与逐怪 EXP 尚需另行实现。

真实测试（待联合实际 CI，不预称通过）：

- fixture `adapters/mysql/tests/fixture_pinned_native_entry_v11.sql`，独立初始化、最小权限，与旧 fixture 无共享。管理员负例未知政策、损坏账号 payload、非零不支持 flags revision、未知 RoomControl marker；主 realm 的真实 C5 INSERT 后 realm CAS 失败触发器和实际损坏角色 entry bytes 触发后完整回读拒绝，均回滚不烧 ID。
- `adapters/mysql/tests/pinned_native_entry_state.rs`：`mysql_pinned_native_entry_state_contract` 实际 CJK job9/非BMP job10 原 C5、当前同日156/原版 Legacy/空实际 flags及通知、未来日纯计划不写，真实同一角色现有受限教程/Lv2/skill/move 保留当前 entry 状态，文档/角色更新使旧凭证拒绝，真实同账号再创角、两次错误事务回滚。
- `mysql_pinned_native_entry_state_restart` 同一实际 mysqld fixture 停止重启，回读同角色、真实 entry/账号/文档及钱包，重新发行准入而非恢复旧凭证。
- 标志 `MYSQL84_V11_PINNED_NATIVE_ENTRY_STATE_CONTRACT_PASS` / `MYSQL84_V11_PINNED_NATIVE_ENTRY_STATE_RESTART_PASS`；标准一次性 `DOF100_MYSQL_TEST_SOCKET_DIR/PASSWORD/MARKER` 环境。旧 schema9/10 同时回归。
