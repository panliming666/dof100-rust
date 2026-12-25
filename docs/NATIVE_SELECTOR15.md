# 原版普通 C15 选择器观察

- C# dev 74ae40cd4541020277433e20d885d84a08e76d4f，GameServer.cs 4081–4105：
  先处理特殊入口、原版门禁与状态同步，普通分支不读请求体，发 class1/op15
  三字节 `01 01 00`，随后动态 N27（GriefSelectorAsync）。
- 已真实验证的 job9 Lv2 原剧情3145 回归：run51739917156/job159948199035
  共158 PASS。测试源 NativeJob9EarlyStoryOracle/Program.cs blob
  bc31ab948cae83b0f6b8f50d3d47dd47b09c3231 308–309，发送空 C15；原日志
  Town38/2，active=[3145]，先 N561、N342、N21，随后 ack-enter-dungeon15
  body=3 和 dungeon-list27 body=47。精确 ACK 字节来自原源码（真实日志提供长度），
  并非声称抓取了原客户端包。
- 新只读布局保留有界 opaque 请求，仅空请求支持核对普通成功回复形状。
  不提供回复生成、N27 目录、原版门禁/角色/支付/副本选择或入场状态权威，
  不处理特殊模式或推断错误码语义，不发送网络数据。
