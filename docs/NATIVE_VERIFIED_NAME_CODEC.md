# 固定运行时的原版 GB18030 名称与 OrdinalIgnoreCase

这不是 C5 创建、C684 抢占、登录、账户/角色/世界查询或者存档迁移。旧的 `NativeAsciiRoleName` 和封闭 ASCII roster 仍独立不变。不能把其角色数据自动转换为本 profile 的世界，也不能从单个名称推断世界完整性。

## 实际来源及版本锁定

- 原版名称解析器 `GameServer.Adventure.cs:f4602c3235c095c9bfbf403729af6dbd4a286306`、原版名称比较 `CharStore.cs:a18d884c9a224753b3c6bc0590763603508033bf`（C#）。
- 真 CI run51658062007/job159680220510，提交 c928785643a9f17e8aba3942c4801e48a8b71fd4：实测生成全部 1,112,064 Unicode 标量的 canonical cp54936 对应，反向候选 256/65536/1587600；207 最大连续范围、1478 sparse case pairs、1453 nontrivial classes。原始三文件保持不改。manifest 含计数、CRC、源 SHA 和 profile SHA。
- 实际 .NET10.0.16 Ubuntu26.04.1 LTS x64、ICU78.2，程序集及真实已加载 ICU 库指纹见 profile.json。Invariant=false，UseNls reflection 缺失仅根据已验证 Unix source contract 和实际 ICU 证据解释，不能宣称 Windows/NLS 或任意 ICU/Unicode 版本等价。
- 官方源固定 tag [GB18030Encoding.cs](https://github.com/dotnet/runtime/blob/v10.0.16/src/libraries/System.Text.Encoding.CodePages/src/System/Text/GB18030Encoding.cs)、[Ordinal.cs](https://github.com/dotnet/runtime/blob/v10.0.16/src/libraries/System.Private.CoreLib/src/System/Globalization/Ordinal.cs)、[OrdinalCasing.Icu.cs](https://github.com/dotnet/runtime/blob/v10.0.16/src/libraries/System.Private.CoreLib/src/System/Globalization/OrdinalCasing.Icu.cs)、[GlobalizationMode.Unix.cs](https://github.com/dotnet/runtime/blob/v10.0.16/src/libraries/System.Private.CoreLib/src/System/Globalization/GlobalizationMode.Unix.cs)。.NET 基线 cp54936 managed 2000 表，不以 WHATWG GB18030-2022、系统 iconv 或 Unicode lowercase 猜测替代。case 表来自实际 comparer 的等价类最小标量，不是词典排序。

## 使用限制

`VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)` 显式选择唯一已验 profile；所有任意 profile ID 拒绝。此类型不是登录/真实世界授权凭据。静态数据首次使用验证三个 SHA256、CRC、总长、固定字段、section bounds、canonical inverse、range 最大性、scalar 完整性和 case 代表关系；无外部依赖、不加载任意文件或本机 provider。数据哈希固定绑定已验产物，不随操作系统变化。Rust 运行于其他宿主仍使用这份 **Linux .NET ICU78.2** 行为，而不是当地系统的名称规则。

`NativeEncodedRoleName::new(profile, bytes)` 要求精确 1..12 字节，canonical 1/2/4-byte token 逐个解码和回环；保留原始 bytes、真实 decoded spelling，不 trim、不 normalization。通过实测 UTF16 char flags 拒控制码或全空白。U+FFFD 的合法编码允许，非法数据不会替换成它。稳定比较键为每标量的等价类代表 u32 列表，仅作 equality；结构 Eq 比较完整原始 spelling。其他 profile/现有未知世界不允许据此导入、查询或占用名字。

## 验证范围

Rust 核验完整表结构、全部标量正反向（穷举合法四字节指针、所有单/双字节候选），复刻实际 C# job159663477981 的 38 字节片段与 21 成对比较，包括非 BMP、PUA、BOM/format、合法 replacement 字符、非法 token、原空格、全角、规范分解以及特殊 case。篡改表、CRC重新计算、错误 profile 和 malformed range/case 结构拒绝。无实际客户端验收、账号身份、写入/持久化或角色创建。
