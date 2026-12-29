# C20 主背包整理后的保护恢复

固定 C# `fd72e69992bcdf9cf46257469944832420df8a28`，Rust 基线 `646c80a80`。`GameServer.InventorySort.cs:140 HandleSortInventoryAsync` 的主背包成功顺序是 N13、ACK20、ReplayBagProtection、可选合并任务561；与 C19 的主 N13 后立即恢复有区别。个人仓库 list2、护石 list46 成功均没有这个 Replay；拒绝只有 ACK20。

生产仅新增 `bag_sort_replay::after_ack` 并接到现有 game C20 发包循环，复用正式唯一 `bag_protection_replay`。只有原 main 请求的成功 ACK20 已实际写入后，才读取真实 Selected 的既有逻辑视图并逐帧恢复。未重写编辑、类别、排序、保存、CAS、所有者检查或通用 reader；个人仓库和护石路由保持原行为，后续561保留原循环位置。发送失败按原前缀传播，读档及恢复也保持延迟边界。

新增独立原源项目通过原账户/角色创建和原 archive commit 建立已存在消耗品与旧锁，真实 HTTP、C8、C4、C637 进入城镇后执行完整 Dispatch。10 例：实际排序保存、重复无操作、别名旧锁的无操作、非法排序方向、非法类别、个人空仓成功，以及主 N13、ACK、第一条锁、后续锁的 4 个 IOException。旧锁包含按插入顺序排列的 9/10 与 67/68、09/+67/066 别名，以及 null/false 值。没有补造缺失资格、隐藏令牌、会话阶段或权限。原源实际保存 5 次，故障前缀也保留已保存状态。

实际本地结果：Source10 normal6/IO4/saves5；Native SQL10 的全部原物理账户/角色/世界/文档、Selected 原串、29 帧与四个原发送故障前缀均精确通过。真实 Native TCP6 验证新 game 接线，完整比较这六条操作的22帧，以真实 C637 屏障验证无多余后缀，前后物理状态及断线后的状态也精确通过。此专项的登录前置只作为资格与存储前置核对，不重新宣称完整 C4 全帧通过。Source/Native 的这两套 runner 均记录资源清理成功。

复用固定源文件时使用 `tools/local-parity/sort-replay-native.ps1 -Execute`，传入 MySQL 隔离管理配置、SourceFixture+SHA256、IncludeTcp、LoginProof+SHA256；默认 Plan 不开进程、不读凭据。精确目标是 `actual_fd72_sort_lock_replay_sql_and_publication`、`actual_fd72_sort_lock_replay_tcp`。原源导出入口 `tools/local-parity/sort-replay-source.ps1` 固定 fd72，可通过 OriginalAssembly+SHA256 复用已验证原程序集，避免重复构建 FreshRoot。私有原始响应与登录信息未提交。

保留旧68排序专项与源 pin；本次只新增 fd72 锁恢复窄范围。未覆盖范围包括全部排序类别、合并任务561与旧锁同时存在的新增端到端场景、护石成功的新增源实测、正池/跨日/旧缓存的所有 C20 保存边界，以及旧档损坏 getter 的所有组合。不得将这10/6计为整张背包或排序功能卡完成。
