# 原战令旧周历元数据纯观察

固定源提交 `68d38fbd5e2a26e6cbef6a500325a27299ddac1f`。仅调用原纯 `BattlePassDay`、`BattlePassWeek` 方法和原固定周目录长度，并对照原旧锚分支的日期计算。不构造活动、业务状态、任务行、账户或会话；不调用刷新、迁移、重置、领取或发放。负输入为本观察器明确的未支持范围，不声称与原历史异常等价。

在根仓已有固定源离线编译环境中：

```sh
export SOURCE_COMMIT=68d38fbd5e2a26e6cbef6a500325a27299ddac1f
dotnet run --project tools/csharp-legacy-week-calendar-oracle/Oracle.csproj -p:CSharpSourceRoot="$CSharpSourceRoot" -- --pure
cargo test --locked -p dof100-domain --test legacy_week_calendar
```

只输出固定计数和通过标记；与当前未开放的活动业务无关。
