# 原版普通剧情 C37 加载完成的窄消息准备

- C# actual full56 `345f269c`，`FreshRoot/GameServer.cs` blob `6b604b0d86baf13cfe3c87acf36f9ae4d06bd096` L4946–5003：C37 主 handler 不读取 body，原接受 DungeonSelect/Dungeon、当前角色及非零地图/副本；普通路径实际进入 Dungeon，将匹配当前地图的 PendingRoom 写入 LoadedRooms 并清空，发送 class1/op37 Ack，再发送 class0/op30 五零。特殊玩法有各自分支，不能套用此前提。
- 实际独立 MySQL `NativeQuestObjectWalletMySqlRegression`（run51731867659 job159922549806），原版任务3425、副本61、地图76330与76331两次空 C37；真实成功断言与日志 ACK 1B、N30 5B，加原版构造器确定 01/0000000000，不是完整原始抓包。
- 本实现只闭合已实际观察当前同账户、角色、任务、副本、地图、普通路线连续且 PendingRoom→LoadedRooms、清空 PendingRoom、DungeonSelect→Dungeon、真实加载确认后的空 C37。其他 body 源语法未解释，保留有界原字节，并不准备成功。其他实际 C37 分支及重复 Dungeon 加载仍未覆盖。
- 类型是描述性输入而非授权、真实状态或提交回执；只准备按源顺序两条消息体。不会改变任何会话、房间、地图、疲劳、怪物、任务或奖励，不连接、不发送，不声称实际客户端运行。没有把任务3425实测等同3145。
