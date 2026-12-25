# 原版 C26/C235 已有成功响应的只读形状核验

C# dev89c2ae9 `AuctionHouse.cs` blob780cb92b04089696f2e6acab72382880d9a606cc L7449–7470 原构造器仅在 CommitDisassemblyWithPieces 真实成功后：[1,输入数量 u8,输入槽逐u16原序,list0,reference u16,奖励行数量u8,奖励逐行(slot u16,item u32,granted u32)]；C235额外实际gold u32和machine durability u32。原 CharStore.Disassembly.cs49b3df33 约L84/114要求奖励1..255、item≠0、grant1..Int32.MaxValue；多个grant可以同slot/template，随原序保留，grant不是最终余额。真正全包 N13另发。

本实现只解读已经提供的响应字节，要求和原请求的槽/数量/list/reference精确匹配，检查已知长度和grant shape；没有任何成功编码器、准备ACK、网络发包、实际回执授权、资源删除或奖励。机器字段仅描述包中的值。源中其他失败与特殊分支不在此范围。专项测试使用源推导人工字节（无真实C26/C235 handler捕获）；不把测试数值当作实际到账/真实奖励或库存规则。

## 已实测的 C26 边界（追加证据）

C# 实际 run51747056018/job159971075310，47bb985d 的 `tests/NativeAccountFixedDisassemblyMySqlRegression/Program.cs` blob e4cee3898684beae26e6ca551dfc2e93b326361d，16/16通过。实际发送 `Frame26(9)` 固定10B `00 ff ff 0b 00 00 00 01 09 00`；真实 ACK26 28B，测试核 echo 和每行长度，实测2条grant符合3037/slot367数量5..10、10158124/slot374数量1。实际装备删除、账户池单次入账、N13完整固定行、跨角色C4读取、重放不重复和满池失败全不变均通过。日志中 tuple奖励被序列化为 `[{},{}]`，随机具体数量与ACK原始hex未记录，不能重构实际报文。新增Rust测试枚举6个源码规则一致的候选值验证解析，不宣称其中任何一份是实际抓包。后续打印匿名字段的C#提交需实际运行后再补精确证据。

## 实际新手装备 C26 原始 ACK 证据

C# isolated MySQL run51752406356/job159988107667，实测整套83 assertions通过，commit158f3aed729aa0e3671a7abb4713ef384bdc2e4a，NativeJob9StarterDisassemblyOracle/Program.cs blob91dbd3a682db266c6924802819f9effb06623562。真实教程完成后 Lv2，原肩甲400180181（rarity0/耐久32）通过C19首次卸到装备栏9，C36进入40/1，真实C26请求10B与旧Epic fixture同形：00FFFF0B000000010900。实际日志明确原始成功ACK hex 0101090000FFFF026F01DD0B0000090000007101931D9A0001000000，逐奖励报告3037×9(slot367)、10100115×1(slot369)，世界revision24→25；装备删除、N13真实行、无role mirror、replay不发第二次、真实兄弟角色及新打开store读取相同账户池均实际验证。Rust新增专项直接读真实日志ACK（不是外部真实客户端抓包），保留既有普通5..10候选范围测试。观察到9并不意味着业务固定9；不新增发奖/库存写入或任何协议生成。
