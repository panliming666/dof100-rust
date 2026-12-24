# 固定 Unicode profile 的合成 Memory 原版建角

同一个 `MemoryNativeBirthRepository` 现在通过一个 `RwLock<RealmMode>` 选择一种显式的、不可切换的名称权威。旧 `new_synthetic` 保持 ASCII，`new_pinned_synthetic(genesis, profile_id)` 仅新建空的、预先给定合成账号的固定 profile realm。每个实例只有一个 typed role map/账号 map/世界版本/next ID。不存在两个可写名单、跨模式转换、真实用户名导入、现存存档迁移或全进程/跨进程的 realm 注册系统。

固定 profile 使用已真实穷举验证的 NNC1 .NET10.0.16 Linux x64 ICU78.2 原版 GB18030 与 ordinal 等价关系；拒未知/Windows/NLS，不用数据库 collation。异模式 API 明确返回 WrongNameMode（其他既有错误优先级保留）；旧 ASCII 原版教程/初始装备移动的读写入口在同一锁下取 ASCII variant，不能对 pinned 名字角色误操作。其新 profile 对应玩法后续另审，NRB1/旧 ASCII 角色接口和 codec 完全不变。

## 事务

Pinned 模式的 plan 只是 sealed candidate。commit 在仓库唯一 writer lock 内校验实际 profile/current 完整名单与 candidate raw request/owner/realm/世界及账号 roster 期望版本；验证当前已知账户 Cera 观察（封闭 pinned token，真实 realm/profile/owner/金额/钱包版本），缺失不是零、创建不增扣余额也不改钱包版本。新角色精确初始化原 profile、六件角色本地装备、实际 live starter state、空 live native quest ledger、tutorial=false、角色 revision0。共用原 ASCII 的 genesis/scope/staged realm transition helper，独立 typed pinned role/receipt 防止错误 ASCII/NRB1 降级。按 allocation 推进世界及账号 roster 两版号、高水位，唯一插入不覆盖，重新读取完整名单、实际 index/钱包校验一致后一次发布；实际 Memory 成功才返回 receipt，不是 durable SQL 回执或 C5 ACK。

真合成回归覆盖 canonical CJK/非BMP 名称完整 role/state/roster readback、全部77职业及2别名、0/正/i32 max 点券守恒、未知/错误钱包/owner/realm、全局同名 ordinal 跨账号并发一次成功/失败不消耗ID、重复/stale/fresh profile/高水位耗尽/旧32→50/坏账号种子、双模式访问相互拒绝，旧 ASCII 玩法和原 NRB1 回归保持。无真实账号、网络、数据库、新schema或持久化。
