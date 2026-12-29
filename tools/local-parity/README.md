# Windows 库存专项本地 runner

本工具承接用户 2026-12-29 允许本地搭建环境验证的新指令。主控统一执行，编译或环境就绪不等同业务通过；GitHub Actions 仍可补充验证。脚本不安装工具、不启动或停止 MySQL，不改变系统 PATH，也不接入实际客户端或玩家数据库。

`inventory.ps1` 先支持两项：

- `personal-cargo-swap`：原 27 组源/计划、54 次 SQL 与并发，以及正材料池 TCP6。
- `account-cargo-purchase`：原 36 组源、72 次 SQL 与并发，以及当前候选 workflow 中实际登记的 TCP10、siblings 源缓存见证和 c1 冒险团结构 exact。

脚本读取**待测工作树自身** `.github/workflows/rust-native-<suite>.yml` 的 exact 顺序和源 PASS 标记。个人仓库必须完整登记三个 exact；账号仓库必须完整登记五个 exact，包括 TCP10、siblings 源缓存见证和 c1 结构门禁，逐一核对函数确实存在且只登记一次。所有 CI 新增 exact 也都运行；遇到未知新 exact、少登记、缺文件或旧源 pin 时明确失败。它不摘取候选提交、不修改工作树、不替换源码或断言。`dev 86a3c9e1` 尚未包含某些仓库候选，执行时应通过 `-RepoRoot` 指向主控已经整合并冻结的候选工作树。`-Plan` 会输出固定测试函数清单，不接触凭据或数据库。

## 前置环境和参数

- Windows PowerShell 7、Git、可用的 MSVC x64 链接环境。
- `-ToolRoot` 默认 `D:/dnf/rust-parity-audit/local-env`，Rust 固定使用其 `rustup/toolchains/1.88.0-x86_64-pc-windows-msvc/bin`，核实 `rustc 1.88.0`。
- .NET SDK 10。默认通过 `Get-Command dotnet.exe` 查找，或传 `-DotnetExe`。
- `-PublicNugetFeed`（别名 `-NugetFeed`）指定已有的公开离线 nupkg 目录；默认使用 `CSharpRepo/100CN/构建支持/离线包`。四包文件名、版本及 SHA512 复用 `tools/csharp-switch-c1-oracle/run-pure.ps1` 与既有工具链恢复约定：Npgsql 9.0.3、MySqlConnector 3.0.0、Logging.Abstractions 10.0.15、DependencyInjection.Abstractions 10.0.15。校验后只复制这四包到私有 feed；缺包或哈希不符直接失败。
- `-MysqlBin` 指向主控准备的 MySQL ZIP 的 `bin` 目录。
- MySQL 已由主控在 `127.0.0.1:33360` 启动，服务绑定 loopback，`local_infile=OFF`。runner 会核对端口、绑定、本地文件功能和服务器 UUID；清理前再次确认同一实例。
- `-AdminDefaultsFile` 是已有的私有 mysql 客户端配置文件。仅接受 `[client]` 和 `user/password/host/port/protocol`，不接受数据库、初始化 SQL、外部引用等配置。文件可以省略 password 或使用空密码以连接主控刚初始化的隔离实例；测试用户始终使用新的 48 位随机十六进制密码。
- `-CSharpRepo` 默认 `D:/dnf/rust-parity-audit/csharp-dev-20261229`，必须为干净的 `c1a8d2be81b08db83ca07f8595bc9188253f1f09`。历史 68 源专项不被改 pin。

Admin defaults 文件形状如下，真实密码由主控写入私有文件，勿放入命令参数：

```ini
[client]
user=root
password=PRIVATE_VALUE
host=127.0.0.1
port=33360
protocol=TCP
```

