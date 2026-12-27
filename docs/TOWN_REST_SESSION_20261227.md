# 普通城镇虚弱的宿主装配契约

权威为 C# dev `68d38fbd5e2a26e6cbef6a500325a27299ddac1f`。
本块沿用当前角色准入边界：`DevilServices` 仍由选角准入拒绝；C9 的免费按钮比较真实源的错误 126 和两条反馈，不开启免费恢复服务。

## 调用顺序

| 宿主位置 | 源位置 | 服务调用与状态 |
|---|---|---|
| C4 和城镇完整角色 profile builder | `GameServer.cs` 643、695 / `ApplyTownRest` | 在实际构建非空 profile 时调用 `town_rest_session::profile`；只改 Display 和必要的恢复缓存。选角完成后保留一次通用 Update，按剩余秒数发 N4。 |
| C4 更换/重复选角的注册边界 | `GameServer.cs` 3128、3169–3170 | 先赋值新 Selected，再显式 UnregisterOnline，然后 RegisterOnline。逐旧 registered ID 调用 `leave_registered`：目标 Selected 与旧 ID 相同则用 Selected 保存；不同则从真实 owner 读取旧角色。保存 A 的结果只更新 roster[A]，保留新 Selected B。 |
| C9 core | `GameServer.NativeStamina.cs` 56–100 | `prepare_step(..., Recover(body), ...)`；真实提交成功后先 `before_publish(tick)`，发布 core 帧，再执行下一行。失败包、反馈和成功余额均由原 source 对照。 |
| 任一 core 的外层后置 | `GameServer.cs` 2358 | `prepare_step(..., Update, ...)`；位置在完整 core 后、Adventure 后置前，短 C1715 也执行。正秒 pause/resume 的 Reset 在提交后、N4 前；自然归零的 Reset 在 N4 后。 |
| C7 / 断开注销 | `GameServer.cs` 120、3312 起 / `LeaveRest` | 先记录旧角色 ID。C7 已清 Selected 后调用 `leave_after_deselect`，传 owner 和旧 ID。函数先移除匹配缓存，再从真实 owner 的最新物理 roster 找旧角色。保存失败继续原有 C7 ACK/名单流程。 |
| 普通 C42 撤退 | `RecordRetreat` / `ordinary3_exit` | 在源的保存边界成功时采用 Some(600) Reset。现有 C42 组件含 wrapper 尾 N4[50]：若这包已发布，用 `retreat_cache(..., published, tick)` 令 Display=50，通用 Update 不重复发布；若把该尾包交给统一后置，传空 published，Display=-1，由 Update 生成实际 N4。 |

`prepare_step` 只处理一个源步骤。C9 core 与 Update 使用两个事务和两个发布边界。
自然到零的 C9 core 先发 Fail19、N4[100]，随后 Update 可能再发 N4[100]；第二次存档失败时保留已发布的 core 帧。

同 session 正常 C4 不累积两个在线 ID：旧 ID 在源的显式 UnregisterOnline 中先保存并移除，再注册新 ID。重复选同一个角色也经过这个完整边界，将剩余秒数保存后恢复，保持整数向上取整的源语义。
不同 session 重复选已经占用的角色会在 TryAdd 抛错，注册失败不等于双登录成功。六条真实源链记录了 OwnedBefore/After；直接断开探针另外记录实际 UnregisterOnline 返回数组，C4/C7 内部返回值不另造数据。
其中一条 A→B 链先通过真实 Store 独立更新 A.gold=123456，保留 session 原旧 A；原 C4 的新 Selected 已是 B，因此旧 A 必须从 Store 取新档并保留这笔金币。

## 时钟与发布

会话缓存保留 `Character / LeftMs / Tick / Running / Display`，只将 `town_rest_seconds` 写入角色存档。
`now` 是可信 wall-clock，`TownRestClock` 是可信单调 tick；客户端请求不提供 elapsed 或剩余秒数。

`TownRestStep.reset_stage` 的两种阶段必须分别收尾：

- `BeforePublish`：实际 SQL 返回后、该步发包前调用 `before_publish(tick)`。适用于正秒暂停/恢复以及成功 C9 的 Reset0。
- `AfterPublish`：该步帧发送后调用 `after_publish(tick)`。适用于 Update 的自然归零 Reset0。

保留的倒数不刷新 Tick；重复收尾没有额外重置。Profile 初次恢复使用本次构建前的 tick，不等待后续 Adventure 发包。

现有 C42 组件的静态 N4[50] 是其即时组件对照结果。真实宿主若拆分其保存/发包阶段，应在 `RecordRetreat` 实际成功时记录 Reset tick，并让通用 Update 用可信 elapsed 产生最终 N4；避免用发完全部退出帧的时刻重新开始 600 秒。

## 失败与 owner

