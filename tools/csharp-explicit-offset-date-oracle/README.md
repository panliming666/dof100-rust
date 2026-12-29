# 原配置显式 offset 时间解析纯预验

固定源码 `68d38fbd5e2a26e6cbef6a500325a27299ddac1f`；使用原 `ActivityControl.Entry` 的 DateTimeOffset 字段和 .NET JsonSerializer 纯反序列化。合成记录始终 disabled，未实例化 ActivityControl，不访问真实配置、不保存、不改变任何活动可见性、资格及状态。仅验证明确时区偏移和可表示日期边界，排除本地时区/省略偏移。

```sh
export SOURCE_COMMIT=68d38fbd5e2a26e6cbef6a500325a27299ddac1f
dotnet run --project tools/csharp-explicit-offset-date-oracle/Oracle.csproj -p:CSharpSourceRoot="$CSharpSourceRoot" -- --pure
```

输出仅固定 case 标签和接受布尔值以及最终计数。此预验未修改 Rust 解析器，先确认实际固定 .NET 行为再判断兼容差异。
