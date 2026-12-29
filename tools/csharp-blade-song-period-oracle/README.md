# A023 原日周周期只读观察

原源固定 `68d38fbd5e2a26e6cbef6a500325a27299ddac1f`。直接调用原 `CharStore.DungeonCountsDay/Week` 纯函数，按原 `RefreshBladeSongProgress` 的 ordinal 日期比较观察有效日期；空缺与已存在旧日期不同。既不调用该刷新方法，也不构造实际业务状态；未来日期只是观察值，不意味着接受、恢复、写入或任何资格。

```sh
export SOURCE_COMMIT=68d38fbd5e2a26e6cbef6a500325a27299ddac1f
dotnet run --project tools/csharp-blade-song-period-oracle/Oracle.csproj -p:CSharpSourceRoot="$CSharpSourceRoot" -- --pure
cargo test --locked -p dof100-domain --test blade_song_period_observation
```

Rust 复用原已验证疲劳日与周四周历，不新增日历计算。负日期未支持；只输出固定测试标记。不验证活动开关、任务状态、计数、领取、奖励或刷新操作。