`prepare_town_rest` 的真实 SQL 返回决定成功与失败，不使用调用方设置的 `store_ok` 伪造成功。
服务在确定的 `Unavailable` 或 `RevisionConflict` 后，用同一原输入纯计划、`store_ok=false` 生成源 null-save 分支，并标记 `failed_save`；未提交的新快照为 None。
`CommitOutcomeUnknown` 等其余错误继续上抛，不发布猜测的成功/失败结果。

`LeaveRest` 不用 CurrentPlayer 作为保存前提。C7 清除 Selected 后仍能通过旧 ID 查到原存档。调用 ID 来自在线表中仍归当前 session 的条目；只记录旧 Selected 并不足以触发保存。源 RegisterOnline 的 TryAdd 拒绝不同 session 同时选同角色，本块不扩展双登录成功业务。
`leave_after_deselect` 移除缓存发生在角色/owner 查询之前；角色消失或保存失败也保持已移除状态。外层继续原有注销/名单业务。
匹配失败的其它角色缓存保持原样。

服务先对网络前置的可信 snapshot 生成纯候选。候选为空且角色原样时，直接返回 session/cache/响应，不进入 Store；此时 `snapshot=None` 且 `failed_save=None`，表示没有新 SQL 提交。相同值的 SaveTownRest 仍按源完成必要的 BeforePublish Reset。
底层 `prepare_town_rest` 本身继续保留 SQL 事务门禁，供真实候选写入和独立 Store 验证使用。

## 真实源证据与 Actions 门禁

`NativeTownRestOracle.ReadClock` 提供 154 Current、14 Reset、15 原始读取、616 stamina 和 99 原价格。
`Read` 提供 34 Update/Leave/Profile 与 60 C9 core+实际 Update，故障使用真实数据库触发器。
`ReadNetwork` 提供四条真实 C4→C7→C4→1715/C9 链，包含失败离场保存、自然归零、付费恢复和重复心跳。
普通撤退的去重使用独立 `NativeOrdinaryThreeExitOracle` 实际 Dispatch 后的 RestAfter 与 N4 帧。

| 专项 | PASS 标记 |
|---|---|
| 原时钟、整数读取、价格和体力 | `NATIVE_TOWN_REST_CLOCK_CSHARP_PASS` |
| 34 个原状态/保存失败分支 | `NATIVE_TOWN_REST_STATE_CSHARP_PASS` |
| 60 个 C9 core + Update 分支 | `NATIVE_TOWN_STAMINA_CSHARP_PASS` |
| C7/C4/短长及重复 C1715 | `NATIVE_TOWN_REST_NETWORK_CSHARP_PASS` |
| Store 实际原子事务及重复扣费 | `NATIVE_TOWN_REST_TRANSACTION_PASS` |
| 宿主服务事务、阶段与 fresh-row C7 | `NATIVE_TOWN_REST_SESSION_TRANSACTION_PASS` |
| 世界表暂时不可读而缓存源路径仍精确响应 | `NATIVE_TOWN_REST_NO_SQL_CSHARP_PASS` |
| Profile 与真实撤退 N4 只发布一次 | `NATIVE_TOWN_REST_PROFILE_RETREAT_CSHARP_PASS` |
| 两角色直接/重复 C4、C7、断开、重复登录错误 | `NATIVE_TOWN_REST_SELECTION_SESSION_CSHARP_PASS` |
| 两角色注销保存与 Selected/fresh 选择的真实 SQL | `NATIVE_TOWN_REST_REGISTERED_TRANSACTION_PASS` |

两项真库专项串行使用隔离 `RUST_REST_TEST_DATABASE`（前缀 `dnf100_rest_rust_`）。第二项仅在 AlreadyInitialized 时打开已建 schema，每条 case 显式重置物理 owner、角色、world 和 document；其它初始化错误继续失败。
本块仅做源码读写、格式化与静态核查，编译、运行和数据库验证由主代理统一在 GitHub Actions 执行。

## 宿主接线候选（等待 Actions）

`dee0ce7` 在真实宿主接入 C9 core、唯一命令后置 Update、C4 与进城外观 profile 钩子，以及按本会话 online IDs 进行的 C4/C7/连接关闭 LeaveRest。C4 先赋新 Selected，再注销旧 ID；C7 先清 Selected；直接换角使用旧 ID 的最新物理行。缓存 Update 快速路径继续只使用当前 owner snapshot。新增真实 TCP C9 的空包、两种恢复请求、非法枚举、长包与未选角请求，继续由原 C# TCP 生成完整应答。

`5c192b3` 将普通3 C42 的撤退保存、称号保存分成两次独立事务。第一次成功后立即记录单调 tick，再执行第二次保存；任一确定性保存失败均保留另一笔已成功的结果。C42 只发布 core 包，随后由统一 Update 按实际 elapsed 发布 N4。22 个实际源输入增加 Rust 真库门禁，包括陈旧角色、world trigger、两种只拒绝一笔保存的 role trigger、完整 runtime/角色/世界/包及外部 owner 和文档保持。

以上接线与事务候选尚未计入 dev 的已验证范围；正休息字段的广泛 C4 准入仍受原入口守卫约束。