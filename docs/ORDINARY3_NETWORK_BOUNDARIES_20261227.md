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
