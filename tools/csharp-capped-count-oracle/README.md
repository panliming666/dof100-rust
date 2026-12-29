# A013 原数值封顶纯观察

固定原源 `68d38fbd5e2a26e6cbef6a500325a27299ddac1f` 的 `GameServer.BattlePass.cs::BattlePassApplyFact` 原纯标量分支（扩大整数加法、封顶、相等时不重算状态）的独立参考。C# 对照复制明确数值表达式，不调用活动原方法或构造任务、实际事实、账户、状态、奖励。只接受通常合法数值区间，不推断畸形原存档。两个 synthetic Ready 位仅测试无变化分支没有替代值。

```sh
export SOURCE_COMMIT=68d38fbd5e2a26e6cbef6a500325a27299ddac1f
dotnet run --project tools/csharp-capped-count-oracle/Oracle.csproj -p:CSharpSourceRoot="$CSharpSourceRoot" -- --pure
cargo test --locked -p dof100-domain --test capped_count_observation
```

原任何实际调用者保持不变。这个观察不授予资格、不改变进度，也不执行或开启活动。
