# 原版单账号选角错误及 C7 已有返回列表回执

原 C# GameServer.cs blob6b604b0d86baf13cfe3c87acf36f9ae4d06bd096 L64+ 旧 RegisterOnline 仅角色ID冲突抛异常，不代表同账号第二角色有已知失败回执。旧 C4 未认证 Fail1、长度/名单索引/归属错 Fail20。新真实 C# production commit c41d5c23f6c5c1a65c923b18847d74a495b881c0 GameServer.cs74e57242 L34+ / L3127：按同账号当前活动或pending reservation拒绝新的选择，先于任何持久变更，明确复用 Fail(20)。真实隔离 MySQL run51755394203/job159997859096 51/51 PASS（NativeSingleAccountActiveRoleMySqlRegression/Program.cs blob3291c01d3ae84d7c41272b10221dde691d88f5db L214+），实际 class1/op4失败字节逐次对照 Packets.Fail(20)；真实并发一胜、旧session清理不误释放、C7/C8/C4正常换角色。日志 body3 非完整hex，但实际 fixture 对构造器逐字节相等；原 Packets.Fail(20)=[0,20,0]。现 Rust NativeSelection4Refusal::Rejected20 已支持，不扩展协议错误号，不把任意host错误自动映射为该原码。

旧/新原C7本地源均不读body，清理本session、Selected=null/CharacterList、UnregisterOnline后 class1/op7 Packets.AckU32(0)，再 SendRosterAsync。原 AckU32=(1,u32 LE)。真实 starter run51752406356/job159988107667 83 PASS 两次空C7，ack-return len5后N2 roster；single-account新实际51 PASS多次C7及真实活动角色释放。ACK [1,0,0,0,0] 是源构造器+真实日志长度的窄已知形状，不伪称抓包。

本模块只解析有界C7 opaque输入和已经获得的真实本地0值响应形状（仅观测过的空请求）。现 N2 另行复用，不在这里生成响应、释放角色/账户锁、认证/选择、建立实际在线状态或发送。所有实际session同属、选角代际、并发及持久约束由独立真实host/store负责。
