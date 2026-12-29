# 已持有物品31的保护类别

固定 C# `fd72e69992bcdf9cf46257469944832420df8a28`。此前原4输入已证明31的 CategoryRange 为65..120，Native 分类尚未覆盖，不能把 Unmapped 当原 Fail20。此次仅在既有 known_category 增加31；其它未知物品、交易、容量、锁、当前本人、隐藏令牌与原串 CAS 规则保持原语义，没有默认类别回退。

原4输入保留：创建位置锁、重复位置锁、装备锁拒绝、清除位置锁。原 Source4 的历史 Unmapped3/clear1由明确的历史未实现 provider 保留，标记继续表明它是历史边界，不再误称当前生产31关闭。新原源 `--known31` 模式对完全相同的四份输入执行真实 PlanProtection，并调用实际 ProtectionReply/Packets.Fail 导出四个回复。Native 当前分类的 Plan、Next 原串与4个回复逐字节实际通过。旧原源文件及其哈希未覆盖。

另建合法已持有31的原存档，使用原账户/角色创建与 CommitCharacterState；真实 HTTP、C8、C4、C637 后明确检查该道具仍在65格、数量1，再执行6步：位置锁保存、重复位置锁、装备锁拒绝、位置锁清除、重复清除、缺失装备锁清除。实际 Source6 为保存2、拒绝1、无操作3，最后一步仍发送原 ACK268+N251。没有使用契约、发放权益或制造会话资格。

Native SQL6精确核对完整 Selected 原串、账户/角色/世界/文档、当前及兄弟缓存权威；真实 TCP6核对全部原响应、每步物理状态及真实C637后缀。两者实际通过，物品始终31×1，资源清理成功。旧正池 Source10及原4输入内容保持；SQL/TCP仅提取共用测试流程，旧入口仍固定原10与4/2/4计数，新入口固定6与2/1/0，不放宽原断言。

入口：`tools/local-parity/protection-known31-source.ps1` 与 `protection-known31-native.ps1`，默认 Plan。Native严格复用 SourceFixture+SHA256、IncludeTcp、LoginProof+SHA256；旧历史4可选 CategoryFixture+SHA256。纯当前4目标 `actual_fd72_known31_plan_and_replies` 读取 `CSHARP_PROTECTION_KNOWN31_PLAN_JSON`；实际目标 `actual_fd72_protection_known31_sql`、`actual_fd72_protection_known31_tcp`。精确CI仅 `integration/prd-protection-known31-20261230`，固定fd72/NET10.0.100/Rust1.88、受影响strict、当前/历史4及实际Source6/SQL6/TCP6；只上传静态摘要和源哈希，bash两段已本地语法校验。

只把31保护的该窄范围记为新实证；其它契约类别及契约激活、奖励、消费、所有历史损坏档案或全部保护业务都没有据此宣布完成。
