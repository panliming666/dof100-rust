# 普通 3 完整派发与独立保存边界

固定权威为 C# dev `68d38fbd5e2a26e6cbef6a500325a27299ddac1f`。这里只增加组件、实际源派发证据和装配契约；宿主路由及数据库服务由主线接入，核心通过不代表完整网络路由已通过。

## 源入口与证据

`NativeOrdinaryThreeNetworkOracle.Read(connection, log, output, prototype)` 输出 `Game.OrdinaryThreeNetwork`。16 个 family 每组先走实际 C4→C16 普通3→C37，再实际完整 `DispatchAsync` 执行 C39 首报/复报及 C43 金币、装备首报/复报，共96条命令。等级包括1、10、17、69→70、99→100、100和49/59副职业升级边界。C43新增地面项标记 `InjectedGroundAuthority=true`，为受信任服务端地面权威夹具，不冒充本轮C39随机生成的物品；C39的 `ObservedLoot` 则为实际随机掉落。

每条命令记录实际 SQL `PhysicalBeforeRow/PhysicalAfterRow`、`BeforeWorld/AfterWorld`、`BeforeRevision/AfterRevision`，运行态 `SelectedBefore/SelectedAfter`、`RuntimeBefore/RuntimeAfter`，完整 `SourceOwnerRoster`，`AdventureBefore/AdventureAfter`（含实际 `ChallengeMasteryLevel`、`LastMasteryExperience`、挑战缓存与刷新时钟），`MailboxBefore/MailboxAfter`，实际活动和拾取规则、时间范围及原始 `Frames`。

`PublishTrace` 由源会话的观察流在每次实际写帧之后采样：保留完整原帧以及当时物理角色、Selected、世界 revision、房间和冒险团缓存。这是观察，不替换源派发方法、SQL保存或随机数。原默认活动配置保持原样，不把活动可见性伪设为关闭。

## C39先后关系

`GameServer.cs` C39：合法首次敌人先更新 Kills、任务/冒险团相关源处理，生成地面项并发 N38；之后低等级 `CharStore.AddExp` 经 `SaveRosterRow→SaveFile` 保存，满级走 `CreditMaxLevelAdventure`；重新从 store 读取 Selected 和名单，然后 N37、可能的 N19；再登记 RoomKills/KilledByMap；本房首次击杀才抽耐久并经独立 `CommitCharacterState` 保存，成功才发耐久N14。房间完成、事件与任务钩子继续其后原逻辑。

经验保存抛异常时，之前N38与地面/击杀运行态已经发生，尚未登记房间已死集合；复报不等同于成功命令的幂等重报。耐久 `CommitCharacterState` 保存异常被该方法捕获并返回 null，已保存经验、N38/N37与已死集合保留，耐久N14省略，完整派发后置仍继续。两项不是一个原子事务。

真实Socket另有必须保留的边界：`GameServer.cs::HandleAsync` 的命令while在256行await完整Dispatch；未捕获AddExp异常到达外层catch后退出循环，finally注销在线角色，client释放关闭。故经验故障后的N38前缀可以观察，原连接不继续接受复报，也不额外生成Fail39。`ReadFailures` 中经验类第二条明确标记 `DiagnosticContinuationAfterCaughtException=true`：这是夹具主动捕获原异常后直接再次调用原Dispatch，仅用于证明前次没有登记已死集合，不能当作真实socket继续收包证据。耐久、资产Grant和Journey内部捕获故障则真实保留会话。

## 完整派发后置

`GameServer.cs::DispatchTestSerializedAsync` 在 Core 返回后依序 ObserveTownTitle、UpdateTownRest、普通场景相关恢复、活动计时；跨100先 `EnsureLevel100MailAsync`，副职业等级变化再N205，然后共用 `SyncAdventureAfterCommandAsync`。C39/C43都使用该同一源后置方法，不存在教程专用的冒险团后置分支。纯装配可复用 `adventure_session::after_tutorial_command`，但必须比较实际完整派发帧、角色、邮箱和缓存后才开放范围。

