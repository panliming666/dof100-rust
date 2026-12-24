# 原版普通帧完整性与有界离线装配

## 固定生产证据

C# 基线 `6da073df8d1125e07976565c21a89e2b06315a70`，FreshRoot/Wire.cs blob `6e610a271266187d03a488b20fa6a59389164621`。只记录其中 `Checksum`、`EncodeServer` 普通未压缩分支、`DecodeClient` 长度/校验边界及两方向 `Read*FrameAsync` 的非认证部分。

| 字段 | 偏移 | 长度 |
|---|---:|---:|
| class | 0 | 1 |
| opcode | 1 | 2 |
| signed frame total length | 3 | 4 |
| ordinary checksum | 7 | 4 |
| sequence | 11 | 2 |
| S2C ordinary extension (zero) | 13 | 3 |
| body | C2S 13 / S2C 16 | 余下 |

多字节小端，总长包括头；C2S最短13B、S2C最短16B、两者最长 1 MiB。普通 CRC 初始及最终反相，反射多项式 `0x4db89129`，覆盖偏移11至帧末尾，**不覆盖 class、opcode、length**。独立 C# 表计算和逐bit参照得到的合成向量包括空字节=0、123456789=DEEFC3E9、字节34 12=BE82D980。

校验不是密码学完整性或认证，不得据此信任账号、角色、会话、opcode或业务许可。尤其方向必须由可信外层提供，不能凭CRC推断；测试证明同一 S2C普通帧误按 C2S解释有时仍能CRC通过，业务体解码方向检查必须独立存在。

## 实现范围

- 原有 `parse_prefix` / `parse_exact` 及未验证视图行为保留。
- `check_prefix` / `check_exact` 只对普通帧补充完整性检查，未知业务仍是未授权的原始帧，不认定能执行。opcode1（登录/特殊channel）以及非零服务端扩展（含当前已观察压缩特例）明确拒绝，不处理特殊变换、压缩、加密或登录。
- `encode_server_body_frame`、`encode_inventory_frame` 只封装已证普通业务类型，`encode_c19_fixture` 只产生合成C19用例。公共API不开放任意客户端原始帧生成或网络发送；正确格式不等于真正业务已提交、已认证或可执行。
- `FrameAssembler` 复用同一方向/长度边界，先收7B再校验长度，按实际输入逐步缓存至多1MiB，每次最多消费一个完整帧并回报消费量。多帧后缀由调用方继续输入，接收缓冲内无无限聚合；不暴露部分帧。坏长度、CRC、扩展/特殊opcode及截断EOF使流停止，不扫描或自动猜测新边界；重置必须来自独立可信输入边界，完整EOF关闭直到显式reset。
- 持有的 `CheckedOwnedFrame` 原始字节不提供可变访问；检查标志不是认证凭证。没有监听 socket、循环接收真实客户端、真实账号数据、官方登录或反作弊处理。

## 验收与缺口

提交 `996277173fbeec2d289f3b27dd9f555b5c3446d2` 在 Dot 云 Rust 1.100.1 全量146/146项测试（原138+8组），fmt、Clippy -D warnings、Release及六项现有CLI自检均成功。合成测试覆盖独立向量、已知业务帧与参考字节、坏校验、头部不覆盖/方向反证、合法最小/最大边界、逐字节/每个切点、多帧与残留、EOF截断及错误毒化/reset。当前测试固定完整源码 tree，不包含真实客户端连接或网络认证。

真实客户端、真实传输会话/认证、压缩与其他方向协议、安全策略及生产部署仍未实现。本模块只供离线后续普通业务验证，不宣称已经兼容真实登录或可玩。
