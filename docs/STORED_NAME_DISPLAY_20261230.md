# 存档名字只读显示

参考固定 C# dev `fd72e69992bcdf9cf46257469944832420df8a28`。原正固定池来源夹具通过原 `CreateCharacter` 保存了 13 字节名字；其原 HTTP、C8、C4 成功，Rust C8 因误用新建名的 12 字节验证器而关闭连接。

生产变化仅将 `roster::roster_body` 的存档显示改为既有 GB18030 普通编码。C5 和改名继续使用 `NativeEncodedRoleName`，保留 12 字节、空白、控制符及往返编码校验。`entry_actor::stored_actor_name` 提取实际 C4/城镇已有变量名字段写入，保留原非空、128 字节限制，并与原 `FillActorName` 一样校验旧字段布局。

源依据：`Packets.cs:10871 PutStr32Gbk` 写入完整 GB18030 字节长度的 uint32 小端前缀及字节；`Packets.cs:10920 Roster` 调用此方法，无 12 字节显示限制。`GameServer.cs:554 FillActorName` 校验旧长度及新名字 1..128 字节；`GameServer.Adventure.cs:39 TryDecodeClientName` 与 C5 的 12 字节参数共同决定写入准入。

独立原源项目 `tools/csharp-stored-name-oracle` 使用原 .NET10 FreshRoot 程序集，反射执行上述三个原方法并实际执行 `Packets.Roster`。19 例包含 ASCII 11/12/13/128/129、中文、混合名、补充平面、空名、控制符与孤立 UTF16 代理项。17 个可表示为 Rust 字符串的输入，完整名册、名字字段及城镇变量字段与原源逐字节一致，创建准入另行对照。两个孤立代理项原编码回退为 `?`，仅记录其源证据；Rust 字符串不表示该输入，未将其计作跨语言显示支持。

实际本地结果：原源 `CSHARP_STORED_NAME_PURE_PASS cases=19 source-roster=true actor-bound128=true write-admission12=true`；Rust `NATIVE_STORED_NAME_PURE_PASS source=19 scalar=17 invalid-utf16=2 roster=true actor-bound128=true write-admission12=true`。重用原 13 字节名字的正池 TCP 已通过 C8、C4 与两次卸装前置，后续 C267 的另一个宿主组合差距独立跟进；此记录不宣称整 C4 或完整保护卡已通过。

`tools/local-parity/stored-name-pure.ps1` 默认仅 Plan。Execute 要求原程序集明确 SHA256；默认使用原 S100LogBytes 模板和纯序列化记录，亦支持带 SHA256 的既有原源 prototype 夹具，固定 .NET10/fd72，无 MySQL、新建角色或存档写入，也不重编 FreshRoot。只导出私有纯结果与摘要。精确 Rust 目标：

```text
cargo test --manifest-path apps/native-host/Cargo.toml --test stored_name --locked --offline actual_fd72_stored_name_display_and_write_admission -- --ignored --exact --nocapture --test-threads=1
```

测试读取 `CSHARP_STORED_NAME_JSON`。本轮原程序集 SHA256 为 `05146a9e9e767a53fef809ceb43fafd24a27571b5d8a7da7b7d789a6decf98df`。原不合法旧 actor 布局另外有 3 例 Rust 拒绝断言，不包含在原源 19 计数中。没有部署或客户端实机回归声明。
