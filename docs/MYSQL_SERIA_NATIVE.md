# 原版赛丽亚普通商店 MySQL 持久事务

原版 C# 9ad89da 及既有 Rust `crates/domain/src/seria_shop.rs` 已核实 NPC2 / 商店15 / Town38 / Area1，15项普通出售，活动商店明确排除。此处仅复用核心 `CharacterSeriaRepository` / `SeriaShopService`；原生购买默认方法从真实持久角色 V4 读取槽、领域操作后角色 CAS，MySQL 只在实际 COMMIT 成功返回。旧 view 方法明确拒绝缺失的原生状态（Memory/File 行为不变）；已知状态仍使用原领域完整校验。没有新增 SQL、依赖、库权限、原版 ACK/客户端/真实玩家数据或账号共享晶块。

新建独立可丢弃 v1 MySQL 8.4 fixture（独立 datadir、Unix socket、随机 marker/password、不同规则目录），使用既有 `adapters/mysql/tests/fixture.sql`，沿用它的ID900 UPDATE拒写钩子，绝不复用已有单/双角色、C19或真实数据库。先运行：

```sh
cargo +1.88.0 test --manifest-path adapters/mysql/Cargo.toml --locked --offline mysql84_v1_seria_native_atomic_contract -- --ignored --nocapture --test-threads=1
```

预期 MYSQL84_V1_SERIA_NATIVE_CONTRACT_PASS。实际目标槽、金币/晶块费用、同模板新实例与穿戴状态保护、当前房间与owner、错误旧版本、未知槽/伪造视图、锁、缺费、拒活动、双连接同角色 CAS、真实 SQL 拒绝无任一项资产变化。

实际正常停止并重启同一数据库/数据目录，再运行：

```sh
cargo +1.88.0 test --manifest-path adapters/mysql/Cargo.toml --locked --offline mysql84_v1_seria_native_restart_persistence -- --ignored --nocapture --test-threads=1
```

预期 MYSQL84_V1_SERIA_NATIVE_RESTART_PASS。未实际停启前不得声称验收；当前实际 MySQL 待验。Dot 官方 Rust 1.100.1 复用官方依赖缓存，实际 adapter locked/offline 9/9 普通测试（含合成商店规则自检），11 项真实 MySQL 明确 ignored，严格 Clippy 与 fmt 全绿。64 个恢复编译文件逐 Git blob 校验，格式化只改变本次两个新增 Rust 文件；核心、两个 Cargo.lock 和 SQL fixture 全部字节不变。
