# 教程 C120 入口之后的 C37 加载缺口

本批恢复 `C120 → BeginTutorialIfPendingAsync → C16` 的首批入场响应及 `DungeonSelect` 会话状态。实现提交 `e49584e6d0508621a51ec18c6bc8588097b8b25c` 已在 [Actions 52048608562](https://github.com/panliming666/dof100-rust/actions/runs/52048608562) 全部通过并合入 dev：15 项指定测试各实际执行1项，完整 TCP 为186组历史档案、203次进城、34619帧。本文件记录后续 C37/C45 及教程运行开发项；这些路由仍待实现。全部编译、测试、数据库和网络回归均在 Actions 执行，本地仅源码读改、格式化和证据读取。

固定对照为 `panliming666/dof100` 的 `dev` 提交 `68d38fbd5e2a26e6cbef6a500325a27299ddac1f`。以下文件位置均相对于 `100CN/02-开发源码/精灵的诗歌/src/FreshRoot/`。

## 现有状态与下一条真实命令

`GameServer.Tutorials.cs:67` 的 `BeginTutorialIfPendingAsync` 在同账号已选角、`Selected` 或 `Town`、教程未完成时，先发 `1:15 [1,1,0]`、`0:27 Z(47)`，再实际调度 C16。C16 完成后是 `DungeonSelect`，已发地下城资料、N28/N29、疲劳和 N120；这不等于已经完成加载。

当前 Rust `apps/native-host/src/game.rs` 已有 C120、`tutorial_runtime` 和 C143 路由，尚无 C37 或 C45 分支。C37 是进入源服务器 `Dungeon` 状态的下一条命令。它沿用 C16 已选中的地下城、地图、角色和入场时刻，不重新选择路线，不再次支付入场费用，也不重新扣除教程疲劳。

## C37 的入口边界

源入口是 `GameServer.cs:4984` 的 `case 37`：

- 先执行 `DispatchCoreAsync` 的通用当前角色归属边界。保留旧角色引用的过期会话会收到对应命令的 `Fail(20)`。
- `CurrentPlayer(s)` 必须成立，阶段必须是 `DungeonSelect` 或 `Dungeon`，且 `MapId`、`DungeonId` 都非零；否则发 `1:37 [0,20,0]`，结束此次命令。
- 该 case 没有请求体长度或内容检查。应以真实 dispatcher 对照确认空体和额外字节均按源处理，不自行增加载荷格式。
- 普通单人教程使用通用分支。祭坛、灵魂之冢、冥灵之塔、命运抉择、精灵森林等会先走各自加载器，不属于教程首轮接线范围。
- 重复 C37 在 `Dungeon` 仍通过边界，仍会发送完整通用加载响应；不能改成只回 Ack。回到名单或城镇后的迟到 C37 则不能把会话重新切回副本。

## 普通教程的响应顺序

`GameServer.cs:5042–5063` 的基础序列如下。`1`、`0` 分别是 class，而非 opcode 的一部分。

| 顺序 | 响应 | 原方法或输入 | 动态内容 |
|---|---|---|---|
| 1 | `1:37` | `Packets.Ack()` | `[1]` |
| 2 | `0:30` | `new byte[5]` | 五个零字节 |
| 3 | `0:19` | `SkillPacketFor(s)` | 当前角色、职业、等级、已学技能及有效契约 |
| 4 | `0:1361` | `SendSwitchInventoryAsync` | 当前技能切装视图；空选择也有三字节，见 `GameServer.SkillSwitch.cs:14` |
| 5 | `0:120` | `S100LogBytes.TownOp120Noti` | 原始通知模板；与 class1 的黑名单响应不同 |
| 6 | `0:36` | `FatiguePacketFor(s)` | 当前已保存疲劳余额与上限，不能再次扣除 |
| 7 | `0:3` | `S100LogBytes.DungeonOp3` | 模板 `[1..3]` 写当前角色 U16 ID |
| 8 | `0:172` | `S100LogBytes.Town172` | 原模板 |
| 9 | `0:174` | `S100LogBytes.Town174` | 原模板 |
| 10 | `0:528` | `S100LogBytes.Town528` | 原模板 |
| 11 | 条件 `0:474` / `0:473` | `SendPcRoomBuffAsync` | 移除旧网吧等级；RoomType128/129 对应1249/1250，到期为下一次中国06:00 |
| 12 | 条件特权增减 buff | `RefreshPrivilegeBuffAsync` | 依源阶段、地下城范围和特权状态；18条教程路线不在该方法的 active 地下城范围 |

之后仍有其他源钩子：`SendSpecialDungeonPeersAsync`、`AntonLoadedAsync`、`CompleteNativeTutorialRoomAsync`、`ResumeStoryObjectAsync`、`RepairOnBreakAsync` 和死亡状态恢复等。普通新建教程角色的分支大多为空，但实现不能把当前无副作用误写为所有已准入存档都无副作用。

新增原输入应至少导出 `S100LogBytes.DungeonOp3`。其他静态模板已有入口资源可复用，技能、疲劳、切装和条件 buff 应用现有动态生产器或对应源规则生成，不能保存某个角色的整条加载 trace 作为生产响应。

## 会话与持久副作用

`GameServer.cs:5018–5041` 的顺序需要保留：

1. 仅第一次从 `DungeonSelect` 加载、且地图与当前角色仍有效时，调用 `_store.NoteEliteDeployment(s)`。`AdventureElite.cs:208` 会检查精锐小队分组、已加载阵容、角色归属等；教程通常无对应分组，但其一般分支能够保存冒险团部署记录。
2. 阶段改成 `Dungeon`。若 `PendingRoom` 的地图等于当前 `MapId`，把该 `(X,Y) → MapId` 写入 `LoadedRooms`，随后无论是否匹配都清空 `PendingRoom`。重复加载不能清空已有的其他房间记录。
3. 调用 `NoteTeamBuffsLoaded(s)`，记录当前入场的已加载队伍效果。它依赖 C16 的 `DungeonEnteredAt`，不能在 C37 为每次重发生成新入场时间。
4. `RoomLoad` 只用于收发计时，首次消费后置空；不能把这个日志对象变成业务放行凭证。

`GameServer.Tutorials.cs:78` 的 `CompleteNativeTutorialRoomAsync` 会在非7115教程的 boss 房检查已杀敌人，并可能设置 `Op31Sent`、`SettlementStarted`、保存 `tutorial_finished` 和发送 N31。当前18条路线首房都不是 boss 房，因此新角色首个 C37 不会凭空完成教程；后续 boss 房加载与重发仍要覆盖该钩子。

`CharStore.DevilService.cs:172/239` 的自动修理在 `Dungeon` 有真实写入：激活且未超过次数的服务可修复已损坏穿戴件或装备快捷栏，更新角色耐久及账号服务使用次数，并发服务状态和物品差量。普通背包损坏物品不能触发该服务。若未来宣称 C37 对齐全部已准入服务存档，必须包含该事务与响应，不能只实现新建角色的十条基础包。

当前 `TutorialRuntime` 已记录地下城、地图、房间、当前/回城位置、`PendingRoom` 和背包初始化状态。后续还需载入房间集合、可信入场时刻或等价 run 标识、击杀集合、`Op31Sent`、结算/死亡标志及 buff 载入缓存。C16 的 run 身份要延续到 C37/C45，避免重复载入制造新奖励周期。

## 药剂实网验证的准确前提

`GameServer.cs:4087` 先调用 `HandleTutorialPotionAsync`。该方法要求：阶段 `Dungeon`、当前有效角色、教程地下城、请求体恰好 `00 26 00 00 00 01`；7115还要求 `Room==2`。其他教程可在首房加载完成后满足房间条件。

提前在 `DungeonSelect` 发同一个 C143/38 并不只是无响应或拒绝。药剂处理器返回 false 后，通用 C143 仍可调用 `MarkCutsceneSeen(38)` 并回 `[1,0]`。`CharStore.Cutscenes.cs:31` 明确把38与药剂视为同一领取回执；提前探测会使后续进入 `Dungeon` 时显示“已领取”，而没有新药剂。前后加载边界测试必须使用独立 fresh fixture，或显式核对这一源副作用，不能污染真正领奖用例。

真正领取时，`ReceiveTutorialPotion` 应把8474道具及38回执一起保存；失败保持回执未消耗。普通教程新栈发 N916、合栈发 N14；7115发完整背包 N13。重复领取只回 `[1,0]`。单项计划/事务对照通过与完整 `C4 → C120 → C37 → C143` 实网链通过应分别记录。

## 到7115第三房的额外路径

7115的药剂需要 C45 到 `Room=2 / MapId=53129`。源 `GameServer.cs:5579` 的 C45 要求当前角色在 `Dungeon` 且地下城/地图非零。7115的专用分支按请求首字节1、2、3选择原 `DungeonRoom2_Op29`、`DungeonRoom3_Op29`、`DungeonRoom4_Op29`；更新房间/地图，清空本房击杀集合，发送 `1:45 [1]`、N29及当前N36。原分支不以第二字节定位7115房间。

`OrdinaryPartySelection` 明确排除教程，因此不能把普通副本的清怪/相邻检查擅自套到7115专用路径。其他教程用 `SpecialRoomAt`/目录房间定位，保留已杀怪与已加载房间后的 N29 重访模式。房间移动后客户端再次报告 C37，通用加载批次应可重发。实际客户端如何获得并发送过门请求仍需后续战斗/交互链回归，不能以手工会话字段跳房代替已打通客户端流程。

## 最小开发清单与验收

| 优先级 | 开发项 | 具体交付与证据 |
|---|---|---|
| P0 | C37纯计划及路由边界 | 新加载计划复用现有session事务载体；记录body忽略规则；无角色/过期归属/错阶段/零地图返回源Fail20，不发布阶段变化 |
| P0 | 基础加载批次 | 导出并固定DungeonOp3；按上述顺序动态生成19/1361/36及条件PC buff；角色ID、contract、日期和其余字节与真实C# dispatcher比较 |
| P0 | 当前run状态过渡 | 首次与重复C37、PendingRoom匹配/失配、LoadedRooms累计、C7后迟到加载；SQL失败时角色/账号和会话阶段均不提前发布 |
| P0 | 18路线的首房源码及TCP回归 | 16普通职业加2条EventOnly路线；真实执行C4→C120→C37，不直接把阶段设成Dungeon；核对完整响应和存档 |
| P0 | 普通教程药剂实网 | 优先job9等非7115路线：fresh前提、真正C37、C14338首次/重复/满包/锁格/合栈/故障重试，检查8474与回执同事务，另测提前C143的源通用回执行为 |
| P1 | C37已准入高级状态 | 活动自动修理及次数、非空切装、PC等级变化；精锐部署与条件完成钩子按照实际可达存档逐项补齐，不以fresh矩阵代替 |
| P1 | 7115与目录房间移动 | C45专用原模板/通用目录、重访N29与PendingRoom/C37联动；到Room2后完成药剂实网；将门控与战斗/死亡报告另立范围 |
| P2 | 战斗及教程结算 | C39/C43/C40/C41等、完整清怪/拾取/教程完成、退图与奖励幂等；这部分仍是后续范围 |

上述验证全部经 GitHub Actions 的隔离schema、真实C#源调用和Rust真实TCP执行。初始目录来自原 `tutorial-data.json` 与 `NativeTutorialMetadata` 的实际导出；该静态读取表只能证明路线/房间定义，不证明加载或药剂链已经通过运行回归。
