# 独立 MySQL 8.4 原版出生事务 fixture v5

此为独立固定数据库 `dof100_rust_birth_test` / 同名专用 localhost 账号，随机 marker 及 generation1，以新的 `fixture_native_birth_v5.sql` 新建。**不是 v1–4 schema 升级，也不接原 C#、真实账号、现有用户 DB、C5 或网络服务。** 必须由 CI 管理员在本次全新独立 mysqld socket 初始化；运行账号无创建/迁移/账户插入/钱包UPDATE权限。MySQL8.4，skip_networking=ON、local_infile=OFF、专用无group/other写权限绝对canonical socket目录、非symlink真实 socket，连接会检查DB/USER/version/flags/marker/generation/InnoDB四表。没有任何通用SQL入口或连接串输入。

三张权威表：realm 控制世界版本和单调 role ID，account 仅已有明确合成账户及原Cera事实（NULL未知≠已知0），role 同时就是权威名册（realm-wide ID/ASCII binary name key 唯一，owner slot唯一，revision0，NRB1完整payload）。只接受已验证 closed ASCII 范围，非ASCII/full-name pinned另行独立，不使用MySQL Unicode collation猜测。列与payload完整身份、真profile/skill/gear、live raw空态比对；旧 CharacterRepository/Snapshot V1–5 不动。真实账户钱包不在角色payload，也不更改钱包字段。

实际 READ COMMITTED 事务：锁 realm FOR UPDATE，锁选中账户；读取完整账户与已持久名册的全部有界 NRB1 真实payload；严格复算 sealed候选 source/profile/ID/slot/name/版本，核对同owner/realm/余额/钱包版本观察；INSERT role 后账户roster CAS、realm highwater/world CAS，每次 affected_rows=1；锁内重新读回并比对新角色、完整名册、版本和钱包，再COMMIT。只有实际COMMIT成功返回回执，ROLLBACK失败不返回成功，COMMIT错误OutcomeUnknown而不自动重试。另有按realm/owner/id SQL条件过滤读取独立角色的路径。

真实测试需 root 运行新实例和新随机 marker、专用密码；环境 DOF100_MYSQL_TEST_SOCKET_DIR / DOF100_MYSQL_TEST_MARKER / DOF100_MYSQL_TEST_PASSWORD 与既有测试习惯一致；在adapter运行：

- `cargo test --locked --test native_birth mysql_native_birth_contract -- --ignored --exact --nocapture`，真实 known0/1500/i32max、重复创建钱包保持、未知/错钱包/owner/stale、case duplicate、真实 trigger 在 INSERT 后 account UPDATE拒绝回滚及未消耗 ID、两独立连接真实名册同名竞态成功一次、后续正常次ID，marker MYSQL84_V5_NATIVE_BIRTH_CONTRACT_PASS。
- 实际关闭和重启同一 mysqld 数据目录/独立 socket（不要重新运行 fixture），再 `cargo test --locked --test native_birth mysql_native_birth_restart -- --ignored --exact --nocapture`，实际查询完整原role/余额/编号/owner隔离，marker MYSQL84_V5_NATIVE_BIRTH_RESTART_PASS。

当前源码与专项待实际CI，未宣称数据库或客户端已成功。本阶段只 birth revision0，非出生角色的教程/剧情/资产写入需后续独立版本。

## 独立高水位边界专项

同一全新测试 fixture 新增隔离 realm2，预置 next_id=65534，已知 owner1 钱包2048/版本18，不改变 realm1 已有测试角色/事务。实际两个合法不同名字的初始同版本候选：第一个提交65534；第二个旧候选明确stale，无角色/编号/钱包变化；重新读取真实名册版本并明确提出新的同名合法请求，成功65535，next_id=65536 始终拒绝第三个出生、不回绕或烧号。仅测试已知失败及后续新计划，非失败/未知COMMIT的自动重试。

在实际重启之前运行 `cargo test --locked --test native_birth mysql_native_birth_id_boundary_contract -- --ignored --exact --nocapture`；恢复同一mysqld实例后运行 `cargo test --locked --test native_birth mysql_native_birth_id_boundary_restart -- --ignored --exact --nocapture`，验证65534/65535的完整NRB1与名册、钱包、编号边界、owner隔离。两个新 marker 分别 MYSQL84_V5_NATIVE_BIRTH_ID_BOUNDARY_CONTRACT_PASS 与 MYSQL84_V5_NATIVE_BIRTH_ID_BOUNDARY_RESTART_PASS。既有真实 schema5 contract/restart 不变；新边界专项待实际CI执行。
