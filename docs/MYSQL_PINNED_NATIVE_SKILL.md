# 固定名称原版角色普通技能179事务（合成 schema9）

独立一次性 MySQL8.4 Unix socket，数据库/用户 `dof100_rust_pinned_skill_test`，schema9 / name_mode5 / 独立 realm9001；仅合成角色。保持旧 schema5–8、NRB1/NPB1/NPL1/NPL2 与旧 CharacterRepository 独立，不迁移历史或者用户存档。每角色行只有不可变 NPB1 出生及唯一 NPL3 当前状态，完整 scope/name/profile/owner/role revision/资产及技能证据由已验证 codec 检查。role/world 验证事务采用现有原版合成准入和真实事务路径。

真实出生→普通教程→原版固定 Lv2(1000 EXP/30 SP) 已提交后，同一 repo/session/token 两份私有已提交回执、实际锁定当前全量角色/账户/世界证据才能签发一次原版返回计划（38/0/1677/222/5）。这是规划，**不是已到 Town 的证明**；独立可信合成主机观察必须显式给 realm/profile/owner/id/当前 role revision 和原版坐标，选择及提交时分别核验。当前 anchor 只在实际已知 COMMIT 后更新；无网络、实际客户端、真实登录或 restart 恢复会话。重启只读实际持久后的完整状态。

原版唯一已核技能179：普通 job9/10 的初始 floor0，学习1 rank 消耗10 SP、分配原始首个空闲被动栏位，退点返10 SP、移除非初始技能。保留已有自由技能及其它所有状态。SQL 同一 realm→owner→role 锁顺序、当前角色整值/字节重验、可信 Town 和私有 anchor 检查、纯精确 NPL3 变更计划及重验，role/world CAS各影响恰一行，事务内回读成功才 COMMIT。失败不发回执，未知 commit 不重试，不更新 anchor；旧选择和旧技能请求不可重放。无任意技能/GM/付费/协议 ACK。

真实测试（待联合实际 CI，不预称已通过）：

- fixture: `adapters/mysql/tests/fixture_pinned_native_skill_v9.sql`，隔离初始化管理员设置标记、最小权限，运行账户无钱包及 DDL 写权限。
- `mysql_pinned_native_skill_contract`：CJK job9 原生同一角色出生、教程、升级、计划返回、独立 Town 证据、实际学习1；过期选择/请求、错场景/owner/profile/repo/token、其它技能拒绝。非BMP job10 独立角色学习后新合法选择退款。owner5 真实角色更新后的触发器拒绝 realm 更新，实际回滚技能及版本。账号钱包、角色身份、物品、历史状态变化受限；下一角色 ID 不消耗。
- `mysql_pinned_native_skill_restart`：真实 mysqld 停止后重启同一 socket fixture，核同一角色和姓名、已学 rank/SP/栏位、退款后状态、回滚角色、其余数据；不伪造重启后学习授权。
- 环境仅当前合成 socket/password/marker：`DOF100_MYSQL_TEST_SOCKET_DIR`、`DOF100_MYSQL_TEST_PASSWORD`、`DOF100_MYSQL_TEST_MARKER`。完成全测试时分别打印 `MYSQL84_V9_PINNED_NATIVE_SKILL_CONTRACT_PASS`、`MYSQL84_V9_PINNED_NATIVE_SKILL_RESTART_PASS`。
