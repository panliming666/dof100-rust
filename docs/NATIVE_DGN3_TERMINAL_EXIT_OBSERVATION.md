# 原版普通 DGN3 终房 C42 回城前结算分支的描述观察

原 C# d0a159e `GameServer.StorySettlement.cs` e6d43ae1 L20–32、`GameServer.cs`74e57242 L6256–64：ordinary story 当前 Dungeon 终房、SettlementStarted && !SettlementPublished 时，原 C42 先内部尝试 C46；若仍未发表成功，拒绝回城并保留本次战局。N31 只开始结算，不是原 C46 提交或回城条件。CommitStoryClear L116–118 对同一实际 entry UtcTicks 已提交不再次结算；也不能因此推断已经发布。既有 terminal/C46 predicate 用于验证当前真实原角色/终房/当前观察、entry 和记号；不另造 EXP/完成条件。

源 L6268 与 `GameServer.AutomaticCards.cs`9e1a61fe L136–197、223–226：已发表的普通结算尚无免费选牌时，C42 调用原 helper；helper true 才产生已领取状态，失败会保留已保存 pending。但 C42 不要求此 helper 成功才继续原回城路径（不同于 C72 L6160–64）。本纯观察区分未尝试 C46、已观察仍未发表/同 entry 已提交但未发表、已发表后的免费牌机会、观察到延迟领取可继续原处理路径、已有领取无新牌。任何 Unknown/OutcomeUnknown 不能伪装已成功返回。源真实 claim 后 flag/index 与真实 source card phase 必须一致；复用已证免费牌观察，不填入任意 slot/item，不生成新 RNG 或回执。

范围只限实际普通原版 3145 已接受/ready/未手交、原终房 76126；没有 early/retreat/特殊副本、没有目的地/协议、没有 auth/online、没有 host/数据库/真实结算/自动发奖/回包。NoPublishedCard 仅表示尚无发表的 session 牌观察，不意味着所有 durable pending 均不存在。内部 run stamp 不等于真实 UtcTicks。

实际 C# 158/158 source run51739917156/job159948199035 已验证明确 C46 成功随后 C42 真实领取/回城（其中一次原 free card 35903×1、gold1132）；未实际验证 C42 隐式 C46 保存失败及 full-mail 等分支，此处仅按确切源码验证合成描述。新测试复用已有终房原 route，并核验 known pending/free/committed 分支、未知/不同 realm、旧 entry、未开始及未 ready，未执行任何业务 mutation。待实际 CI。
