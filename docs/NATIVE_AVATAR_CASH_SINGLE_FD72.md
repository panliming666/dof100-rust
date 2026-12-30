# F-142：一款普通付费时装（独立候选，尚未真实验收）

固定 C# `fd72e69992bcdf9cf46257469944832420df8a28`，Rust `50fa86dd0aa0315f0328571d7a5c29270068f6fa`。源依据：`CashShopCatalog.AvatarData` 原 120002 号单品、`avatar-option-rules.json` / `AvatarOptionRules.CanPurchase`、`GameServer.CashCart.cs` 及 `GameServer.cs` 的普通 Cera 购物篮、`CharStore.BagReceipts.cs::PlanPurchaseItem`。

限定商品 120002 / 39032，期限 3、4500 Cera、原职业 0/9、属性 0..4。仅单件无附加选择的 ordinary legacy C64 形式，保留源价、独立时装实例和首次空位。有效已有时装按槽排序保留，任何损坏字段、重复槽、容量异常不覆盖。精确本人选中 raw/hidden 及 account-wallet CAS，使用现有原子 `save_native_cera_debit_stage` 扣除已持有的 Cera，不增加钱包或无付款发放，不触及普通资产/其它商品/套餐/期限。已保存后才准备普通 ACK/新时装显示/钱包通知。测试账户及数据全为合成，不访问真实玩家资料。

新增独立 `avatar_cash_purchase.rs`，实际 game.rs 分发与 lib 注册由主控协调另行应用。4 项纯合成专项及一项默认忽略的隔离 MySQL 服务专项待实际编译运行；后者必须使用本轮新专用本地 schema、专用随机凭据，覆盖原子失败回滚、本人/旁角色/他户、旧凭据拒绝。当前只完成固定源码核对及文件格式检查，未经实际 host/SQL/Socket 或 C# 实际响应验收，不增加 F-142 实际完成计数。
