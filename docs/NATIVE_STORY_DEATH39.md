# 原版普通剧情 C39 38B 请求观察

C# `GameServer.cs` actual full56 345f269c blob6b604b0d86baf13cfe3c87acf36f9ae4d06bd096 L5075–5166：多种特殊玩法先走各自处理；普通路径要求 Dungeon、body至少4B，读 actor LE u32@0，后续实际当前地图怪物表/重复/ushort边界等门禁才允许动作。日志读取 u16@4 的 owner wire field，但不能视为账号/授权身份。普通成功是动态 N38 等消息，没有独立成功 ACK39，本实现不生成任何响应。

真实 C# `NativeJob9EarlyStoryOracle/Program.cs` feature fab0f33c77b8cf735027952de274942ff15e7121，run51739035423/job159945370163：普通3145地图76121，actor402/403/404/405 的源请求均为38B，actor u32 LE 加34个零；对应真实逐怪 progress PASS，402真实重复无二次奖励 PASS。该轮后续终局断言失败，不能当作完整场景成功。这里仅解析该38B封闭字节形状与正u16 actor候选，保留任何尾部字节；零尾标记也是观察，不是怪物死亡证据。

`GameServer.QuestObjects.cs` blob93698f8a48c97dc82c6f6252b29f4448b17e4b25 的原 IsObjectReport 形状为 len≥70、u16@4=FFFF、bytes6..35均0、byte37=1，原3425 actual `NativeQuestObjectWalletMySqlRegression` run51731867659/job159922549806 74B code109001851 实例。这与38B actor报告明确不同，形状合法不授权对象动作，未实现对象处理。

不伪造死亡、怪物权限、场景/房间、经验、掉落、奖励、N31/N38、网络消息或实际状态。其余原版C39形状不作通用重构。
