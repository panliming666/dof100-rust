# M2 邮箱钱包候选（F-130 部分范围）

- 源：C# dev 68d38fbd5e2a26e6cbef6a500325a27299ddac1f，`AuctionHouse.cs` HandleMailboxExtractAsync、`CharStore.BagReceipts.cs` ReceiveMail、`CharStore.cs` StageAccountCera、`GameServer.Mailbox.cs` AlignInbox。
- C95 目前只接受整封纯钱包邮件或附件已经全部领取的余额。不会把装备、宠物、材料、玉、司南等附件当成普通物品，遇到不支持的活附件保留整个请求且不变更资产；这仍是未完成的明确限制。
- 角色金币、全账号 Cera 账本、其他同账号角色的 Cera 镜像与领取凭据在单个角色/世界保存边界提交，邮箱头标记在独立文档提交。保存失败不虚报成功。再次提交同一活凭据不会重复发余额。
- 独立原生 TCP/MySQL 与 C# dispatch 门禁包含成功、重复、跨角色 ID、余额溢出、世界写入拒绝、重试和重选。仅代码、源阅读、静态格式化不算该卡片验收通过。
- 待办：C95 完整附件策略；非空 jade/compass 视图；共享拍卖内存缓存与文档保存失败后的完全一致重试通知；批量混合资产、真实事件运行、元数据、满包、断线及所有来源目录。不得将该候选计为完整 F-129/130/131。
