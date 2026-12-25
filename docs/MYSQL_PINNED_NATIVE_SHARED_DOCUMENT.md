# schema10 原版共享文档权威与同角色只读准入 SQL 合约

独立一次性 MySQL8.4 Unix socket DB/user `dof100_rust_pinned_shared_test`，schema10/mode6/realm10001。复用原有已验证角色仓储的相同私有 SQL 实现、C5/N2、NPB1/NPL3 状态和全部现有版本约束；私有固定 namespace 只由不同显式配置创建，不接入旧 schema9、迁移、真实用户或任意 DSN。原 schema9 不要求此文档（其准入仍是没有共享文档证明的只读前置）。本 schema10 只为合成新世界：必须显式完成真实共享文档初始化，才允许新角色计划/提交；这是新闭合仓储的安全初始化约束，不声称 C# C5 原来就有此限制。

原版 AuctionHouse.cs 780cb92 L145–167/205–242 真实 AuctionState 定义与首次读取，BotGoldPool 50亿，NextId1，空集合及必要字段；Pending 与未定义 LoginGiftLedger 在原序列化省略。严格闭合 Rust typed canonical genesis，不声称实际 C# 任意 JSON 字节等同、不导入文件、不完成 Pending 恢复、不提供实际非空邮件/拍卖/事件业务。MySqlNativeStorage.cs 34f42b 原业务文档键 ascii_bin、signed BIGINT 版本、utf8mb4_bin LONGTEXT/JSON_VALID，读版本0允许首次 INSERT1，实际更新 revision+1 CAS。schema10 额外固定 realm/key、正版本和 4096 字节界限，数据库读 binary 逐字节判定，不让 collation/JSON 标准化替代严格验证。

实际同一个 realm 锁，只有明确 fresh 状态0+缺失行+无已建角色，才能读取为私有 FreshAbsent（不是空文档）。必须消费此实际仓储观察执行一次真实 INSERT exact typed genesis rev1、marker CAS 0→1、完整锁定回读和实际 COMMIT。普通读不自动生成；已初始化缺行、状态0已有行、JSON null/缺字段/Pending/非空/非法/不支持均拒绝并不修状态。唯一当前 save 是原版同值已读版本 CAS 约束：同仓储当前全值、正的可增 signed 版本、实际 UPDATE revision+1 + exact bytes 条件、回读和已知 COMMIT 后返回私有回执。旧观察不能被新读取授权，未知结果不重试，不能写任意 JSON 或业务奖励。不改变角色/钱包/世界/ID。

真实 C4 只读准入同一 realm→owner/角色→共享文档锁定读取；schema10 必须有实际当前 Present 文档且与发行列表及所有当前账号/角色全值相同。文档独立版本增加即使 world 版本不变，旧列表也拒绝。仍无真实 Selected、online 登记、Perks/Town/ACK 或客户端登录成功。

新增独立真实测试（待联合实际 CI，不预称通过）：

- fixture `adapters/mysql/tests/fixture_pinned_native_shared_v10.sql`，独立 socket/DB/user/marker，原角色表结构同 schema9（新 realm marker），仅最小 runtime 原角色写列和 doc SELECT/INSERT/必要列 UPDATE，不授予删除或任意数据迁移。
- `adapters/mysql/tests/pinned_native_shared_document.rs`: `mysql_pinned_native_shared_document_contract` 首次缺失拒绝建角/准入、显式真实 bootstrap1、两实际连接同版本 CAS 仅一成功、旧版和跨实例拒绝，错误 JSON 语义/非空/Pending/缺行、真实 trigger 在 INSERT 后 marker 更新失败回滚；同一 CJK 角色原 C5→教程→固定 Lv2 EXP1000→学179/SP10→武器移包→真实 doc-confirmed 只读准入，文档 CAS 更新 rev3 使旧列表过期，后续同账号原 C5 和准确当前角色列表。
- `mysql_pinned_native_shared_document_restart` 必须真正重启同一 mysqld fixture，回读真实角色、文档版本/字节、账户钱包，重新签发实际 host-bound 准入；不能恢复旧进程回执 token。
- 标志 `MYSQL84_V10_PINNED_NATIVE_SHARED_DOCUMENT_CONTRACT_PASS` 与 `MYSQL84_V10_PINNED_NATIVE_SHARED_DOCUMENT_RESTART_PASS` 仅测试全部通过后打印；标准隔离 `DOF100_MYSQL_TEST_SOCKET_DIR`、`DOF100_MYSQL_TEST_PASSWORD`、`DOF100_MYSQL_TEST_MARKER` 环境。旧 schema9 原验证不变，并须共同回归。