默认活动实际值随 Source case 导出；已启用且尚未实现的活动不能悄悄丢弃。Journey是C43核心内独立文档保存，先角色资产再Journey再ACK；不挪到全派发尾部。跨100邮件同样按原文档和角色保存边界处理，不并入C39经验/耐久的一次大事务。

## 可用纯API及失败源入口

`ordinary3_network::after_core(snapshot, committed_row, OrdinaryNetworkContext)` 只生成 Core 正常返回之后的后缀；context 带可信 now、原 before、更新后的 runtime、源缓存、邮箱视图、当前owner、opcode、guild、Core实际更新的mastery缓存和Arad到期时钟。返回角色、globals、缓存、独立邮箱候选及后置帧。到期Arad刷新、跨日或其它未覆盖条件继续保持单独准入；不把已有普通3有效帧后的错误换成全事务回滚。

`combat_save_boundary(..., CombatSaveBoundary)` 按 `ExperienceRejected/WearRejected/Committed` 返回真实存活的角色、world、runtime、已发帧、`core_completed`，并分别给出经验和耐久候选。经验拒绝只覆盖源AddExp的低于100路径：前缀N38保留，后缀不执行，耐久候选为None（源尚未抽耐久）。耐久拒绝则使用已提交的无耐久变化结果，Core后续及完整派发后缀继续。该纯适配用于服务按实际SQL结果逐阶段推进，不代替真实数据库执行，也不允许从客户端包选择掉落或磨损随机数。

`NativeOrdinaryThreeNetworkOracle.ReadFailures(...)` 输出 `Game.OrdinaryThreeNetworkFailures`：exp/durability各role/world两处真实选择性SQL触发器，4个family共8条失败/后续复报命令。触发器只匹配目标角色的exp或durability字段变化；不会提前误伤源冒险团写入。耐久维持原Random.Shared，从实际C4/C16/C37和六房可达清怪路径中搜索到真实保存尝试，不强制随机结果或伪造杀怪。独立MyISAM审计表只观察已触发而随业务InnoDB回滚消失的尝试；结束删除该审计及触发器。Source原保存路径、异常捕获和派发代码不变。

Actions专项 `actual_csharp_ordinary_three_full_dispatch_mail_expert_adventure_and_pickup` 比对96条完整源命令，标记 `NATIVE_ORDINARY3_NETWORK_CSHARP_PASS`。`actual_csharp_ordinary_three_experience_wear_independent_failures_and_replays` 比对8条真实SQL故障及复报，标记 `NATIVE_ORDINARY3_NETWORK_FAILURE_CSHARP_PASS`。两项使用 `CSHARP_AUTH_SOURCE_JSON`、ignored和512MiB读界，全部编译/运行留给GitHub Actions。

`ReadPickupFailures(...)→Game.OrdinaryThreePickupNetworkFailures` 再记录6个family/12条实际完整C43命令：金币/装备各角色写失败、world写失败及Journey文档失败。资产失败保留未拾取地面项并发Fail22，关闭故障后同key再次领取才写资产；文档失败保留已写资产和Picked标记并发成功ACK，随后同key不会重试丢失的Journey事实。正活动组通过实际 `Activities.Update` 仅启用389并导出前后调度；角色/世界失败组保持源默认值。完整派发的1765/冒险团缓存按原顺序比较，不把Journey失败吞成整条C43失败，也不遗漏成功金币增加之后的挑战HUD。

对应专项 `actual_csharp_ordinary_three_full_pickup_asset_and_journey_save_failures`，标记 `NATIVE_ORDINARY3_PICKUP_NETWORK_FAILURE_CSHARP_PASS`；强断言12命令、4资产拒绝、2文档拒绝但角色成功、6次实际资产增加、2次已拾取重报，并要求真实后置挑战1765证据。

