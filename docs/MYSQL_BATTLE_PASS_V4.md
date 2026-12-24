# 普通战令独立 MySQL v4 合成事务（待实际CI）

Rust 4eb038f 已合原版普通任务XP阶段1，严格 DBP1 snapshot 和共享纯 prepare_locked 已通过核心回归。本阶段只新增专门 fresh marker4 试验世界：角色 + 战令账号表。**不是 v3 超集，不升级 v1–3，不复制或迁移旧角色/账号、不创建真实账号、不接原客户端。** 旧 schema 仍严格原入口，v4的账号金库入口拒绝；角色V4编解码、依赖及锁文件不变。

持有专用随机标记、Unix socket、原verify_session_scope/local_infile=OFF/skip_networking约束及专用角色/战令最小SQL权限。战令 SELECT PK FOR UPDATE→角色PK FOR UPDATE，SQL owner/revision 与 DBP1 双代数+CRC核查，严限39/392字节。共用纯候选；两边预编码回读确认，变更账号与角色各UPDATE恰一行、同一COMMIT；合法无变化两边零UPDATE；既有 write() 真实提交失败未知即丢连接，不重试，rollback未确定不冒称成功。没有战令运行时INSERT/auto-provision、购买/激活/道具级奖励/泛化事实。

## 第九独立实际测试数据库 (管理员仅在全新专用合成服务器运行)

使用 `tests/fixture_v4.sql`，随机标记与随机密码，仅新库、不能IF NOT EXISTS升级。随后管理员单独执行以下命令 stdout 生成的固定合成 INSERT（真实codec逐行encode/decode，故意损坏行仅测试断言；无网络/连接/外部数据读取）：

`cargo run --manifest-path adapters/mysql/Cargo.toml --example battle_pass_fixture_seed --locked --offline`

将 stdout 管道送入**该独立fixture管理员** Unix socket SQL 客户端。运行时专用用户仅SELECT/UPDATE战令表。实际角色更新拒绝 trigger 15900 验第二UPDATE失败原子回滚；同一角色合法无变化成功，证明未发角色UPDATE。

- 现有v1/v2/v3世界分别执行 `mysql84_v1_rejects_battle_pass_v4`、`mysql84_v2_rejects_battle_pass_v4`、`mysql84_v3_rejects_battle_pass_v4`，对应3个 `MYSQL84_V{1,2,3}_BATTLE_PASS_V4_GUARD_PASS`。
- v4 fresh 运行 `mysql84_v4_battle_pass_contract`，`MYSQL84_V4_BATTLE_PASS_PASS`。
- 实际停止并启动同一独立数据目录后，仅运行 `mysql84_v4_battle_pass_restart_persistence`，`MYSQL84_V4_BATTLE_PASS_RESTART_PASS`。
- 普通 adapter 单元及核心回归保留共享未知提交不重试合同（不是主动制造真实服务器COMMIT断线）。

以上测试目前尚待实际CI，未声称真实客户端授权、原版完整战令或生产库就绪。
