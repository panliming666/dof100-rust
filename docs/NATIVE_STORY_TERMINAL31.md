# 原普通剧情 N31 终局通知形状

C# dev 74ae40cd4541020277433e20d885d84a08e76d4f GameServer.cs L5446/L5529：
普通 dungeon-clear31/boss-clear31 class0/op31 使用 new byte[1]；只有实际清图逻辑
才能设置 SettlementStarted。L5048另有零怪分支，本小切片不解释它。

真实 C# run51739917156/job159948199035 共158 PASS；原 job9 剧情3145，dungeon3，
前27敌无 N31，最终 map76126 actor429 产生一次 N31 body1，terminal kills28，
started=True、published=False、剩余目标0、rawReady=True，Lv5 XP6604。
因此单个零字节由实际日志长度加源定义证明，不声明捕获到原始客户端网络字节。
不等同于 class1/op31 任务接受。

只读观察严格限定同一普通已加载运行、同一角色、该任务/副本/终局地图/actor、
C39源匹配38B且尾零、started false→true、published始终false；
这些显式观察字段不构成真实权限、可靠角色状态或结算回执。
不生成/发送 N31，不变更任务、清图、经验、奖励、结算或数据库。
