# 冒险团原版账号进度组合读投影

NAA1 已校验普通完整已归一化账号观察，只提供其真实9个进度输入与NAC1挑战字段；本桥接不另建权威、读取角色镜像或接受单角色代替完整同账户 roster。须一致 realm/owner/world/roster/account revision、rules generation、当前描述性角色及 role revision/selection generation。逐项检查每个角色属于该完整观察。当前角色缺失、版本冲突、重复/foreign角色、缺失或不完整 roster 拒绝；显式空 roster 对当前角色投影同样拒绝。然后复用既有 domain 原版 TeamProgress 算法。只有后续真实单owner事务可证明这些读观察来自当前实际账户/角色，不将此纯接口当作选择、登录、权限或授权，不写账号、不发奖、不发包。

原版 CharStore.Adventure.cs 0401b34151fa296c4ea684fe28107cf349c3e588 L85–99 TeamProgress 使用全 owner roster，不使用 collectible member过滤。GameServer.Adventure.cs f4602c3235c095c9bfbf403729af6dbd4a286306 L178–205 读取原当前TeamProgress、比较旧值，再决定是否发原更新或全profile。现 N1337 wire native_adventure_progress1337.rs 已独立实现，只能在真实来源验证后使用，不在本桥接生成原网络数据。

实际原C#隔离 run51776314820/job160065171839 158项通过：C46前 world54 6604→1981；C46后 world55 7972→2391；C42 world56 仅随机金币975挑战变化、XP/Team仍7972→2391（自动翻牌原op71观察，并非独立手动C71实机）；C34 world57 9640→2892；C34 world60 10258→3077。组合测试复用同真实归一化42字段合成观察 fixture 和已验NAA1 gold候选，不伪造真实Rust账户、源角色revision或原数据库raw。
