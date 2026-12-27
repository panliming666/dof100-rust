# 普通 3 翻牌后续与退出边界

来源固定 C# dev `68d38fbd5e2a26e6cbef6a500325a27299ddac1f`，普通 3、无活动任务路线、单人冻结轮次。

`ordinary3_cards::plan72` 返回 `CardActionPlan`，其中 `grant` 保留 C71 的资产、邮件文档、确认角色三个独立候选与缓存/持久文档视图。`town_exit_requested` 只在原成功 `[1,1,choice]` 回执之后为真；宿主随后继续既有 C42，保留之前已经提交的奖励与已发包。该函数不会把 C42 本身折叠成一个资产事务。

原 C72 先在已发布、已布局的 Dungeon 内尝试免费牌，再验证请求体。因此空体、错误 kind、choice 4 等也可能先成功奖励并发送 N14/C71，随后保持副本，完全没有 C72 回执。补领失败发送 `[0,22,0,choice-or-0]`，设置真实当前时间后 5 秒重试。

`plan_automatic` 的 `poll_ticks` 对应原 idle 方法输入时间，context 的 `now_ticks` 对应真正执行时间。轮次 Deadline 与个人 AutoCardDue 均需满足；轮次存在且 Deadline 为零时自动逻辑直接停止，个人非零日期不会覆盖它。`next_automatic_wait_millis` 给出两个门槛的最大值，避免个人失败重试造成忙轮询。

`plan_exit_free` 对应原私有退出补领：只要需要补领，先将 CardLayoutReady 设真，再尝试奖励。失败并不发送 C71 错误，也不阻止原 C42 后续执行。宿主仍需使用统一的 RoomRuntime 和独立卡牌状态，C4/C7 不应默认为卡牌重置点。

`ordinary3_exit::plan_after_card_attempt` 是采用该补领阶段真实结果之后的退出入口，允许未领取状态继续回城，不要求调用者把 `unclaimed_free_card` 伪装为 false。旧 `plan` 仍对尚未处理的免费牌返回边界错误；两个入口都保留未处理结算 `pending_clear` 等原有范围检查。

`NativeOrdinaryThreeCardFlowOracle.Read` 导出 `Game.OrdinaryThreeCardFlow`，24 个真实 Core72/AutomaticCardsCoreAsync/ClaimFreeCardOnExitAsync 调用：12 个选择、8 个自动、4 个退出补领。输入轮次由原 SettlementCardRound 构造，明确标记为冻结输入；完整六房战斗至结算由既有 SettlementOracle 单独覆盖。

成功 C72 返回通过观察原输出流在 `[1,1,...]` 回执实际写出时捕获检查点，原 dispatcher 继续执行 C42。Frames 是该检查点的完整前缀，TailFrames 与 Final 保留后续全部回城输出和最终角色、世界、会话、卡牌及双文档视图。Source 行为未截断、未替换。

独立 Actions 专项：`ordinary3_cards::actual_csharp_ordinary_three_card_choice_timeout_and_exit_free`，输出 `RUST_ORDINARY3_CARD_FLOW_SOURCE_PASS`；源标记 `CSHARP_ORDINARY3_CARD_FLOW_SOURCE_PASS`。禁止本地测试。

后续 `NativeOrdinaryThreeCardCycleOracle.Read` 导出 `Game.OrdinaryThreeCardCycle`：两个档案分别使用正常装备格和满装备格，每档案在同一个源 GameServer/GameSession 上真实完成两次六房清图（总 128 次有效击杀）。每次走原 C46/C69/C70/C71/重复 C71/付费 C71/C72→完整 C42→C1715→下一次 C16。C70 严格要求此前实际 C69；源档案保留 ScrollFrames/LayoutFrames 和两步检查点、实际时钟，专项同时逐帧比较两个真实初始化响应，不直接设置就绪标志。满包保留原免费邮寄成功和付费无邮寄回退失败，不把失败替换为成功输入。

专项 `actual_csharp_ordinary_three_two_entries_preserve_card_receipt_boundaries` 对 16 条 C71/C72 比较完整包、角色、世界、统一会话、卡牌、缓存/持久邮件文档，并验证实际 C16 卡牌重置、旧收据保留、下次入场时间不同，以及回城和就绪保持旧轮次直到下一次 C16。输出 `RUST_ORDINARY3_CARD_CYCLE_SOURCE_PASS`；源标记 `CSHARP_ORDINARY3_CARD_CYCLE_SOURCE_PASS`。这仍是纯计划对真实源检查点的校验，实际 Rust TCP 连续线路由主 agent 另行接线和验证。

