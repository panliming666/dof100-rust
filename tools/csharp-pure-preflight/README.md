# 本地 C# 原源纯预检统一入口

复用已经存在的三个真实源 oracle，不新增或复制 C# 业务规则。一次显式运行一个模块：

```sh
tools/csharp-pure-preflight/run.sh activity /path/to/authorized/dof100
tools/csharp-pure-preflight/run.sh social /path/to/authorized/dof100
tools/csharp-pure-preflight/run.sh guild /path/to/authorized/dof100
```

请仅运行当前修改对应的一条。无默认全量、无并行构建，也不触发 Actions。

## 准备

- Linux / Bash、Git、.NET 10 SDK、`sha256sum` 等本地标准工具。
- 授权 C# checkout 固定在 `68d38fbd5e2a26e6cbef6a500325a27299ddac1f`，且 Git 工作区干净。脚本在构建前后核对，不自动 checkout、fetch 或修改原源。
- 预先用已有离线 NuGet 包/本地源与固定 C# 工程执行选中 oracle 的一次 Restore，保证其 `obj/project.assets.json` 和依赖已就绪。runner 只调用 `dotnet build --no-restore` 与 `dotnet run --no-build --no-restore`，不自动恢复、下载软件或执行任意命令。若初次未恢复，先按本地环境既有离线依赖流程处理，再重跑当前模块。

## 模块

| 模块 | 原工具 | 真实输出 |
|---|---|---|
| activity | `csharp-activity-control-oracle` | 合成临时配置、实际读取/保存/重开/冲突拒绝结果 |
| social | `csharp-pure-social-oracle` | 合成普通公开文本、队伍集合与源实时视图响应 |
| guild | `csharp-pure-guild-oracle` | 合成已有普通公会公开显示、设施/小组只读源响应 |

成功打印模块、固定源提交、JSON字节数、SHA256及私有临时输出路径。查看输出文件即能读取原 C# 方法实际响应；每次由 `mktemp -d` 创建独立私有目录，日志和JSON不上传。检查结束后可自行删除该目录。失败时返回非零并给出本地日志位置，不输出全日志或凭据。

三个工具只用项目既有的固定合成例；activity 仅写它自己的合成临时配置，不修改正式配置。没有实际玩家、数据库、Socket、外部服务、真实游戏授权或奖励路径。它们只作为原源纯预验，不能替代对应变化的真实 SQL/TCP 集成专项，不能计为新功能完成。
