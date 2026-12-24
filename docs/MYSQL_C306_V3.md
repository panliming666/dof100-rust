# C306 首次金币扩容：显式独立 MySQL v3 fixture

基线 C306 1→8、Lv60、金币2000000、双版本 CAS 与独立 Cera 证据见 [核心合同](ACCOUNT_CARGO_FIRST_EXPANSION.md)。本实现只服务隔离合成 Unix socket 实例：原 v1/v2 配置入口、schema marker、v2 decoder 以及两份旧 fixture 完全未改。新增显式 new_with_account_cargo_first_expansion，只有真实 schema marker=3、实际独立随机 marker、generation1、原严格连接守卫全通过才启用。v3已知0/1/8，原0→1仍可执行，C306仅v3且仅1→8；v1/v2调用首次扩容在任何I/O前拒绝，不探测或迁移。未知账号头仍未知。v3 fixture_v3.sql仅用于全新隔离MySQL，不可在原v1/v2或现实服务器使用。现有 v1/v2 角色V4及最小权限未变；v3的CHECK只扩0/1/8，SQL始终固定参数化，账号主键FOR UPDATE→角色主键FOR UPDATE，双方完整候选验证、双CAS各1行、单COMMIT、未知应答不自动重试。Cera/仓库内容未实现；合成可信证明不表示真实账号Cera已知。不生成N13、真实客户端或迁移。

## 真库验收

在已有v1、v2 repository fixture分别追加只读/预I/O拒绝测试，现有所有测试保持：
- mysql84_v1_rejects_first_expansion_v3 → MYSQL84_V1_C306_V3_GUARD_PASS
- mysql84_v2_rejects_first_expansion_v3 → MYSQL84_V2_C306_V3_GUARD_PASS

独立第八套**全新 v3** datadir/socket/marker/password，用 fixture_v3.sql 初始化，仅合成账号200–210、角色13000–13900；预置旧0/1及非零revision，还有已扩8、最大revision、未知账号缺头。现有库不写。运行：

```sh
cargo +1.88.0 test --manifest-path adapters/mysql/Cargo.toml --locked --offline mysql84_v3_first_cargo_expansion_contract -- --ignored --nocapture --test-threads=1
```

预期 MYSQL84_V3_C306_FIRST_EXPANSION_PASS。验证三版互拒、错误marker/generation、旧0/1状态、C305→C306、原有revision17→18、重复/已8、Cera证据、双版本过期、两个独立连接争用同账号仅一次扣款、普通save竞争、超界等级/金币/版本、角色完整原生状态，真实第二SQL触发拒绝13900后账号头/角色两边完整不变。真实正常停止并重启**同一第八套独立 v3** datadir/socket后另按名运行：

```sh
cargo +1.88.0 test --manifest-path adapters/mysql/Cargo.toml --locked --offline mysql84_v3_first_cargo_expansion_restart_persistence -- --ignored --nocapture --test-threads=1
```

预期 MYSQL84_V3_C306_FIRST_EXPANSION_RESTART_PASS。未实际执行不得声称真库通过。迁移仅保留先前核心设计，既无真实库导出导入、DDL变更、自动升级，也无真实数据切换。草稿待统一CI。
