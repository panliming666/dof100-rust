# 原版前期主线 N561 完整快照（只读候选）

限定实证的普通 job9、growth=0、已完成教程、同一已保存角色/账号/realm/revision/selection-generation 观察。支持全量 raw/effective accepted 同为 [3145]、[4873] 或空；拒绝混合、未知、重复、已完成冲突、缺失 readiness 或旧 scope。完整有效完成表中 4873 必须有 3145。本闭域只用于原实证的正常前期序列，不宣称覆盖异常或其他合法主线状态。空列表是已经确认的完整有效空表，不是缺数据默认值。

- C# 原 `QuestCatalog.cs` 74291da6512baf9be7bfac9447f6a397a1b5280f L89–97：先按有效完成、子任务、原职业资格过滤，再去重。这一层不重新计算通用资格；必须由原权威提供完整表。
- `CharStore.QuestCompletion.cs` b812c74f1558baefaf9cdee1e6679e78368ac9a0 L61–71，`NpcQuests.cs` dbb813e8766a0d71b7e3ac47e3475039a910821e L35–42：本例 3145 原 WisdomReady 及无材料 4873 已保存对话旗标分别投影未就绪 1、就绪 0。
- `Packets.cs` 95d9ca89daff35a5d07bf647985a7ee5d35be17d L11131–45：排序 U32 数量，每行 U16 ID、U32 remaining。直接复用 Rust 现有 `ActiveQuest561`。
- `GameServer.NpcQuests.cs` 71ff64092a4747ad648d28fdb37937bdaf408019 L167–173：C33 实际保存后再 N561；`GameServer.QuestRewards.cs` 1da3cff4755d1e1ee5e2d3bffed0614d966e4b7d L129–133：成功 C34 后完整 N561/N342/N21，不自动接下一任务。
- C# 隔离同角色原版 `tests/NativeJob9EarlyStoryOracle/Program.cs` bc31ab948cae83b0f6b8f50d3d47dd47b09c3231，实际 run51739917156/job159948199035 158 项 PASS 涵盖 C31、3145完整实际副本/持久就绪、独立C34、4873第一次接取/错区拒绝/正常C33再C34及重放不得重复交付。Rust test 固定 N561 body 由源码布局和值推导（不是原客户端捕获包）；测试中的 revision 只是相互独立的观察例，不代表实际原版每次写入的 revision。

只读函数不修改角色或任务状态，不发 ACK 或网络包，不发奖，不将 boss observation/C33 ACK/可接任务当作已保存 readiness，不实施鉴权、租约或数据库读取/提交。真实完整同作用域的服务端观察和发布时序仍须由后续原版 authority 提供。

`cargo test -p dof100-server --test native_early_quest561 --locked`