## 文档读取/类型错误的另一条中断路径

`ReadPickupLoadFailures(...)→Game.OrdinaryThreePickupLoadFailures` 增6条真实SQL文档、真实C43完整派发案例。原C4/C16/C37成功后，将实际auction-mailbox原记录保存为JSON null、Mails=null、NextId错误类型、Journey=null或Journey.Power错误类型，并清掉该GameServer的缓存以要求原 `EnsureAuctionStateAsync` 真正读SQL。正389调度、地面项及两种已授予资产均为明确输入。原资产Grant和Picked赋值已经完成，文档载入/访问抛异常，ACK43前无帧、完整派发后置未执行、坏文档保留。

这与 `SaveAuctionState` 捕获写异常后返回false并继续成功ACK不同。`abort_pickup_document_load(grant)` 只在已成功角色/世界Grant且确有Journey调用意图时，保留已提交资产和Picked运行态，返回空前缀与 `close_transport=true`，不退还资产、不改写坏文档、不执行后置。服务应把文档load/纯计划错误与实际CAS保存错误分开捕获。显式保存JSON null是 `Some(Value::Null)`，与缺省文档行 `None` 有不同语义，后者才可默认新建。

专项 `actual_csharp_ordinary_three_pickup_document_load_failure_retains_assets_before_close`，标记 `NATIVE_ORDINARY3_PICKUP_LOAD_FAILURE_CSHARP_PASS`，强比较6条已保存角色/世界与Picked、全部空帧、未更新Adventure/Shown和原错误文档；Source组件捕获异常以留证，原HandleAsync真实处理该未捕获异常后关闭连接。

## 实际宿主服务装配

新增 `store/ordinary3.rs` 使用根通用 `save_native_world_stage`，分别提供经验、耐久、资产、冒险团保存；邮件文档使用独立 `commit_auction_document`，随后角色marker再单独保存。真实尝试SaveFile时worldrevision必须增加，即使满级经验已封顶而值未变化。未尝试分支不开SQL。经验直存不执行switch清理；磨损与邮件marker按原Commit路径执行runtime固定材料视图、清理后再落物理行。

`ordinary3_session::execute_core(store,state,context,clock,publisher)` 是同步std生产核心服务接口，直接接现NativeHost同步网络；不新增运行时。生产函数自行抽可信系统掉落，只在XP/N37已成功发布之后才抽耐久。Core返回之后，宿主按源顺序执行automatic翻牌等钩子，再调用公共 `finish_core` 处理邮件、205、Adventure后缀。已有 `execute` 和 `execute_observed` 保留无automatic范围的完整组件对照；后者仅接实际Source结构化掉落与合法磨损输入，网络不接受客户端选择掉落或磨损。

调用者持有共享command/world gate、在线owner gate和共享auction cache门，输入当前共享world视图；其它owner成功写入之后不能继续拿socket长期旧globals/revision进行CAS。`OrdinarySessionState` 中RoomRuntime是唯一运行态，未另建翻牌状态；auction是共享缓存的视图，`None`是尚未载入，revision0加默认文档是已载入的缺省行，显式JSON null仍是坏文档。Root负责门和共享缓存的实际game接线。

publisher接收owned `OrdinaryPublication{stage,state,packets}`，应先采用state再按序写包。空包 `PickedAdopted`/`KilledAdopted` 也是必须采用的阶段：资产与Picked先于Journey，dead集合先于磨损。直接发包失败立即结束后续SQL并close；C46的N32经SendToSession捕获失败是例外，随后仍冻结/保存，到下一个直发结果才中断。经验SQL错误同样保留已发N38再close。明确拒绝的磨损保存继续房间/后置，Journey保存任意false继续ACK，文档load/类型错误则在已提交资产后close。Outcome包含最后存活state、close信号和源内部捕获的保存失败阶段；不把这些阶段包成一次原子事务。

