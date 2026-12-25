# 原版 DGN3 C46/C42 免费翻牌的独立状态观察

实际 C# 158/158 脱离真实客户端的合成 MySQL oracle run51739917156/job159948199035，原版 job9 raw grow0 的 Lv5 DGN3 终房76126：C46 前 EXP6604、金币0/空背包；后 EXP7972、仍金币0/空背包，raw `story_clear_entry=639337771115529329` 与同一 `pending_story_cards.card:639337771115529329={item:35903,gold:1132}`。C42 后实际金币1132、格9含35903×1；之后 C34 raw 保留 entry、true dungeon_reward_receipts 同 key，pending 已消失。此为一次真实随机结果，不固定物品/金币抽样。

源 `GameServer.StorySettlement.cs` e6d43ae1 L58–84/94–126：真实终房/开始未发布/原 entry，预等级冻结 round，然后同一次实际 clear commit 写 story_clear_entry 和 pending card；`GameServer.StoryCards.cs` f6f25f6d L16–62/65–89：保存确切 item/gold，按同一真实 UtcTicks key 消费，真实 bag 或原 mail recovery。 `GameServer.AutomaticCards.cs` 9e1a61fe L17–35：实际 level5 gold [850,1150] inclusive，免费/付费独立 draw；`DungeonRewards.cs` 2b0835a2 L12–31 原普通有名装备限制。不复制完整原资源、不重建随机 pool、不猜 item 35903 固定出现。

`GameServer.StoryCardMail.cs` 71beed75 L16–55/70–132：实际无法入包才可保留 mail queue 并原子登记 gold+receipt；共享文档实际邮件 marker 去重后，再确认 role queue；因此 source 可存在 role queue + matching already-saved mail，不能派第二份邮件。该 full-mail 分支本次 DGN3 oracle 未实际触发，测试只检查源码支持的合成状态形状，不证明实际满包、真实发信或持久化。

`NativeDgn3FreeCardObservation` 仅接受 independently observed source item、普通 gear proof、原版 job9/raw0/Lv5、真实原 entry clock、scope 及完整初始 pending 形状。后续观察精确同一个 source/entry/role/map，根据真实 pending/true receipt/role queue/已观察 matching mail/实际 bag delta、相应金币值区分四种描述。只支持这次原版角色的 base equipment bag (9..40)，不设置或分配 slot、不证明今天背包、满包条件或实际授权；输入必须是该次实际前后事件、不是任意后来状态。Unknown/OutcomeUnknown 或任何矛盾均拒绝，不盲重试；role gold 上限 i32 检查只用于已领取观察，不能误拒原本合法尚未领取的 pending。内部 run stamp 不是源 UtcTicks。无 RNG、SQL、角色资产、邮件、实际凭证、auth、ACK 或 wire。

独立测试：原实际单次 C46/C42 shape、source gold bounds、raw same key、full-mail queue/文档两阶段描述、重复观察无状态改变、错误 scope/entry/role、未知结果/false receipt、错误金额/双发和 overflow。待实际 CI。
