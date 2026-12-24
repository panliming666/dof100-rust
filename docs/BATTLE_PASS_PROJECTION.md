# 原版普通战令 N1850 / N1851 离线已提交投影（待CI）

原版证据 C#8cb3ad2813c47259f7a8c978f57bdd59d28a4615 的 `GameServer.BattlePass.cs` 5a1c32f0，BattlePassPassBody / BattlePassMissionsBody；Rust71dedae 已真实MySQL v4普通任务XP事务通过。原版 N1850 class0共21B，普通资格byte0=0，等级u32LE@4，XP u32LE@8；余零。N1851 class0共529B，6+6+32真实目录顺序、每行12B IDu16LE@0、countu32LE@4、ready@8、claimed@9、其余0；byte528每周已领≥3。独立 wire 编解码严格长度/保留位、已领须ready、非负原整数及周上限，不重排行；应用层复用真实已提交账号状态的普通快照完整校验以证明实际目录与所有行。

`CommittedBattlePass::plan_ordinary_projection` 只接受独立可信宿主当前同账号、同选角、双版本；不是客户端自报旧请求版本。没有真实当前会话/额外仓储读取，调用方必须确保不使用已被后续事务替换的版本。未初始化、未知、失配、高级或不支持快照拒绝，不产生输出。合法真实no-op的已验证当前状态仍可投影。只生成这两个独立消息体，不实施C1767请求/ACK（由另外的切片负责），更不伪造原N1852等级物品奖励位图、不实现奖励、购买、网络、认证、迁移或新schema。

专项：wire `battle_pass_projection`（2项精确布局/拒绝测试），server `battle_pass_projection`（3项真实Memory/版本/空记录防御）。既有第九独立MySQL v4 contract及实际重启test增加已提交/无变化receipt精确投影，不增加DB fixture/权限或修改真实存档。实际测试尚待统一CI。