后缀按邮件文档→角色marker→N99→副职业205→冒险团保存/发布推进。挑战mastery guard先采用、挑战list在全部1765之后采用；1337发布时仍是旧progress缓存，随后采用，1331则在RememberAdventure之后发布。这些状态会随每个publication回调交给宿主。长期跨日、到期Arad及当前准入排除的活动/服务保持独立处理，未因此扩大准入。外部SQL已修改selected而原_file重新加载、Selected仍旧的混合态尚需额外源场景，不能把同进程gate当成跨进程证明。

新真库 `tests/ordinary3_session_transaction.rs` 使用 `RUST_ORDINARY_TEST_DATABASE` / `dnf100_ordinary_rust_`，两exact串行可共享已初始化schema：`actual_csharp_ordinary_three_session_publish_save_mail_adventure_source_order`（96条完整派发，SQL回调验证N38早于XP，全部物理/世界/revision/邮箱/缓存/帧），标记 `NATIVE_ORDINARY3_SESSION_TRANSACTION_PASS`；`actual_csharp_ordinary_three_session_sql_failures_partial_commits_and_disconnects`（26条实际源SQL/load故障与N38/N37发布断开2条），标记 `NATIVE_ORDINARY3_SESSION_FAILURE_TRANSACTION_PASS`。全部候选等待Actions，未运行本地测试。

非Dungeon不进入staged execute：`guard_only` 对DGN3 Town/Roster/DungeonSelect保留C39 silence、C43先查unknown-key Fail22再阶段silence的原顺序，返回core包后宿主仍执行TownRest/Adventure等共用post，不能强关或提前结束整个dispatch。`ReadGuards→Game.OrdinaryThreeNetworkGuards` 导出18条实际Core零mutation及完整Dispatch独立证据，专项 `actual_csharp_ordinary_three_non_dungeon_guards_key_order_and_no_mutation`，标记 `NATIVE_ORDINARY3_NETWORK_GUARD_CSHARP_PASS`。

## Selected 与物理 SQL 分离

`ReadSelectedBoundaries→Game.OrdinaryThreeSelectedBoundaries` 提供6组24条完整派发：10级、100级各自覆盖原Commit已修改钱包但会话仍持旧Selected、正固定池3033×23、两者同时存在。C39低等级AddExp在N38后取当前FileDb行计算并保存经验；满级先以旧Selected记账号经验；之后两者都在源FindCharacter点刷新Selected。角色公式输入只准入同身份/职业/等级、仅钱包与固定池视图不同的子集，不把任意旧职业或任务状态当成已覆盖。

源Selected中的固定12行属于运行时视图，SQL物理inventory保持剥离；经验直存从physical候选计算，Source Find/Commit返回点使用 `selection_switch::source_selected_runtime` 恢复视图。磨损没有真实变化时不覆盖Selected；磨损真实提交、拾取提交成功后才采用对应返回视图。通用 `inventory::runtime_row` 会过滤旧背包记录，不能代替这个返回点。

`ReadPickupSelectedBoundaries→Game.OrdinaryThreePickupSelectedBoundaries` 单独提供7组14条C43首报/复报，前面没有C39刷新旧Selected。实际源应发Fail43/22并保留physical资产与房间状态，而不是把旧钱包写回或把会话关闭。原 `CommitCharacterState` 在 `CharStore.Gifts.cs` 使用StateJson原始字符串CAS，值相同的空白、转义或属性顺序变化也不等于匹配。C43复用 `ordinary3_card_session::selected_matches_current` 的精确projected视图字符串条件；C39 AddExp不以这个条件阻挡fresh读取。

