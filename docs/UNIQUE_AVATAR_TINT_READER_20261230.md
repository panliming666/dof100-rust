# fd72 C1787 染色字典键读取

冻结源fd72e69992bcdf9cf46257469944832420df8a28的原 `CharStore.AvatarTints`（CharStore.AvatarDye.cs20）直接在.NET10上调用，使用已构建原DLL，不重编FreshRoot，不实例化账号/数据库/服务器。39例包括29种键、alias覆盖和顺序、重复、缺省、空值与ushort颜色边界。

实证：前`+`、前零、负号及`-0`可解码；ASCII和Unicode空白、尾NUL、指数、小数、十六进制及溢出均抛JsonException。它与`ushort.TryParse`的背包锁恢复是两个不同读取器。因此仅移除UniqueAvatar私有tints键的`trim()`，保留i32解析；未变共享锁reader、资格或旧CAS输入。

原Source39与Native精确39（所有类型值、规范化整数键和字典插入顺序）均实际通过。Source文件位于local-env/private/unique-tint-pure/source.json，SHA256 `e75ebd509f8ff22a247d75eb0f65634ef428e39b961466eceb5bfa2e5f74c291`；加载原DLL SHA256 `fd27c3c166af4068ee899009ab6e31ba0c367eacc70bfc1cdc70fa79e881e806`。

命令：设置`CSHARP_UNIQUE_TINT_SOURCE_JSON`后运行 `cargo test --manifest-path apps/native-host/Cargo.toml --lib unique_avatar::plan::source_tint_tests::actual_fd72_avatar_tint_dictionary_keys_and_defaults --locked --offline -- --ignored --exact --nocapture`。此证据只升级键读取组件；不将39计为额外功能或C1787概率TCP通过。