卡牌权威位于 `RoomRuntime.cards`。旧计划返回的 `cards` 字段是兼容投影视图，每个成功、失败和静默分支均同步到 `returned.runtime.cards`；宿主 Session 只保留唯一 RoomRuntime。C16 成功路径重置该字段，普通退出、就绪、C4、C7 保留轮次。

教程 bootstrap 的成功采用点也属于 C16 重置：`GameServer.Tutorials.cs` 的 `BeginTutorialIfPendingAsync` 在 C120 内部真实调用 `DispatchAsync(16)`，随后进入共同新图初始化。因此 `room_session::apply_bootstrap` 仅在该成功计划采用时通过 `Self::from(source)` 默认清空卡牌符合源行为；C16 前失败或提前返回保留旧轮次，不能将 C4/C7 的保留规则套到成功教程入场。

源 `SettlementCardRound.Members` 和 `PublishedFree/PublishedPaid` 键实际是 GameSession 引用；角色 ID 只是这个会话当前选择的观察值。C4 更换角色时，引用不变而观察 ID 改变。C7 将 Selected 清空后，以 `0` 明确表示“这个同一会话当前未选择角色”，仅作快照投影，不是物理角色或网络 owner。源快照安全读取 nullable Selected，并立即深冻结。

`OrdinaryCardState::selection_changed(previous, selected)` 提供单会话适配，映射唯一成员与该会话的已发布牌位键，保留所有奖励、牌位所有者、日期和标志。调用者应在 C4/C7 最终选择更新后采用这个投影；多成员轮次超出当前单人准入，明确返回错误且原状态保持不变。`NativeOrdinaryThreeCardSelectionOracle.Read` 导出 `Game.OrdinaryThreeCardSelection`，4 个真实源轮次输入各执行 C4 换角/C7/C4/C7/C4，共 20 条命令；专项 `actual_csharp_ordinary_three_card_round_selection_identity` 比对所有轮次字段及唯一 Runtime 中的同值 Cards，标记 `CSHARP_ORDINARY3_CARD_SELECTION_SOURCE_PASS` / `RUST_ORDINARY3_CARD_SELECTION_SOURCE_PASS`。

同一源档案每次 C7 后额外实际发送 C71/C72，共 16 条无选择命令。源通用 retired-owner guard 只针对 Selected 非空；空选择 C71 走自己的 35 字节失败布局，C72 静默。`unselected_packets(opcode)` 提供这一明确入口，宿主不得强构上次角色或将它当作退役 owner 的三字节错误。专项 `actual_csharp_ordinary_three_card_commands_after_deselection` 逐字节比较 8 条 C71 和 8 条 C72，并保留完整会话和陈旧轮次；标记 `RUST_ORDINARY3_CARD_UNSELECTED_SOURCE_PASS`。

`RoomRuntime::apply_ordinary_selection(previous_selected, character, channel_reconnect, room_type)` 描述固定普通 22 频道 C4 全部持久准备完成后的会话更新；角色参数取真实 prepared 记录，早期 561 等包继续使用自己的真实阶段视图。`apply_ordinary_deselection(previous_selected)` 描述同频道 C7 的会话更新，二者克隆并修改明确字段，保留旧地面掉落、入场时间、旧复活归属、SettlementPublished 和卡牌轮次。宿主可在 C4 最早 Selected 赋值点先改卡牌身份，最终 helper 再次采用同一投影时保持幂等。

共享前置包括 DispatchAsync 清 RoomLoad、序列化 wrapper 清 SeriaEntryTown/SeriaDoorSentUntil，以及 UnregisterOnline 清 SeriaMotion/PotionReadyAt。C4 末尾刷新接受任务、固定登录落点、背包初始化、频道重入 pending、PC 房 buff 与 Town 特权 buff；C7 只执行原 case 的副本/击杀/访问缓存等清理，保留源未清字段。RememberPublicTown 的角色 SQL 写入独立于这些纯 helper；这里只应用其 InLoginRoom 变化，不构造 last_public_town。

同 4 个源档案已加入完整 Selected/Roster、真实物理前后角色、ChannelReconnect、RoomType 和 PostgresUp。变体 3 带非零完整旧副本状态，且每次 C7 前重置药剂冷却/SeriaMotion/旧特权标志，证明两种命令均由 UnregisterOnline 清冷却、C4 在固定原生 MySQL 路径清 Town 特权 buff、C7 保留该旧特权标志、38/1 登录房 C7 不保存物理角色。`actual_csharp_ordinary_three_selection_and_deselection_full_runtime` 对全部 20 条选择/取消选择逐字段强比完整 Runtime，并核对早期身份已更新和末尾一次更新两种相同组合顺序；标记 `RUST_ORDINARY3_SELECTION_RUNTIME_SOURCE_PASS`。