这两组每步额外导出 `RawMatchesCurrent`：直接比较原 `_file.Characters` 当前行与Selected的StateJson字节串。跨语言SQL夹具只有在这个真实源判定为true时，才把fresh输入换成Native对应编码；false输入保留旧串，禁止通过JSON规范化将失败条件适配成成功。另有原SaveRosterRow保留缩进、escaped gold键且值不变的两组，以及同号peer原Commit使0池→正池而Selected不刷新的一组。旧physical视图只用于受限公式准入，提交仍严格匹配当前projected原串，绝不接受physical原串作为成功OR条件。

对应真库exact为 `actual_csharp_ordinary_three_session_selected_wallet_and_fixed_pool_authorities`（24，标记 `NATIVE_ORDINARY3_SELECTED_AUTHORITY_TRANSACTION_PASS`）与 `actual_csharp_ordinary_three_pickup_stale_selected_rejection_keeps_socket_and_assets`（14，标记 `NATIVE_ORDINARY3_PICKUP_SELECTED_TRANSACTION_PASS`）。比较源revision、完整帧、实际physical与逻辑Selected、冒险团缓存，并强断言正池不落物理包。候选是否通过以Actions报告为准。

## C46 与 UI 的独立服务

`ordinary3_settlement_session::execute_core` 将N32复活先发布；之后冻结唯一RoomRuntime.cards并采用SettlementPublished，再独立保存AddExp。经验保存失败保留早N32、已发布标志与卡牌抽取结果，关闭连接，无合成C46 ACK；重复C46不第二次给经验。成功后按源发34/37/35/561/342/36以及条件包，返回后由宿主继续automatic与公共后置。传入可信UTC tick与秒，Elapsed在原抽卡后、AddExp前采样，独立保存耗时不倒灌到这个字段。

原 `OrdinaryThreeSettlementOracle` 的每步 `RevisionBefore/RevisionAfter` 都直接查询SQL；32条真库专项比较真实源增量，不凭是否eligible猜测一次写入。源variant15的旧Selected钱包由fresh AddExp保留，variant14的真实world触发器失败保留会话发布状态，variant11验证早N32。另有N32失败点观测尚未抽卡或保存；实际源会捕获这次失败，继续冻结和保存，再在下一次直发结果处中断。

`actual_csharp_ordinary_three_card_ui_service_requires_no_sql_authority` 在取得可信snapshot后，将world/accounts/characters/documents全部权威表临时改名，再执行C69/C70 core。20个原源case比较全部包、owner发布集合、3次受信任抽卡输入与实际8秒deadline，并证明没有任何SQL读写。这是Core只读证据；过期automatic领取仍属于宿主wrapper阶段，不因UI core通过就声称完整派发已覆盖。标记 `NATIVE_ORDINARY3_CARD_UI_SERVICE_TRANSACTION_PASS`，与32条 `NATIVE_ORDINARY3_SETTLEMENT_TRANSACTION_PASS` 共用隔离schema串行运行。

## 原流 IOException 的真实保存边界

`NativeOrdinaryThreeSettlementPublishOracle.Read→Game.OrdinaryThreeSettlementPublishFailures` 在原六房清怪完成后，通过真实输出流抛IOException而非替换保存方法。10条Core C46：低等级N32/34/37/35、满级未转职N34/37/35、满级已转职N34/37/35。N32写失败由原SendToSessionAsync捕获并标记/关闭传输，C46仍完成抽卡和EXP提交，随后N34在已失败传输上抛错；其余失败发生在独立EXP/满级账号经验提交之后，已冻结卡牌及Published保留，成功写出的前缀逐字节核对。满级未转职按原 `AdventureMastery.Eligible` 规则不增加荣誉经验；满级已转职实际 `MasteryBefore`、`MasteryAuthorityBefore`、`MasteryAfter`、`MasteryAuthorityAfter` 分开记录：N34失败尚未更新显示缓存，N37在原SendAsync投影时已更新缓存，随后即使写失败也保留；N35失败亦保留这个缓存。专项 `actual_csharp_ordinary_three_settlement_original_transport_failures_keep_prior_commits`，标记 `NATIVE_ORDINARY3_SETTLEMENT_PUBLISH_TRANSACTION_PASS`，断言1次被捕获N32失败后继续保存，以及9次直接结果发送失败的已提交状态。10条均保留独立经验保存。

