# 原版 C36 城镇位置请求与无选角拒绝准备体

C36是客户端请求，不是现有 N36 疲劳，也不是 N23/N24 已知角色位置通知。仅离线原版业务前缀/失败准备，无城镇移动、选角/online、实际场景/地图权威、发送、不生成正向ACK。

- C# actual full56 revision345f269c `GameServer.cs` blob6b604b0d86baf13cfe3c87acf36f9ae4d06bd096 L3928–4040：无Selected分支先判，出 class1/op36 `Fail(20)` ([0,20,0]) + raw len≥5首五个字节，否则全五零。选中时len<9直接退出，不通用回错；generic prefix town U32LE@0 / area U8@4 / x,y U16LE@5,7 / 若≥10 direction@9，否则保留session原方向。Rust不推断absent direction，不把短失败回执当有效移动。
- 原 handler 会先检查 LateSeriaDoor、channel-entry replay，然后原版条件Gate（普雷/五陵/专属频道等）、特殊入口/宫殿/剧情/活动。特殊尾字节可能被原 handler 使用（如@16出口NPC）。通用wire parser只保留tail不解释，不声称尾可忽略，不把请求坐标直接变成实际位置。
- `GameServer.TownParty.cs` blob0b653d55a874d78052b947a624cae3ce7426c5e4 `SendTownAreaAsync` 正常实际初始化时 TownBurst 或实际 N23/N24，非通用 class1/C36成功ACK。首期不实现任何正向 ACK、实际 scene 或 map authority。
- 专项 source-derived literal 覆盖9/10B方向、扩展尾往返、短包/过长边界、显式无选择否定body8（首五字节完整才回显）。已知入口/归来坐标用于布局演示，不称为真实C36原始请求抓包；后续 C# post-tutorial actual oracle 可补原始客户端包和实际服务端行为。

## 新手装备分解前实际 C36 NPC 场景报告

C# isolated MySQL 真实 run51752406356/job159988107667，NativeJob9StarterDisassemblyOracle 83 assertions PASS，commit158f3aed729aa0e3671a7abb4713ef384bdc2e4a/Program.cs blob91dbd3a682db266c6924802819f9effb06623562 L229–233：原10B 请求 town40/area1，保留当前 X/Y/dir。原日志已确认前一场景38/1 X450 Y234 Dir5，随后实际 DIAG op36-set-area 为40/1 X450 Y234 Dir5，实际 N23 13B、N24 16B、C36 NPC11分解场景及后续C26均PASS。源fixture+真实日志导出完整请求字段 28 00 00 00 01 C2 01 EA 00 05；本轮未获得原请求直接hex捕获（日志仅trace artifact路径），不伪称raw抓包。现 TownArea36Request 原prefix/optional dir/opaque tail已足够，本次只增加该输入测试，不新增decoder、正向C36 ACK、场景/地图权威、真实传送/分解或发送。真实角色移动与原NPC资格由以后独立实际事务保障。
