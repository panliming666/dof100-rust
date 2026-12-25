# 原版 C36 城镇位置请求与无选角拒绝准备体

C36是客户端请求，不是现有 N36 疲劳，也不是 N23/N24 已知角色位置通知。仅离线原版业务前缀/失败准备，无城镇移动、选角/online、实际场景/地图权威、发送、不生成正向ACK。

- C# actual full56 revision345f269c `GameServer.cs` blob6b604b0d86baf13cfe3c87acf36f9ae4d06bd096 L3928–4040：无Selected分支先判，出 class1/op36 `Fail(20)` ([0,20,0]) + raw len≥5首五个字节，否则全五零。选中时len<9直接退出，不通用回错；generic prefix town U32LE@0 / area U8@4 / x,y U16LE@5,7 / 若≥10 direction@9，否则保留session原方向。Rust不推断absent direction，不把短失败回执当有效移动。
- 原 handler 会先检查 LateSeriaDoor、channel-entry replay，然后原版条件Gate（普雷/五陵/专属频道等）、特殊入口/宫殿/剧情/活动。特殊尾字节可能被原 handler 使用（如@16出口NPC）。通用wire parser只保留tail不解释，不声称尾可忽略，不把请求坐标直接变成实际位置。
- `GameServer.TownParty.cs` blob0b653d55a874d78052b947a624cae3ce7426c5e4 `SendTownAreaAsync` 正常实际初始化时 TownBurst 或实际 N23/N24，非通用 class1/C36成功ACK。首期不实现任何正向 ACK、实际 scene 或 map authority。
- 专项 source-derived literal 覆盖9/10B方向、扩展尾往返、短包/过长边界、显式无选择否定body8（首五字节完整才回显）。已知入口/归来坐标用于布局演示，不称为真实C36原始请求抓包；后续 C# post-tutorial actual oracle 可补原始客户端包和实际服务端行为。
