# 隔离 MySQL 16：原版新手肩装分解与账号材料原子提交

范围：CN100 job9/branch0，真实 C5 + 原版教程闭合（角色 revision24、Lv2/XP1248），原始 C19 仅肩装400180181由穿戴槽移动到空背包9（NTW1），随后原 C36 40/1 与NPC11的受信**合成测试场景**，原 C26 body `00ffff0b000000010900`。没有客户端连接、C4认证、真实在线角色租约、生产写入口、旧库迁移或任意材料发放 API。未接后续任务战斗。

原 C# 实机协议之外的隔离服务器回归证据：`panliming666/dof100` run51752406356/job159988107667（实际服务器处理器、隔离 MySQL，非实际客户端联调）。C26 接受同一真实肩装一次；原随机五至十个无色3037，以及普通灵魂10100115×1。该次观测随机9并不代表固定业务奖励。原账号内第二角色读取相同池，外账号隔离。C# Pass17、Journey389若有效，原事务有其它副作用；本隔离 Rust 仅显式完整配置且两个活动实际关闭才允许，不默认推断关闭。

## 持久与权限边界

- 新的独立 schema16/mode12，库 `dof100_rust_pinned_disassembly_test`、账号 `dof100_rust_disasm_test`、realm16001，仅一次性合成 Unix socket MySQL 8.4 测试。旧 schema15 不添加写权限，旧格式不自动迁移。
- 复用既有 realm → owner → role 的锁定和读取。C19只提交角色与世界修订；C26 同一事务提交当前五装备实例与被消费的原装备身份（NTD1，保留历史 NTW1 证据）、原账号材料3037/10100115和材料独立修订、世界修订。完整12项权威仍只在账号行，NPT/NTW/NTD均不带账号余额镜像。现有 Cera、兄弟角色、entry、共享文档、其他材料不变。
- 新材料更新权限只有3037、10100115、材料revision。活动配置表仅 SELECT，事务锁下验证明确两条记录和master开关。未接活动开启情况下的原完整奖励路径，一律拒绝。
- 角色快照与原 roster 观察、材料池、修订和 repository 身份匹配；此接口仅供合成测试宿主，不是认证/在线权限或新登录替换旧登录的实现。返回的角色/材料结果是提交成功后读回的事实，尚不发送 ACK 或客户端通知。

## 独立 CI

专用 SQL fixture: `adapters/mysql/tests/fixture_pinned_job9_disassembly_v16.sql`。仅在全新隔离数据目录执行，使用既有随机测试密码/marker替换占位符，禁止执行于实际游戏库。fixture 加入仅 owner5/role revision26 的 SQL故障触发器，验证账号先更新、角色写失败时整体回滚；应用无 TRIGGER 权限。

同一测试项目 `cargo test -p dof100-mysql-adapter --test pinned_native_job9_disassembly <exact_name> -- --ignored --exact --nocapture`。先 fresh fixture 执行：
- `mysql_pinned_job9_disassembly_contract`：marker `MYSQL84_V16_STARTER_MATERIAL_ATOMIC_PASS`；
- 真正停止/重启同一隔离 mysqld 及数据目录后，仅 `mysql_pinned_job9_disassembly_restart`：marker `MYSQL84_V16_STARTER_MATERIAL_RESTART_PASS`。

另起全新 fixture，仅测试管理员在测试库将 `pinned_skill_disassembly_switches` 的 realm16001/activity2520 标志置1，执行 `mysql_pinned_job9_disassembly_active_reject`：marker `MYSQL84_V16_STARTER_MATERIAL_ACTIVE_REJECT_PASS`。不把此独立负例和前述重启混用。测试真实执行状态由 CI 日志确认，本说明不是通过声明。
