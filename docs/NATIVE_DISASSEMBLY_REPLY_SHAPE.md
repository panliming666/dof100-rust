# 原版 C26/C235 已有成功响应的只读形状核验

C# dev89c2ae9 `AuctionHouse.cs` blob780cb92b04089696f2e6acab72382880d9a606cc L7449–7470 原构造器仅在 CommitDisassemblyWithPieces 真实成功后：[1,输入数量 u8,输入槽逐u16原序,list0,reference u16,奖励行数量u8,奖励逐行(slot u16,item u32,granted u32)]；C235额外实际gold u32和machine durability u32。原 CharStore.Disassembly.cs49b3df33 约L84/114要求奖励1..255、item≠0、grant1..Int32.MaxValue；多个grant可以同slot/template，随原序保留，grant不是最终余额。真正全包 N13另发。

本实现只解读已经提供的响应字节，要求和原请求的槽/数量/list/reference精确匹配，检查已知长度和grant shape；没有任何成功编码器、准备ACK、网络发包、实际回执授权、资源删除或奖励。机器字段仅描述包中的值。源中其他失败与特殊分支不在此范围。专项测试使用源推导人工字节（无真实C26/C235 handler捕获）；不把测试数值当作实际到账/真实奖励或库存规则。
