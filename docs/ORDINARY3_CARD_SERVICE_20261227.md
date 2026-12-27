# 普通 3 卡牌独立存储阶段

固定源为 C# dev `68d38fbd5e2a26e6cbef6a500325a27299ddac1f`。本服务覆盖普通 3 单人冻结轮次的 C71、C72、自动免费牌、退出补领和已保存邮件队列恢复；活动通行证开启等原有额外事实保留明确准入边界。

`ordinary3_card_session::execute(store, state, context, clock, publisher)` 复用既有 `OrdinarySessionState`，唯一 `runtime.cards` 是卡牌权威。action 为 Claim、Choice、Automatic{poll_ticks}、ExitFree、ResumeMail；`CardClock` 提供 Unix 秒与 C# UTC ticks，可由 `from_unix_millis` 构造。`execute_observed` 仅供源观测/目录测试；正常入口使用可信随机源。候选重新计算重放同一次选择，不因保存失败重新抽牌。

调用者持有共享 command/world gate 和拍卖缓存 gate。每个 `CardPublication` 包含真实存活 state，主机先采用状态、共享缓存与快照，再写 packet；空 publication 同样表示已采用边界。发布失败后仍采用返回的 state，并停止后续 SQL。caught 是原捕获的存档失败，继续源回执；failure/close_transport 阻止后续阶段。

资产候选单独调用 `save_native_world_stage`；免费资产失败后，只有满足满包条件才尝试独立 ReserveStoryCardMail。成功角色与选牌标志先采用，随后才加载邮件缓存。重复已选牌位不自动重试邮件。缓存使用公用 `initialize_auction_cache`（含原加载时 Journey kill 恢复），已经加载的同 revision payload 保持原运行时视图。

每封新邮件分别调用 `commit_auction_document`。第二封失败保留第一封提交，移除第二封缓存信件与 marker，但保留 NextId 增长；只确认此前成功/已有 marker 的 keys。ConfirmStoryCardMail 是另一角色+世界事务，失败保留角色队列和已保存邮件；成功后只删运行时 marker，不再保存拍卖文档。因此同 revision 缓存与物理 payload 可以不同。

有新邮件时先发 N99，再发原物品/金币 N14、ACK71 和可能的 ACK72。PublishedFree/Paid 只在 ACK71 写成功后采用。ACK72 写成功才设置 town_exit_requested，主机随后继续原 C42，再执行该次命令公共后置一次。退出补领失败不伪造已领取标志，也不阻止原 C42。

Selected 与 SQL 物理行分别处理共享固定材料投影，禁止把 363..374 临时槽持久化。SourceWithAccountFixedMaterials 的零池原串保持、正池原始 bag 追加语义使用共享 source_selected_runtime，不能用过滤后的通用背包发送视图替代。

SQL 证明使用隔离 `RUST_CARD_TEST_DATABASE`，只接受 `dnf100_card_rust_` 加数字后缀，密码复用 `RUST_AUTH_TEST_PASSWORD`，源上限 512 MiB。以下 ignored tests 需要 Actions 顺序执行，不能共用 schema 并行：

- `actual_csharp_ordinary_three_card_service_independent_sql_stages`：原 32 family/100 命令保持，另 7 个 ServiceCases 提供原 Reserve 产生的双队列、第二封文档失败、确认失败重试、3033 正余额，共 125 条真实源命令；完整包、Selected/物理角色、世界和文档真实 revision、Runtime、双 payload、foreign/unrelated 守恒。额外验证发布中断与 C72 ACK 失败。标记 `RUST_ORDINARY3_CARD_SERVICE_SQL_SOURCE_PASS`。
- `actual_csharp_ordinary_three_card_service_choice_timeout_exit_sql`：24 个原 C72/自动/退出补领用例逐帧与完整 SQL/运行时比较，3 个返回保留完整原 C42 尾包供主机继续。标记 `RUST_ORDINARY3_CARD_FLOW_SQL_SOURCE_PASS`。

Source 仍使用原 CardClaimOracle/FlowOracle，新增真实 world/document revision；原 Cases32 与全部既有纯对照保持。ServiceCases 属于相同卡牌存档边界。编译、测试、Clippy 和实际 SQL 执行仅在 GitHub Actions。

原 CommitCharacterState 的 CAS 仅按 id/account 和当前运行时 StateJson 原串比较，不按 JSON 值或旧物理行放行。selected_matches_current 是共享精确守卫。新增三组真实 SaveRosterRow/同账号余额提交见证（空白、escaped gold 键、零池转正池）保留旧 Selected，9 条原 C71 均拒绝且角色、世界、文档零写。SQL fixture 只在 SourceSelectedRawMatchesCurrent=true 时将已证实新鲜的源引用转为本机投影编码；stale 输入始终保持原串。独立 ignored test actual_csharp_ordinary_three_card_raw_state_cas_witnesses，标记 RUST_ORDINARY3_CARD_RAW_CAS_SOURCE_PASS。
