# 真实隔离 MySQL 18：普通赛丽亚共享晶块兑换

这是 CN100 原版普通玩法的窄事务验证，不是新 MOD、账号迁移、原客户端联网或认证。使用 v16 已有唯一原生角色/账号材料事务，另建全新隔离 namespace，未改 v16/17 已验证表结构及权限。

## 原版证据与闭域

C# 当前对照 `0b922aab78452d5cc0e279ff24eee6181125c9b9`：
- `CharStore.SeriaShop.cs` blob4008ad5b050d03b7764ae77adbcdef16cae5f69d：原 shop15 NPC2普通城镇38/1、非特殊队伍/raid、3033..3036 需3037×5每单位。数量、锁、合法固定槽及原容量由原 planner 校验，之后实际 CommitCharacterState。
- `GameServer.FestivalRoutes.cs` cfaf87bc90c904a722b1583b17e8a8d68cd4dbcf → `GameServer.MedalDaphne.cs` ac219a74ee6ab01686789ff26e578e6d3d8453d7：原 C21 body17，item、qty、shop15、npc2、末0；普通玩家/城镇合法；原成功 ACK171B绝对目标行以及后续N14（目标、源、金币），未在此阶段准备/发送。
- `tests/NativeAccountFixedMaterialsMySqlRegression/Program.cs` c67a0438e4390cc06caf9ac4d65018a0e52f273d：原实际同账号角色相互取用、错误场景、固定槽绝对行及余额耗尽、重复旧计划不写的回归证据。这里实际只接已测单单位兑换；未宣称原完整 bulk item 容量或其他商品。
- `CharStore.AccountFixedMaterials.cs`43910df85988070f0ae9ef034f2d4e877fef61b4、`CharStore.MySql.cs` d0fc67319d0f489bcc7179b99991a00f07a9d307、`MySqlNativeStorage.cs`34f42bccae177294711b01ea96d26c5d249be7b9：一个真实账号池修订+1，角色投影去除物理固定材料镜像后持久化；原 MySQL world修订一次前进，角色物理记录无独立角色 revision 列。Rust 当前闭合 NPT/NTD 不产生其他角色状态变化，故实际 role bytes/role lifecycle revision 不变，账号材料+world 修订各一次。

## 合成测试范围

新 fixture `adapters/mysql/tests/fixture_pinned_job9_seria_material_v18.sql`，schema18/mode14、realm18001、数据库 `dof100_rust_pinned_seria_mat_test`，用户 `dof100_rust_seria_mat_test`，仅沿用现有隔离 MySQL 8.4 Unix socket/一次性随机 marker/password。额外列级权限只有四彩晶及原 C26 两材料列和材料独立修订。角色完整真实锁下读取且与源快照一致；目标/来源/账号修订 CAS 与 world revision CAS 同一事务；失败不返回成功结果。没有新余额权威或通用credit。

真实 C5+原教程完成→真实 C19→真实受信交付量10的 C26（不是写入测试余额）→同角色两旧快照并发只能成功一个→同账号第二角色真实C5及完成教程→兑换最后5个无色。错误场景、锁、foreign、stale、无余额、SQL角色之外的 world-update 故障都拒写；真实重启读回。仅合成测试宿主，两个旧快照不是两个真实在线选角，不能用作 authenticated lease 或网络处理。

在全新隔离数据目录执行 fixture（不要用于真实库），环境变量同 v16。精确测试：
```
cargo test -p dof100-mysql-adapter --test pinned_native_job9_seria_material mysql_pinned_job9_seria_material_contract -- --ignored --exact --nocapture
```
marker `MYSQL84_V18_SHARED_SERIA_EXCHANGE_PASS`。实际停止并重启同一 mysqld/data目录后，仅执行：
```
cargo test -p dof100-mysql-adapter --test pinned_native_job9_seria_material mysql_pinned_job9_seria_material_restart -- --ignored --exact --nocapture
```
marker `MYSQL84_V18_SHARED_SERIA_RESTART_PASS`。本说明不代表测试已通过；待实际 CI 结果核实。
