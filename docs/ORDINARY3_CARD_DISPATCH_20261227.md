# 普通 3 卡牌完整调度证据

源固定 C# dev 68d38fbd5e2a26e6cbef6a500325a27299ddac1f。NativeOrdinaryThreeCardNetworkOracle.Read(connection,log,output,prototype) 输出 Game.OrdinaryThreeCardNetwork；Count=4，全部从原 C4、C16、C37、六房 32 次有效 C39、C46、C69、C70建立输入。四组覆盖 C71 金币后的 Adventure 差分、过期 deadline 下 C70 前置自动免费牌、C72 成功 ACK 后 title6539 保存触发器拒绝但继续真实 C42、满包免费邮件确认只清缓存 marker 后真实 C43 Journey 继续使用同 revision 缓存。

Step 调用原 socket 循环的 RefreshDailyFatigue、TracePlayerInteraction、ReconcileTicketProjection、DispatchAsync、HeldSeriaDoor、AltarResult、LoginWait、TownPresence、InitialTownAppearance。既保留全部包，又在每次实际 Write 时 SerializeToElement 冻结完整角色、owner roster、世界及真实 revision、拍卖 SQL 与缓存、唯一 Runtime.cards、Adventure 和 rest。ACK72 写出时另留 goto42 之前的 checkpoint。Setup 包和 128 次真实击杀保留。

原公共后置顺序以 GameServer.cs2343..2393 为准：Core（内部 pre-auto 与 C72→42）→TownRest.Update→Town 恢复卡→post-auto→level100 mail→expert205→Adventure；socket 的外观就绪在其后。ordinary3_card_dispatch 复用卡牌独立存储服务、prepare_exit_after_card_attempt、TownRest 服务和 ordinary3_session::execute_core/finish_core，不把多个原 SaveFile/doc CAS 合成一次事务。C70 的 owner published 标记在 ACK71 真正写成功后采用；退出的 avatar pending 在详细 N2 后、ACK42 前设置；就绪外观的 pending 在全部帧完成后清除。

CardDispatchState 仅包装既有 OrdinarySessionState 与 rest 缓存，卡牌仍只有 ordinary.runtime.cards 一份权威。execute 使用可信 RNG；execute_observed 是受信任目录/Source 测试入口。每次 publication（包括空 adoption）必须先采用 state，再写 wire；失败返回已经存活的 state、caught 或 close_transport，不回滚此前资产/邮件。

本批组合支持普通 3 已准入 solo 轮次的 C69/70/71/72、同场 C43 与空 C1715 就绪。调用者仍保留原命令/世界和拍卖缓存 gate，并负责共享 socket 前置的日期/券投影及其他活动系统；不据此扩大特殊副本准入。独立普通3 C39 继续由既有 ordinary3_session 处理。

Actions 专项 target ordinary3_card_dispatch_transaction，exact test full_dispatch::actual_csharp_ordinary_three_card_full_dispatch_sql_and_publications；marker RUST_ORDINARY3_CARD_FULL_DISPATCH_SQL_SOURCE_PASS。沿用 RUST_CARD_TEST_DATABASE 隔离 schema，必须排在其他 card SQL 后且顺序执行。测试复用既有 card SQL harness，完整连续执行 15 命令，不每步重置 SQL/Runtime。对全部最终值及每帧发布瞬间的角色、世界/revision、Runtime、Adventure缓存、rest、文档持久/缓存双视图强比；N342 比较全部解压字节与协议头，保留 foreign row 和 unrelated doc 守恒。Source 文件上限 512 MiB。所有编译、测试与 SQL 执行交由 GitHub Actions。

现有 family0 在免费/付费领取后额外执行原 SaveRosterRow 格式更新，Selected 不刷新；C72 与下一次就绪必须保留旧 Selected 原串。External 导出保存前后全视图，SQL 连续测试按同一真实 SaveFile 边界提交该外部行，保留 Selected，再逐包/最终强比。rawfalse 的回城使用 plan_stale_selected_after_card_attempt，候选按原 CAS 拒绝，plan_source_selected 直接读旧物品视图，不把当前账号池注入旧 Selected。休息同秒 shortcut 仍按原允许，秒数变化才记录拒绝，旧 Selected 与其他持久字段保留。四组/15 命令/128 击杀数量保持。

同一 family0 另用现有同账号 prototype peer 的原 GrantDungeonLoot 金币1推进持久 gain-gold ledger，保持本 session 的 Selected 和 Adventure 缓存不动。紧接 C71 重复已领取牌时必须没有 N1763/N1765，缓存完全不变；后续付费 C71 改变角色原串时才由原公共后置同步新计数。SQL 连续链重放两个实际外部提交，外部编辑仍不更新本 session Selected。此证据专门覆盖 unchanged 命令的同步门禁，测试组与命令数量不增加。

现有 family1 在自动免费牌后再用原 SaveRosterRow 只更新物理 Name、保持 StateJson 原串，Selected 仍旧 Name，原 raw CAS 必须 true。C72/1715 的 actor 与 Selected 继续旧 metadata，SQL 新 Name 保留；实际角色候选存在时才按原独立提交采用 Selected metadata。新 wrapper 的 metadata_exit 从 source_selected_physical 的原 Selected 规划、用真实 snapshot 作 SQL CAS 权威；同理休息不因 metadata 不同拒绝 raw CAS 或偷换 Selected。逐帧额外核对原 RawMatchesCurrent 布尔与本机精确守卫。四组 15 命令保持，SQL 重放三个原外部提交。
