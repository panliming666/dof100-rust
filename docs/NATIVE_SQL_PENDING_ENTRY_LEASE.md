# SQL schema11 host-local pending entry reservation

实际同一 MySQL repository 实例的一次明确 host wrapper (`SqlPendingEntryHost`)，多个本地 connections/services 必须共享此对象。独立 wrapper（即使同一 repo）、独立 repo 或其他进程不共享 registry，**不能声称全局在线唯一**。无 SQL migration/lease table/role writes/auth/real client/network/ACK/Selected/Town，不能发布任何已准备消息体。

- 原版 C# GameServer.cs L64–78 真实 role ID→exact GameSession 注册，外国仍活跃的同一角色拒绝，不接管；原 C4 L3141–42/C7/HandleAsync finally 精确身份解绑。Rust 仅实现显式 host-local *pending*，不伪造实际在线、Arad、连接授权或业务状态。
- `open_pending_entry_connection` 仅绑定 issued 的描述型 realm/name profile/owner；非 clone 主机 token，不意味着 list 属此 repo。实际 `reserve_pending_entry` 检查本 host token/owner/scope/actual sealed prepared proof，然后持唯一 registry mutex，调用原已验证 schema11 `observe_prepared_entry_subset` 同一真实 SQL realm/account lock + read-only transaction COMMIT；列表 token/当前 wallet/world/roster/live role+rev/entry records/doc Present/owner/index/实际同日 N426/N715/N36 必须一致。Commit 成功后才在仍持 registry 锁时发布 roleID→connection token+generation+sealed proof。未知 COMMIT/错误不产生 reservation、不重试、不修改 SQL。
- 锁序仅 host registry→SQL realm read/commit；现有所有 SQL writer 从不取得此 registry，release/Drop仅 registry、绝不可逆序；读 COMMIT 是观察时线性点，之后其他操作可使快照陈旧，未来发布须重新验权威。当前 reservation 不是持久数据库锁/真实在线。
- 外国同角色 BusyRole；同连接、同原 issued capability+exact observation幂等；新列表、改变 proof 或切换角色必须先显式回列表。return-to-list/close/Drop只移除准确 host/connection/generation，旧 receipt 不能释放新；receipt Drop无动作。毒化/不可用不恢复为空。
- 原实际 schema11 contract/restart fixture 追加离线合成账户/角色测试：同host两并发独立 connection 一胜一拒、不同角色并行、同token幂等、scope/wrong repo/旧 list/同日检查、新 list/role switch、旧 token/Drop/close、actual role/doc陈旧后拒且可精确释放；刻意验证不同 host/repo 不共享而不是把它称为全局保证，mysqld重启后 fresh host empty & actual state重新读取。现有 SQL/fixture/permission unchanged。追加 `MYSQL84_V11_SQL_PENDING_ENTRY_LEASE_CONTRACT_PASS` / `..._RESTART_PASS`，保留原marker。
- 后续若要求跨进程/跨仓储全局真实在线独占，必须另审批持久事务 lease/fencing epoch/crash recovery + actual host authentication and channel/role authority；本切片不解决。
