# 普通3结算与翻牌原调用清单

固定原参考 `dev68d38fbd5e2a26e6cbef6a500325a27299ddac1f`；本地仅源码/格式化/git，实际导出与验证使用 GitHub Actions。

基础六房的 `IsStoryDropRoom` 为 true，但 **`IsOrdinaryStory` 为 false**，因为没有 active quest route。因此 C46 走原普通结算分支，而非 `CommitStoryClear` 的一个事务。由 `NativeOrdinaryThreeSettlementOracle.Metadata(prototype)` 实际调用原判定导出验证，不能把两者合并。

| 顺序 | 普通3 C46 实际行为 | 依赖与保存边界 |
|---|---|---|
| guard | Tutorial 分支之前单独处理；普通3需 SettlementStarted、未 Published、有 Selected/Account | 原 C46没有独立 ACK；提前/重复静默 |
| free revive | ReviveClearedParty | 已在 C39 的最后清场可能完成；不能再扣复活币 |
| account | 标记 Published 后 RecordAdventureDungeon | 非推荐地图也须读取原挑战是否匹配；不是“无原任务所以无账号账变” |
| progress | RecordSettlementProgress→PlanQuestAndTitleClear→PetProgress.Grow | 无 accepted/无 entry pet 的基础子集可零变；有宠物必须按真实本局 serial/paid fatigue 成长 |
| counter | RecordDungeonClear(3) | 原只计 Oculus/Fiend，3直接返回原行，无一次副本计数写入 |
| events | RecordEventClear→pass/tree/Journey/weekly/activities | 各有原开关/地图/本次entry去重；battlepass 可记无复活/高评分，不要求 recommended |
| cards | EnsureCardRound | 免费装备与付费装备均为原 named card eligible pool 的均匀抽取；金币是按抽取时角色等级 `[level*170,level*230+1)`，先冻结后才加通关经验 |
| XP | OrdinaryClearBasis=ClearExpFor(3,diff)*3；ClearExperience | 冒险团等级、HasRewardGrade20%、BlackDiamond5%同一基数相加；summer fruit×3、assault×1.5、Joann×2按各自原条件；满级个人0但账号加basis |
| guild | GuildClear | 公会次数/经验与跨10级提示有独立写入/响应，不能只发结算界面 |
| publish | N34→N37→N35→N561；升级时N19/N21；末N36 | N34 elapsed为原本局entry到当前UTC毫秒夹取i32，rank为请求offset10；N35须完整64个奖励组及付费4000，不可用静态空模板 |

`Metadata` 原始出口包含100等级的真实CardGear/Excluded/CardPools、五难度原ClearExp/Basis与冒险等级0..100调用结果、28个真实SettlementCardRound抽样，以及原Packets.PlayResult/ClearReward的非零输入输出。没有重新解析/编辑PVF，也没有替换原随机算法。

后续 C69空体才置ScrollReady并ACK；C70要求ScrollReady/Published/Dungeon/空体，置LayoutReady、首次启动8秒共享Deadline，N70仓位疲劳+N261操作。C71形状一字节card<4或两字节kind<=1/card<4；free/paid回执与owner表独立，paid花4000，通知按真实增量N14/N71。请求重复不得重启动画（PublishedFree/Paid每viewer跟踪）。

免费牌保存失败时原有普通3 full-bag fallback：`ReserveStoryCardMail` 同回执记金币和pending_story_card_mail，再投递auction-mailbox并确认队列。C42及新C16在冻结旧局信息清除前补领；否则8秒自动翻只在Dungeon阶段运行会丢奖励。任何新实现须保留背包失败、mailbox失败、确认失败的实际分段与重试，不把原独立提交伪称一个原子保存。

原基础3即使已杀首领但未收到C46，`PendingClearOnExit` 也为false（此谓词仅对IsOrdinaryStory等独立路线补结算）；C42不能凭“普通3已开始结算”擅自自动补C46。已Published但免费牌未领则仍按ClaimFreeCardOnExit路径。现有 ordinary3_exit 的 pending_clear/unclaimed_free_card 明示边界，待本块真实计划恢复后连接。

## 当前纯计划与源专项

`ordinary3_settlement` 已以实际326248B源元数据实现均匀牌池、非零N34/N35完整正文、基础clear经验、C69/C70及viewer翻牌发布缓存。`ReadUi` 的20例原Core轻量专项与整副本 `Read` 的16档真实512次左右击杀流程分开，前者不假称实际已结算，不增加完整副本Source开销。

`plan46` 的首个范围是基础六房、无accepted目标/entry pet/guild、活动Master关闭、无opal与独立药剂剩余charge。`ClearBoosts.fruit`按原已消费效果保留；当前输入里reward-grade/diamond的百分数分别读取原perks。Source上下文会直接导出这些谓词，不从空world字典推断配置关闭。已有公会、活动、宠物、任务路线仍须各自原清场计划组合；本块未扩主机准入。

基础C46先免费复活、置Published、冻结round，之后`AddExp`或满级账号经验写入。world-trigger拒绝时原SaveFile异常会留下已改的session/cards，保留此前N32；没有N34，也没有虚构Fail20 ACK46。`plan46.store_ok=false`显式表达这项失败结果，candidate/Globals单独交宿主持久化，`requires_save`保留满级饱和值仍调用原保存的语义。旧selected的stale金币不盖掉当前SQL角色：普通AddExp读取当前物理行再刷新Selected；满级独立账号credit不刷新旧Selected。

整副本源专项逐步保存Before/After physical/selected/world/runtime/cards/mailbox、真实异常类型、缓存冒险等级、perks/药剂/活动/公会谓词及原帧。C46纯专项对32个首次/重复命令、等级提升/满级/评分99与255、未清/已发布、过期selected及真实trigger分支逐项对照；N34的实际elapsed须在同一原dispatch时钟窗口内。
