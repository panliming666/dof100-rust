# 独立原版固定名称角色成长 MySQL 合约（schema8）

本模块仅面向明确授权的合成角色、一次性隔离 MySQL 8.4 Unix socket。旧 schema5/6/7、NRB1/NPB1/NPL1 与旧角色仓储均保持原义；不导入用户数据，不连接客户端，不部署服务。新 schema8 只使用独立数据库/用户 `dof100_rust_pinned_progress_test`、固定名称规则 profile、单一 realm mode4。一个原生角色行持有不可变 NPB1 初始证据及唯一可变 NPL2。外层 owner/realm/name/slot/role revision 一致性与完整 payload 均重验，不将内嵌历史编码当独立权威。

实际出生、教程与固定升级依次独立提交：realm→owner→角色行，完整原始关系、账号只读 Cera 与各版本核验。SQL 签发教程会话，可信主机以实际原版 route/loaded/boss 规则观察；教程成功回执仅在真正 COMMIT 后签发。固定 Lv1→2 只能消费同一实例、同一会话 token 与真实已提交教程回执，重验当前真实 NPL2 及 realm/owner 更新版本。原版固定目标 1000 EXP；无任意 EXP API、无学技能操作、无 GM、无自动奖励或返回网络包。原始出生 Lv1/EXP0 仍在 NPB1；当前 NPL2 Lv2/EXP1000、自然 SP30、已付 SP0，合法原版初始技能保持，教程 flag和 asset revision 独立。角色和 realm CAS 各影响恰一行，事务内完整回读成功后才提交。SQL 结果不确定时不自动重试；失败不签发回执。仓储重启后只能读真实已提交状态，不能凭历史教程回执再次发 XP。

测试入口（待实际联合 CI 执行，本文不预称通过）：

- 独立 fixture: `adapters/mysql/tests/fixture_pinned_native_progression_v8.sql`。由 CI 以隔离管理员 socket 初始建表和授予最小 SELECT/必要列 UPDATE/INSERT。运行用户无 schema/钱包修改权。
- `mysql_pinned_native_progression_contract`：同一个合法 CJK job9/branch0 从真实出生到教程、固定 Lv2 和合法 starter move；非 BMP job10 同样固定升级；同一实际回执两独立连接竞态仅一次成功；owner5 真实 trigger 在角色更新之后拒绝 realm 更新并回滚；错 owner/profile/会话/repo、重复、钱包和 ID 等检查。
- `mysql_pinned_native_progression_restart`：必须真正 mysqld 停止/重启同一一次性 fixture 后执行，复查同一姓名、持久 SP/EXP/教程/资产与 immutable birth、被拒记录和独立钱包。
- 环境仅当前测试 socket/password/marker（`DOF100_MYSQL_TEST_SOCKET_DIR`、`DOF100_MYSQL_TEST_PASSWORD`、`DOF100_MYSQL_TEST_MARKER`）。标志 `MYSQL84_V8_PINNED_NATIVE_PROGRESSION_CONTRACT_PASS`、`MYSQL84_V8_PINNED_NATIVE_PROGRESSION_RESTART_PASS` 仅在实际测试全部成功后打印。

不代表原版真实客户端、任意 EXP/技能变化、实际部署、迁移或 C5/C29 网络已经实现。
