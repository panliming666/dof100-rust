# 原版账号金库开通（C305）限定合同

证据固定于 C# fork `500250b85c0a1f99e830bd800d7330bd40482620` 的 `100CN/02-开发源码/精灵的诗歌/src/FreshRoot/`：
- `CharStore.AccountCargo.cs` 的 `CreateAccountCargo` 调用 `ChangeAccountCargo(expected,0,1,100000,0)`，通用变更检查角色等级至少 60、金币与点券支付能力，并比较账号现有容量后提交角色与账号状态。此次仅开通，不消费点券。
- `CharStore.cs` 的 `FileDb.AccountCargoCapacity`、`AccountCargoItems`按账号保存；`GetGold` 读取角色 JSON 的 signed Int32，非法/超范围归零。Rust 对超原版金币域的合成角色直接拒绝，不截断。
- `GameServer.cs` C305 分派 `CreateAccountCargoAsync`；原入口要求当前角色、Town 状态、空请求体，成功后返回 C305 成功及 N13 刷新。**本切片不实现这些网络/会话入口，也不生成客户端 ACK**。
- `CharStore.AccountCargoItems.cs` 的账号仓库快照包含 Capacity、Items 与 Gold；未有证据支撑开通后任意金币存取。C19 0↔12 物品存取受绑定/锁/槽/过期/装备属性等限制，后续须逐项复刻，不用合成聚合数量代替。

## 可证实现

- `AccountCargoHeader` 仅包含账号标识和明确已知未开通（0 格）/本合同开通（1 格）两种状态，不表示完整仓库物品或钱包。缺少记录保持未知，普通角色创建/读取不会初始化；可信合成 fixture 可显式建立已知未开通头，已存在不可覆盖或重置。不是账号注册或认证。
- 纯 `plan_account_cargo_open` 检查同 owner、已知未开通、等级≥60、角色金币≤2,147,483,647 且≥100000。克隆角色只扣准确 100000，容量 0→1；保留其他完整角色状态。任何失败不改输入。
- `AccountCargoRepository` 读取和开通由可信调用层验证角色/账号；Memory 与显式隔离 MySQL schema v2 实现（真实 v2 数据库验收待执行）。请求包含角色 id/owner/expected revision，账号 owner/独立 expected revision，必须同 owner、双方状态与版本均存在。Memory 固定锁顺序：角色表写锁→账号仓库表写锁；MySQL 固定先锁账号金库主键→角色主键（其既有角色事务不请求账号锁）。两份候选、原生状态保留/角色 CAS、双 revision checked_add全部成功后才持锁替换，双方 revision 各加一；其他角色不复制、不覆盖。不同账号独立，同账号两角色竞争仅一条初始版本开通成功；旧版本重放拒绝。
- 普通角色操作（包含双角色金币事务）仍仅在角色表锁操作，不改变账号仓库头。账号头初始化/读只锁账号表，绝不以相反顺序获取角色锁。仓储读取不承诺跨两个独立调用的一致快照；这里只承诺单次开通的原子更新。
- File 暂不实现此 trait，不改变 V4 角色快照、DRW1 世界文件或原有两份锁文件。MySQL v2 独立合成 schema 新增专用账号头表；原 v1 严格保留，运行时绝不自动建表/迁移/初始化账号，不能把共享账号头复制进每角存档。未知提交保留 `StoreError::CommitOutcomeUnknown` 类型，未来持久化实现/调用方不得自动重放；内存事务没有持久化 COMMIT，因此纯类型测试**不是实际未知提交故障测试**。

## 验收

独立纯域：等级 59/60、金币 99999/100000/最大 signed Int32/超界、错账号、重复开通；余额准确守恒。Memory：未知账号头拒绝、初始化不可覆盖、双 owner/revision检查、两侧版本上限、失败状态不变、同账号两个角色真实竞争一胜、普通角色保存和开通同版本竞争只提交一方、无损其他角色和原生状态、不同账号与原有角色金币事务隔离。继续使用核心全量离线回归，未接真实 DB、游戏、Windows、真实账号或 MOD。

明确后置：C306、C64 点券扩仓、完整容量序列、仓库金币存取规则（未证实）、C19 物品存取与账号共享同步、账号CERA、C305 wire/会话、真实隔离 MySQL v2 持久化与实际重启验收。不得把此合同当作完整账号金库功能或游戏已可用。

本切片基于 Rust 6fd33c2，在隔离 Dot 云实际 Rust 1.100.1、原锁文件与离线模式下通过 232/232 核心回归（含新增9项）、fmt、Clippy -D warnings、Release 构建及六个旧 CLI 自检。Rust 1.85 MSRV 声明不变，本次新增代码尚未单独用 1.85 复验；无真实 DB/客户端验收。

## 独立 MySQL v2 窄切片

`AccountCargoHeader::restore_known` 只接受容量0/1，拒绝未实现扩容。不通过角色推断账号，也不新增真实账号注册。核心 `AccountCargoOpenRequest::prepare_locked` 共享原 Memory 开通候选检查；MySQL 仅在已验证的独立 v2 库中实现读取和开通，两实体真实锁保护到同一次提交。账号行先 UPDATE、角色行后 UPDATE，均以 owner/revision 约束且恰一行受影响；先完整候选及角色原快照编解码，再写入。失败显式 rollback；未知 COMMIT 不返回成功回执、不自动重试、不退回内存。

v1 的原角色能力不变；v1 同名库、v2 同名库由显式构造器、随机 marker 和 schema 版本严格区分，不能跨打开。真实合成 v2 fixture 指南及两个不同版本测试见 [adapter README](../adapters/mysql/README.md)。目前没有完整账户钱包、仓库储物或真实客户端路径。

合成 v2 源码在隔离 Dot 云真实 Rust 1.100.1、原两 Lock 文件与离线模式下通过 241/241 核心及 8/8 adapter 普通测试、两 workspace fmt 与严格 Clippy；7 个真实数据库测试明确 ignored（包括原v1四项及新增三项）。此次云无 mysqld/Docker socket，不执行任何真实数据库测试。当前源码的1.85/1.88及真实v1/v2 MySQL验收待独立运行。