`NativeOrdinaryThreeNetworkOracle.ReadPublishFailures→Game.OrdinaryThreePublishFailures` 提供6条10级/100级实际full Dispatch C39：N38失败前没有EXP保存；N37失败时EXP已提交但dead集合尚未登记；耐久N14失败时EXP、磨损分别完成独立提交，dead集合已登记。耐久维持原Random.Shared，最多64个全新原会话寻找真实变化；不把抽样结果注入源。每条直接采样失败后的SQL/revision、Selected、runtime、冒险团缓存与成功帧。未捕获异常使原Socket停止，不将夹具外层捕获当作还能继续复报。专项 `actual_csharp_ordinary_three_original_transport_failures_keep_each_prior_save`，标记 `NATIVE_ORDINARY3_PUBLISH_TRANSACTION_PASS`，分别比较0/1/2次真实源保存和全部存活状态。

实际缓存列表使用原 `ChallengeRows/FeaturedChallenge` 当场经Packets编码的 `Challenge1763` 表示导入测试缓存，避免从外部提交之后的world重建旧缓存。该字段只作为可信测试输入和结果比对，不是生产向客户端回放的响应模板。

## 旧拾取凭证不是新领取 CAS

`DungeonRewards.cs::ReplayedDungeonReceipt` 对Selected中已有的key，重新查询当前FileDb同id/owner；当前仍有key才返回当前角色，当前缺失则null。它不再次授予资产，也不要求旧Selected的StateJson与当前原串一致。新领取仍使用严格CAS，二者分别处理。

`NativeOrdinaryThreeReceiptOracle.Read→Game.OrdinaryThreeReceipt` 的9组18条先通过实际C43赚取凭证，再明确注入“旧地面运行态尚未Picked”的可信服务端恢复输入。随后原Commit修改钱包或删除当前key、原SaveRosterRow仅改缩进，另有正固定池和活动389组。源原方法决定返回当前角色或Fail22，SQL角色/world均零二次写。服务在原返回点采用fresh logical Selected，当前没有key则保留旧Selected并Fail22；不把任何旧凭证当作可覆盖当前钱包的候选。

源金币分支还保留一项细节：重放返回的fresh钱包高于旧Selected钱包时，即使本次没有新资产，原代码仍调用Journey Pickup。活动389组直接证明该独立文档更新一次，随后真正Picked重报不再记事实。Doc revision、Shown、原始帧均直接采样比较；这项组件活动输入不扩大宿主factory master-off准入。专项 `actual_csharp_ordinary_three_existing_receipt_resolves_current_row_without_new_grant`，标记 `NATIVE_ORDINARY3_RECEIPT_TRANSACTION_PASS`。原3030首拾后，再由原Commit增加该堆叠或移动槽位的两组，证明即使没有第二次授予资产，当前可见tuple不在旧GetInventory列表时仍按源发ACK、Ground39、最终N14和N53；当前key已删除即使有可见delta仍Fail22。只有请求key已在Selected中时才允许该旧bag差异进入只读返回规则，新领取继续严格CAS。物品N14复用完整RepairCatalog和已有槽位属性编码；其它元数据变化仍保留单独准入。

`adventure_sync_needed(before,row,cache,opcode,now)` 同时用于纯after_core与服务finish_core。原34/39/42/46及任务force集合继续同步；稳定C43/69/70/71/72/1715不因其它权威写入提前发布挑战。Receipt第9组先原击杀/首拾建立缓存，再原Store额外授予17金币形成新账号事实；实际C43已Picked重报保持旧角色/缓存且无1765，随后实际C39已死复报才force发布1765。两步角色/world不再写；SQL与纯suffix均逐源比较。

## PRD production base-three wrapper candidate

