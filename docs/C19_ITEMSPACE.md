# 原版 C19 离线报文及移动适配合同

## 固定 C# 源证据

基线 `82ec3bfa2c704d9dbb184a14351f211502e08284`，FreshRoot/GameServer.cs blob `7c04ddd7085f635830de1bf83435630a6d2bb121`：
2779–2787 只接受28B；1243–1273 读取字段，1319/1346 发送 class1/op19 的失败/成功；1995–2052 两位置装备交换及自动槽选择，2055–2137 同一背包移动。Packets.cs blob `e5233d51aad6734d7289f45e4ffb5f06d28c0104` 11690–11708 的 ACK/失败构造。
C# 接收层按 opcode 分发，客户端 class 在该证据中未见独立约束，不推断其验证或鉴权语义。

| 请求偏移 | 大小 | 观察到字段 |
|---|---:|---|
| 0 | 1 | 原始 source list |
| 1 | 2 | source slot |
| 3 | 4 | source code，物品模板，0 / MAX 表示空 |
| 7 | 4 | count |
| 11 | 1 | 原始 destination list |
| 12 | 2 | destination slot |
| 14 | 4 | destination code |
| 18 | 4 | destination stack（本适配未使用） |
| 22 | 4 | actor（本适配未使用） |
| 26 | 2 | 未读、不透明原样保留 |

多字节小端。成功 ACK 11B：1、原始 source list、u16原始 source slot、u32实际 move value、原始 destination list、u16实际 destination slot。已知普通移动失败9B：0、u16错误2、原始 source list、原始 destination list、u32原始 source code（保留MAX，不归一化）。其它路线/通用失败报文未复刻，畸形请求不生成此 ACK。回复仅消息体，不计算校验或生成完整帧。

## 离线适配入口

- `UnverifiedFrame::inspect_move_itemspace` 检查方向、opcode19 及28B，未认证帧仍是未认证帧。客户端 class 不凭空指定。服务端 `ServerBody::MoveItemspace` 使用 class1/op19，继续要求既有普通未压缩扩展字节边界。
- `C19Service::execute_trusted` 不是直接网络 handler。调用者、当前会话角色、已展示原始角色 revision 及完整位置身份，必须由独立可信上游提供。禁止仅由模板code构造独立实例或用最新版本快照自动重试。原始 code 仅与可信完整身份的模板比较；实际仓储 CAS 及完整实例/栈量/锁校验仍执行。
- 仅0→0同原生背包与0↔3/17单个已支持称号400330062（actor13）路线。普通同背包复用已验证 NativeMoveService；穿戴复用 NativeWearService、独立可信资格批准。自动装备第二槽MAX时只允许已知称号模板及固定 actor13；自动脱下由真实已提交操作决议实际空槽，非客户端猜值。显式穿戴交换允许空背包格在前；成功回复回显原始源位置和实际目的位置。
- 只有存储返回真实成功 receipt 才生成成功消息体。明确失败返回固定普通错误2与内部错误，不返回其他账号快照；结果未知返回独立 CommitUnknown，不生成成功或失败应答，不自动重试。暂未支持的 list/路线不伪造成功或普通错误应答。36/37晶块别名、仓库、宠物、装扮及其他装备未接入。

## 实测及不足

`ba0b7f4b8bc82077030f8ea599af64da8ea9d9ba` Dot 云端 Rust 1.100.1 通过全量125项测试，其中新增3项 wire、7项 service；fmt、Clippy -D warnings、release 和六项既有 CLI 自检均成功。覆盖精确长度/字段、保留原始尾、方向和响应标志、错误回显、双独立实例/旧版本/跨账号、自动穿脱的 resolved slot、锁及无确定结果的提交不返回 ACK。无生产玩家数据。

仍未实现实际客户端通信、传输认证、完整装备属性与资格、其他协议消息（包括 C# 后续 N13/N14 同步）、MySQL。此合同不能据以声称原版客户端兼容或可玩。
