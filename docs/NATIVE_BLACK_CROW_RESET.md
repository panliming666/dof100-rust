# 原版黑鸦 Weekly/Solo 三迷宫与 Fosha 冷却重置（纯模型）

C# Gitee !22 融合分支 6477b78 的实际依据：
- BlackCrowRoutes.Pvf.cs cb9fd39a2099062bc1594f569e4770e80956e532：100000521 与 100002663 同样30个坐标、单向出口（包括非相邻 warp），各三套实际地图。Fosha 位于(10,1) index21，weekly 为100001864/100002089/100002124，solo 为100003924/100003959/100003994。首图/boss真实地图保留，不生成随机迷宫，不处理每日/Guide/Squad。
- BlackCrowRun.cs b41f603c6fd5bca403439ec06bfa1509ff395af5 original Route/CanMove/InTime，真实1500秒（严格 now<StartedAt+1500s）；GameServer.BlackCrow.cs21a6ec69a28003a52275b011607c16c322fd9f8f 原模式0=Weekly、6=Solo，队伍1–4/solo1。
- BlackCrowRun.Rescue.cs721e018cde4a5ad456739940f1ee322ef8658c0b ResetCooldown 只限 Weekly/Solo、对应本次迷宫(10,1)、时限和每角色本次重置一次；GameServer.CrowRescue.cs2d13680bdd797f4b64d096ffa548272b1b815d16 当前已选角色及账号、同run/dungeon/party、Dungeon phase、SpecialKind11、已缴费且开放、进入时间不少于启动、未settle、成员完整同地图，死亡仅拒请求者。mode0 须由真实 clear 允许；solo6 own ready map == current 可在首杀前重置。
- 实际 C# tests/NativeBlackCrowSoloSkillResetMySqlRegression/Program.cs4c5535f66a86c8e2ef2456b6da8c59d17106d15f 核实有向路径8步、C37实际 loaded map、solo首杀前允许、死亡/未加载/重复拒；真实双角色 party before clear 拒/after clear允，并验证不改变 durable role/计数/结算。此处引用原始行为，不复制网络包或支付实现。

Rust 仅 `BlackCrowRoute` immutable (dungeon,mode,maze) 与实际30-cell directed relations查询；`BlackCrowResetRun` 纯 synthetic trusted roster 的一次性决定（每角色每run），不连接任何 actual payment/current game/combat 数据。完整成员观察提供 trusted run/party/current selected owner/phase/paid open/map/settlement/load/clear/alive 证据；拒未知/错run/owner/revision/dungeon/party/成员/时间/未加载/未清除/用过。原 C# party postclear 分支没有独立 C37 marker 条件；本纯模型只适用**请求者可信已加载场景**，不声称原版对异常未加载状态的额外拒绝规则，其他成员不需 C37 marker/存活。非正常前于启动的时钟样本拒绝，普通可信样本精确100ns ticks边界，不以剩余秒的显示舍入判断。PartyId0仅支持单人原 fallback，非真实 party 创建。

成功只标记本合成 run 决定已用、checked revision+1，输出 typed decision；不运行技能/重置/消耗、真实C1853 wire、怪物死亡、费用、掉落、发奖或持久化。角色外部认证/真实付款与清除证据权威须后续集成另审。专测所有六张 route variants/180真实地图唯一性、实际8步/单向关系、模式/maze拒绝、solo首杀前、party清除与每角色一次、错误状态/成员不全/未缴费/死者/未加载、同map/当前run要求、1500秒前一tick允许/等于拒、version overflow不改变。
