# 冒险团展示候选 F178 本地纯预检

固定源与现有 Rust 的只读计算对照，不是实际角色资格、操作或宿主网络验收。固定的合成等级/觉醒/职业数值仅测试规则边界，不代表实际获得、训练、解锁、奖励或改动任何真实角色。所有记录仅内存、同一合成账号，无装备或任务完成，无DB、Socket、其他账号访问、展示写入或活动。

固定 C# 源提交 `68d38fbd5e2a26e6cbef6a500325a27299ddac1f`：

```bash
test "$(git -C "$SOURCE_REPO" rev-parse HEAD)" = 68d38fbd5e2a26e6cbef6a500325a27299ddac1f
SOURCE_COMMIT=68d38fbd5e2a26e6cbef6a500325a27299ddac1f \
  dotnet run --project tools/csharp-candidate-pure-preflight/Oracle.csproj \
  "-p:CSharpSourceRoot=$SOURCE_REPO/100CN/02-开发源码/精灵的诗歌/src/FreshRoot"
cargo +1.88.0 test --locked --manifest-path apps/native-host/Cargo.toml \
  --lib adventure::candidate_pure_preflight::same_source_candidate_projection -- --nocapture
```

C# 直接调用 `AdventureRules.Members` 和 `Packets.AdventureCandidates`，从已由源成员规则筛选的名单按原普通查询字段选择。Rust 直接调用现有 `candidate_rows` 与 `candidates_body`。10 个纯查询覆盖等级、阶段、分支、原普通职业规则、排序和空匹配。源真实 owner 筛选发生在其存储层，不以此工具替代；Rust 额外纯检查混入错误 owner 的输入拒绝，不声称对端真实账号隔离已验。

两端应各输出 `cases=10 matches=9` 加合成输出的 SHA256 摘要，必须实际完全一致才算通过。仅输出最小摘要，绝不写原始内容或实际存档，不增加 Actions 或任何业务完成计数。