限定无剧情地图的普通3路由：TCP Core C39/42/43/46/69/70/71/72 与空 C1715 共用真实庞大状态和全序独立保存服务。宿主跳过这些命令既有 `post_dispatch` 以避免重复休息及外观。其余命令在前后检查真实牌局到期，空闲超时在同一全局 command gate 下单独调用 Automatic 核心，不模拟 C1715，也不运行 Adventure/休息后置。C42 补领免费牌再走真实退出，C72 ACK 后复用退出服务；剧情地图、特殊地图、组队及不同目标地图不在此候选。普通3 的 C16 仍只接纳 Town，不能宣称其它入口重选的 fallback 已完成。

专项 `host_tcp::actual_source_ordinary_three_cards_native_tcp_and_idle` 由 Source 的 `EntrySeed` 物理初始记录构造独立 MySQL，真实发出登录、选角、移动、32次原地图击杀、结算及牌界面；两个家族分别实际手动翻牌/重复/付费/C72 与仅经空闲到期自动领取/C42。对随机结果直接读 N35 并核对实际源牌池、原金币范围、真实 MySQL 层资产及二次请求不重复，检查 C72 ACK 在 C42 前，空闲自动不运行冒险团后缀。该验收是生产 TCP 实际通过候选门禁所需证据，不是所有 Source 随机帧的逐字节对照；原17个 focused exact仍保留。尚未验收时不得计交付。

### 后继 F043/F046 边界验收

原 GameServer.cs C16 在 `Dungeon` 且普通3不属于 Conquest、Luke、Ruby 特殊续关时静默拒绝，不能走到后面的 `ClaimFreeCardOnExitAsync` 或再次扣疲劳。真实普通3 结算未开C69/C70牌页时直接C42才执行原免费补领并先发C71再发回城ACK42。新增 `BoundaryCases` 从原独立SQL角色真实32击杀构造每个家族；记录帧送出前的物理行、world revision、mailbox、牌局、会话cache。原 idle 的生产时间入参允许显式控钟；失败用真实 world UPDATE trigger 拒绝资产保存，MyISAM观察表仅在测试保留实际SQL尝试（1），失败无帧、无资产、冻结牌局仍保留，`AutoCardDue` 比原实际保存失败采样晚5秒；早一tick不执行；到点重试只发布真实奖励；重复 idle 不重领。

`full_dispatch::actual_csharp_ordinary_three_card_direct_exit_and_idle_retry_boundaries` 逐帧及状态比较；`host_tcp::actual_source_ordinary_three_card_exit_and_idle_retry_real_tcp` 从同一个原预C4 SQL初态走真实TCP普通3和MySQL，验证直接C42补领、Dungeon C16静默、无命令的真实idle失败尝试、早一毫秒不领取、到点后真实core帧/资产及不重领。两者不覆盖特殊地图C16续关、真实客户端UI或组队；旧18 exact不删除。

## F-044 满包翻牌邮件重登边界
原 C4 先发 SelectBurst，再采用 Town，TownBurst 在 Ozma 后、fragment/area 前调用 DeliverStoryCardMailAsync。Rust staged C4 复用既有独立 ResumeMail 服务（文档提交、角色确认、报警独立），只放行已实现的 pending_story_card_mail 持久键，不扩大其他未迁移状态。测试从原满装备格预 C4 实库角色、真实六房32击杀出发，分别在文档 INSERT/UPDATE 和角色队列确认失败注入 SQL trigger。C71 成功意味着已预约金币/receipt，而非必然邮件已送；同牌重复不再写。实际断开并创建新服务端后通过 C4 重试，文档已提交时使用持久 marker 只确认角色，未提交时仅补一封；再次重登不重复金币/邮件。核对物理库存、金币、原卡 receipt、文档 revision、附件物品/数目、N99/城镇序列。C95 领取附件由资产专项负责，本项不冒称已验证 C95。
