# C# 基线通用帧与普通消息体证据

仅审阅 `panliming666/dnf100-cn-mysql` [c60393f](https://github.com/panliming666/dnf100-cn-mysql/commit/c60393f52f06608bb9000e37d9c4d2b1e8f386e1) 的下列 C# 源码文件；未采集真实客户端流量，未连接网络服务，未复制第三方未明许可源码或二进制。Rust 实现独立编写，测试 fixture 由观察到的基本字段规则构造。

## 帧范围

来源：`100CN/02-开发源码/精灵的诗歌/src/FreshRoot/Wire.cs`，blob `6e610a271266187d03a488b20fa6a59389164621`，方法 EncodeServer、DecodeClient、ReadClientFrameAsync、ReadServerFrameAsync（49–140 行）；PutU16/PutU32 与对应小端方法（159–174、196–209 行）。

| 偏移 | 长度 | 字段 |
| --- | ---: | --- |
| 0 | 1 | class 原始字节 |
| 1 | 2 | opcode，u16 小端 |
| 3 | 4 | 含头总长度，i32 小端 |
| 7 | 4 | 不透明完整性字段 |
| 11 | 2 | sequence，u16 小端，仅原样读取 |
| 13 | 0 或 3 | client 头结束；server 额外三字节 |
| 13 或 16 | 可变 | body 原始字节范围 |

Client 头 13 字节，server 头 16 字节，总长上限 1,048,576；方向由可信静态测试调用方传入，不从帧内容推定。解析早于分配，借用原字节，无完整帧复制；负数、小于头、超限立即拒绝，截断报告所需总字节，前缀模式保留多帧后缀，严格单帧模式拒绝尾部。通用 envelope **不校验 class、完整性字段、序号或 body 的有效性/真实性**；不计算校验，不处理认证、加密、混淆或压缩，也不生成完整可发送帧。

## 已核对普通服务端消息体子集

字段来源：`Packets.cs` blob `e5233d51aad6734d7289f45e4ffb5f06d28c0104`，PutZ（10863–10869）、AcceptQuestAck/GiveupQuestAck（11115–11130）、Fatigue（11820–11829）；发送点来源：`GameServer.cs` blob `8d2739fe3d784cb9060fc841317609dc52e4ccfa`，3675、3738、4921 行。两个来源同时核对 class/opcode 与 body 布局。

| class/opcode | 长度 | 已观察到的布局 |
| --- | ---: | --- |
| 0/36 | 10 | used、limit（各 u16 小端），余下 6 字节为 0 |
| 1/31 | 8 | 成功字节 1、quest_id（u16 小端）、字节 1、4 个 0 |
| 1/32 | 3 | 成功字节 1、quest_id（u16 小端） |

以上仅当前构造函数返回的固定形状，并非这些 opcode 所有可能消息。不假设具体任务 ID、疲劳限制或游戏语义。未知 class/opcode、长度和固定字节不匹配、server 额外三字节非零、方向错误，均拒绝这一受限 body 检查。其他未观察到的响应变体后续须另行核对。仅编码 body，不生成完整帧，不将任务 ACK 当成授权、真实游戏状态或任务执行事件；没有把 wire 与领域命令、仓储或客户端连接起来。

验收：`cargo test -p dof100-wire --locked --offline -j 1`；工作区全量测试、格式、Clippy、Release 及已有 CLI 自检。真实客户端相容、完整消息集、身份/网络接入、安全边界审批仍待确认。