```powershell
# 只读取当前专项 workflow，展示计划；不执行编译或数据库操作。
pwsh -NoProfile -File tools/local-parity/inventory.ps1 `
  -Suite personal-cargo-swap `
  -RepoRoot D:/dnf/rust-parity-audit/INTEGRATED_CANDIDATE `
  -MysqlBin D:/dnf/rust-parity-audit/local-env/MYSQL_ZIP/bin `
  -AdminDefaultsFile D:/dnf/rust-parity-audit/local-env/PRIVATE_ADMIN.cnf -Plan

# 由主控执行目标专项。
pwsh -NoProfile -File tools/local-parity/inventory.ps1 `
  -Suite all `
  -RepoRoot D:/dnf/rust-parity-audit/INTEGRATED_CANDIDATE `
  -MysqlBin D:/dnf/rust-parity-audit/local-env/MYSQL_ZIP/bin `
  -AdminDefaultsFile D:/dnf/rust-parity-audit/local-env/PRIVATE_ADMIN.cnf
```

`-CargoHome` 可复用主控准备的 Cargo 缓存；默认 `ToolRoot/cargo`。`-CargoTargetDir` 默认 `ToolRoot/targets/inventory-parity`，独立于其它 agent 的 target。Cargo fetch/clippy/test 始终 `--offline --locked`；兼容参数 `-Offline` 默认开启，显式关闭会失败。缺失缓存由主控准备，runner 不回退联网。

.NET 使用私有 `NuGet.Config` 清空其它源与 fallback folders、清空插件/fallback 环境，并使用独立包缓存。显式 offline restore 后以 `--no-restore` build、`--no-build --no-restore` run，禁用 NuGet 审计网络请求。它不静默使用个人源或在线 NuGet。

整个 runner 持有 `ToolRoot/inventory-parity.lock`，禁止同一工具根的两个库存 runner 同时执行。C# restore/build/run 另复用 `ToolRoot/locks/freshroot-c1-build.lock`，与其它 c1 本地专项互斥；锁被持有时明确失败，由主控调度后重试，不抢占或删除别人的锁。

## 完整门禁和隔离

执行前确认 Rust 与 C# 工作树无修改和未跟踪文件，记录实际 Rust HEAD、c1 pin、workflow SHA256、.NET 版本。每个专项运行对应文件的 `rustfmt --check`、严格 Clippy 和所有 CI exact，每项同时要求退出码零、精确 `1 passed; 0 failed` 和对应业务 PASS 标记；不通过减少用例或跳过检查取得成功。

每次生成新的 `dnf100_personal_source_<23位数字>`、`dnf100_personal_rust_<23位数字>` 库，以及 `cn100_audit_<12位随机十六进制>` 用户。DDL 不使用 `IF NOT EXISTS`，从未接受已有库作为测试目标。Rust 的 `initialize_empty` 要求全空 schema，因此不在库内加入所有权表。仅记录本次明确成功的 CREATE，finally 只清理这些确切名称；服务器 UUID 变化时停止清理并报告。脚本不读取、更名或删除其它数据库。

mysql 使用 defaults 文件认证。测试密码只通过 mysql stdin 和子进程环境传递，均不进入 argv；工具 stdout/stderr 由 runner 捕获、对已知临时凭据做字面脱敏，再写私有日志。子进程从不继承交互控制台输出。C# 编译产物按每次运行和专项隔离，避免不同 `Oracle.csproj` 相互污染。

## 私有证据与安全摘要

每次运行在 `ToolRoot/private-inventory-runs/<时间戳-随机值>/` 留存日志、源 JSON 和 `summary.json`。该目录 ACL 只授予当前 Windows 用户及 SYSTEM；不上传原始 fixture、响应、账号或日志。公开控制台仅输出固定 PASS 标记、分类、编译错误码、相对 Rust 断言位置和固定 checkpoint。

`summary.json` 记录实际提交、源验证、workflow 哈希、执行 exact 清单、通过状态与资源清理结果。失败时原日志保留在私有目录供主控排查；成功退出码为 0，任何执行、PASS 缺失或清理失败为非零。中断导致结果不明的 CREATE 不会被猜测为已拥有并删除，主控可依据私有运行记录处理遗留资源。

此提交只完成脚本与静态语法审查；实际运行和业务结果由主控统一验证并另记。
