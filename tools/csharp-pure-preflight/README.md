# 本地 C# 原源纯预检统一入口

复用已经存在的真实源 oracle，不新增或复制 C# 业务规则。一次显式运行一个模块：

```sh
tools/csharp-pure-preflight/run.sh activity /path/to/authorized/dof100
tools/csharp-pure-preflight/run.sh social /path/to/authorized/dof100
tools/csharp-pure-preflight/run.sh guild /path/to/authorized/dof100
tools/csharp-pure-preflight/run.sh quest /path/to/authorized/dof100
tools/csharp-pure-preflight/run.sh skill /path/to/authorized/dof100
tools/csharp-pure-preflight/run.sh room /path/to/authorized/dof100
tools/csharp-pure-preflight/run.sh room-visit /path/to/authorized/dof100
```

请仅运行当前修改对应的一条。无默认全量、无并行构建，也不触发 Actions。默认只运行 C#，只有 quest / skill / room / room-visit 可显式增加 `--rust`，例如：

```sh
tools/csharp-pure-preflight/run.sh skill /path/to/authorized/dof100 --rust
```

此时先运行当前 C# 原源，再运行该模块固定的 Rust 纯目标。quest 比较实际通过数量，skill 必须实际双端数量及 SHA256 摘要相等；room/room-visit 分别使用**同次**新生成的私有源摘要，执行各自唯一 exact 忽略纯测试并核验实际标记及 1/1，不互相复用摘要、不同时执行。不接受任意 Cargo target、过滤器或命令。其他模块的 `--rust` 被拒绝。

## 准备

- Linux / Bash、Git、.NET 10 SDK、`sha256sum` 等本地标准工具。room 两种模式需要 Python 3 标准库验证真实聚合 JSON（schema、固定源、16 路由、6态、计数范围且不允许空房/零观察），即使不运行 Rust 也须通过。如显式使用 `--rust`，还必须已有 Rust 1.88.0 工具链和对应锁定离线 Cargo 依赖。
- 授权 C# checkout 固定在 `68d38fbd5e2a26e6cbef6a500325a27299ddac1f`，且 Git 工作区干净。脚本在构建前后核对，不自动 checkout、fetch 或修改原源。
- 预先用已有离线 NuGet 包/本地源与固定 C# 工程执行选中 oracle 的一次 Restore，保证其 `obj/project.assets.json` 和依赖已就绪。runner 只调用 `dotnet build --no-restore` 与 `dotnet run --no-build --no-restore`；显式 Rust 目标只使用 `cargo +1.88.0 test --locked --offline`，不自动恢复、下载软件或执行任意命令。若初次未恢复或缺依赖，先按本地环境既有离线依赖流程处理，再重跑当前模块。

## 模块

| 模块 | 原工具 | 实际输出 |
|---|---|---|
| activity | `csharp-activity-control-oracle` | 合成临时配置、实际读取/保存/重开/冲突拒绝结果 |
| social | `csharp-pure-social-oracle` | 合成普通公开文本、队伍集合与源实时视图响应 |
| guild | `csharp-pure-guild-oracle` | 合成已有普通公会公开显示、设施/小组只读源响应 |
| quest | `csharp-quest-pure-preflight` | 实际原任务查询通过数量和只读拒绝标记 |
| skill | `csharp-skill-pure-preflight` | 实际自然技能纯显示数量与聚合摘要 |
| room | `csharp-ordinary-room-preflight --summary` | 已注册普通目录低敏聚合摘要 |
| room-visit | `csharp-ordinary-room-preflight --visit-summary` | 已注册普通房间首次访问纯判断摘要 |

quest/skill 只保留原工具实际标记，不伪造 JSON；room 两种模式只保留原工具既有低敏聚合。成功仅打印模块、固定源提交、实际输出字节数和 SHA256；若显式 Rust 对照通过，再提供 `LOCAL_RUST_PURE_MATCH`。每次由 `mktemp -d` 创建独立私有目录，退出（包括失败）默认自动清理，不上传日志或输出。仅确实需要授权本地私有诊断/查看原源合成响应时可明确加 `--keep-private`（可以和 `--rust` 一起使用），此时才保留单次私有目录并显示路径，检查结束后手工删除。失败返回非零，不输出全日志、原始目录、凭据或原始测试数据。

上述工具只用项目既有的固定合成或普通目录聚合；activity 仅写它自己的合成临时配置，不修改正式配置。没有实际玩家、数据库、Socket、外部服务、真实游戏授权或奖励路径。纯任务/技能规则与普通房间摘要详细说明见 `docs/quest-pure-preflight.md`、`docs/skill-pure-preflight.md`、`docs/ORDINARY_ROOM_PURE_PREFLIGHT.md`。它们只作为原源纯预验，不能替代对应变化的真实 SQL/TCP 集成专项，不能计为新功能完成。
