# 独立 MySQL 8.4 固定名称配置原版出生事务 fixture v6

独立 fresh MySQL namespace `dof100_rust_pinned_birth_test` / 同名 localhost 专用账号、schema marker6 / random128bit / generation1、独立测试 realm6001。**不是 ASCII schema5、旧 V1–5、C# 迁移，也不共用其 realm/库/可写角色权威。** 仅封闭固定 NNC1 profile 的 synthetic realm，真实人/账户、线上登录/部署、真实C5/客户端网络均不涉。新 fixture 必须由管理员在本次真实新 mysqld独立 Unix socket 安装，runtime只在该库执行固定参数 SQL。

realm 显式 name_mode=2（pinned-only，CHECK阻止其他模式）、完整已核 profile ID 与其 binary SHA256；打开连接及每次实际锁 realm 都核对mode/profile/hash。另有隔离 malformed admin-only realm6002（未验证profile、无账号或角色）用于真实拒绝测试，不可写入住。ASCII adapter 使用另一固定DB/账号及schema5；不允许共同读写。名称存原GB18030 raw VARBINARY(12)及原.NET ordinal-ignore-case标量类代表u32 LE连接后VARBINARY(48) key（4..48，4的整数倍），唯一 realm+key，严格重新从固定 name codec 计算并核对，绝不依赖MySQL Unicode collation。role为唯一名册，realm+roleID、realm+owner+slot unique；完整 NPB1 payload 限定 birth revision0。

沿用经真实验证的独立安全边界：绝对canonical Unix socket目录、非symlink socket、目录不可group/other写、MySQL8.4、skip_networking=1、local_infile=0、专用账号/schema marker/规则代次/InnoDB表、无动态SQL/连接串/远端IP；最小权限只读既有账户Cera、账户rosterrev/realm高水位与worldrev列更新、role INSERT/SELECT，无DDL、账号插入/钱包update。真实 READ COMMITTED 先 realm FOR UPDATE 再owner，锁内核整个 pinned roster/全部 NPB1 及固定profile/owner/request/版本/wallet，prepare未提交NPB1，INSERT角色、account CAS、realm CAS每步affected=1；完整锁内读回身份/档案/资产/钱包再实际COMMIT回执；不确知COMMIT结果明确拒绝成功及自动重试，失败ROLLBACK无ID burn。按realm+owner+id过滤load。无ASCII adapter/NRB1更改。

真实CI准备：仅新独立 MySQL8.4 socket实例运行 `adapters/mysql/tests/fixture_pinned_native_birth_v6.sql`，替换随机 __MARKER_HEX__/__PASSWORD_HEX__，环境 DOF100_MYSQL_TEST_SOCKET_DIR / DOF100_MYSQL_TEST_MARKER / DOF100_MYSQL_TEST_PASSWORD。运行adapter：

- `cargo test --locked --test pinned_native_birth mysql_pinned_native_birth_contract -- --ignored --exact --nocapture`，测试真实CJK/nonBMP/ASCII alias、钱包0/i32max/positive、错误mode/profile/marker/owner/stale/未知wallet，真实触发器在INSERT后回滚、两独立实际连接混合汉字+大小写不同raw却ordinal key相等争同名，成功一次及未消耗序号。marker MYSQL84_V6_PINNED_NATIVE_BIRTH_CONTRACT_PASS。
- 实际停止/重启同一mysqld数据目录（禁止重新初始化），再 `cargo test --locked --test pinned_native_birth mysql_pinned_native_birth_restart -- --ignored --exact --nocapture`，读取原raw/key/完整NPB1/版本/钱包/realm/跨owner拒绝/nextID，marker MYSQL84_V6_PINNED_NATIVE_BIRTH_RESTART_PASS。

源码、fixture和真实专项已准备，联合CI待执行，未宣称数据库或真实角色已经完成部署。后续成长/已变更角色持久化另审。
