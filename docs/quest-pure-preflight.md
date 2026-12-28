# 普通任务源逻辑本地预检

这不是新业务入口、游戏网络测试、任务完成或奖励验收。用于后续调整普通任务目录与目标显示时，快速比较本仓库已存在的 Rust 纯判断和固定 C# 源实现，无数据库、Socket、账户、资产或游戏请求。活动主开关保持固定源默认关闭；原永久目录展示仍存在，绝不视作活动资格。

固定 C# 源提交：`68d38fbd5e2a26e6cbef6a500325a27299ddac1f`。在已有合法本地源代码工作树中先用 Git 核对提交，再执行：

```bash
test "$(git -C "$SOURCE_REPO" rev-parse HEAD)" = 68d38fbd5e2a26e6cbef6a500325a27299ddac1f
SOURCE_COMMIT=68d38fbd5e2a26e6cbef6a500325a27299ddac1f \
  dotnet run --project tools/csharp-quest-pure-preflight/Oracle.csproj \
  "-p:CSharpSourceRoot=$SOURCE_REPO/100CN/02-开发源码/精灵的诗歌/src/FreshRoot"
cargo +1.88.0 test --locked --manifest-path apps/native-host/Cargo.toml \
  --test quest_pure_preflight -- --nocapture
```

两个工具直接调用各自现有任务查询方法。C# 使用真实 CanAccept、Available 和目标查询，Rust 使用相应现有查询。仅核对普通 Lv1 任务 3145 可见但未就绪，以及 8 个实际缺故事书和 2 个缺普通前置的任务拒绝。没有构造接受状态、完成记录、书籍或等级资产；确认查询不改变接受或完成记录、原始对象、活动配置和临时目录。不进入场景，不执行任务交付，不做奖励操作。只汇报通过数量，绝不输出原始资源、实际记录、会话或者网络数据。

期望分别输出 `CSHARP_QUEST_PURE_PREFLIGHT_PASS` 与 `NATIVE_QUEST_PURE_PREFLIGHT_PASS`，均为 `ordinary=1 blocked=10 read-only=true no-db=true`。本工具没有独立 Actions，不代替未来实际挂接的定向源/SQL/TCP 回归。
