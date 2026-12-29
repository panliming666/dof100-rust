# 本地 Rust / .NET 预验工具链显式恢复

本工具只恢复**当前项目的本地工具链**，不运行 CI、不启动服务/数据库、不修改系统配置/登录文件/系统 PATH，不处理 MySQL Socket 限制，不访问真实玩家数据或秘密。适用于 Linux x86_64；其他平台明确失败。每个步骤由操作者显式选择，默认没有下载或安装操作。

## 明确步骤

选择一个由当前用户拥有、父目录已存在的专用新目录。已有非空未标记目录不会被安装或覆盖；可信的既有安装可直接执行 `verify`。不要把真实存档、其他项目或秘密放入工具目录。

```sh
TOOLS=/path/to/workspace/local-toolchains
tools/local-toolchain-bootstrap/bootstrap.sh plan "$TOOLS"
# 以下步骤各自独立选用；只有显式执行才请求公开官方下载：
tools/local-toolchain-bootstrap/bootstrap.sh rust "$TOOLS"
tools/local-toolchain-bootstrap/bootstrap.sh dotnet "$TOOLS"
tools/local-toolchain-bootstrap/bootstrap.sh nuget "$TOOLS"
tools/local-toolchain-bootstrap/bootstrap.sh verify "$TOOLS"
tools/local-toolchain-bootstrap/bootstrap.sh verify-source /path/to/authorized/dof100
```

- `plan` 不动文件、不联网，只汇报固定版本。
- `rust` 从官方固定归档恢复 rustup 1.29.4，核 SHA256，使用本地 `RUSTUP_HOME`/`CARGO_HOME`，安装 Rust 1.88.0 minimal + rustfmt + Clippy（rustup 自身验证官方组件清单和哈希），不修改 PATH，不自更新，不更新到其他工具链。
- `dotnet` 仅从 Microsoft 官方固定 SDK 10.0.405 恢复 Linux x64 归档，核发布元数据的 SHA512，再在专用暂存目录解包。
- `nuget` 仅下载下表四个固定公开包，逐个核官方 NuGet catalog 发布的包 SHA512（Base64）。本地 `nuget-feed` 是 nupkg 离线源，`nuget` 是后续还原包缓存目录。
- `verify` 对可信既有目录（含此前恢复的未标记目录）验证原下载归档、固定版本与四包实际哈希，不安装/下载，不覆盖任何文件。版本检查不替代对任意来源二进制的可信性验证；只对自己恢复或已核实的目录运行。
- `verify-source` 仅核已授权本地 C# 源仓库根 HEAD 与干净状态，固定提交 `68d38fbd5e2a26e6cbef6a500325a27299ddac1f`；不自动拉取、checkout、重置或修改私有源码。

每个安装步骤只写专用工具根内的命名子目录，标记和锁拒绝误用及并发写。已存在的校验文件匹配则复用；缺失才下载。校验不符即失败，绝不替换现有文件。下载用 HTTPS 和临时文件，验证成功后才移动到固定位置；异常清理本次临时文件，不清除用户既有工具/项目。若确有上一中断留下的锁，请操作者先确认没有运行中的安装，再自行处理。

## 固定官方来源

- Rustup 1.29.4: [官方归档 SHA256](https://static.rust-lang.org/rustup/archive/1.29.4/x86_64-unknown-linux-gnu/rustup-init.sha256)；安装器 SHA256: `dd881cd289f588cae10e098b675fe77e2dc66cba7246a2ef2381f33a0f363c13`。Rust 1.88.0 的组件/校验由官方 rustup 管理器处理。
- .NET SDK 10.0.405: [Microsoft 10.0 release metadata](https://dotnetcli.blob.core.windows.net/dotnet/release-metadata/10.0/releases.json)；Linux x64 官方归档 SHA512: `04194d97c08e371b9a91fa0617ad23dc6b228d3f7c776201c01af1433d569f95f3f30c88c6617c3bbc70f54eb8b4c4333a8b02bdb3ec80fb684dce54e2a37da5`。
- NuGet 固定源 `https://api.nuget.org/v3-flatcontainer/<id>/<version>/<id>.<version>.nupkg`。校验数据来自 [官方 registration API](https://api.nuget.org/v3/registration5-gz-semver2/npgsql/9.0.3.json) 的 `catalogEntry` 中 `packageHashAlgorithm=SHA512` 和 `packageHash`；不是自己下载后生成期待值。下表对应固定源 FreshRoot net10.0 编译依赖。

| NuGet | Version |
|---|---|
| Npgsql | 9.0.3 |
| MySqlConnector | 3.0.0 |
| Microsoft.Extensions.Logging.Abstractions | 10.0.15 |
| Microsoft.Extensions.DependencyInjection.Abstractions | 10.0.15 |

四个完整 Base64 校验值固定保存在脚本内。

## 使用恢复后的本地预验环境

只在当前终端设置环境，不改系统环境。已通过 `verify-source` 的 C# checkout 根为 `SOURCE_REPO`：

```sh
export RUSTUP_HOME="$TOOLS/rustup" CARGO_HOME="$TOOLS/cargo"
export DOTNET_ROOT="$TOOLS/dotnet" DOTNET_CLI_HOME="$TOOLS/dotnet-home"
export PATH="$CARGO_HOME/bin:$DOTNET_ROOT:$PATH"
export NUGET_PACKAGES="$TOOLS/nuget"
export DOTNET_CLI_TELEMETRY_OPTOUT=1 DOTNET_SKIP_FIRST_TIME_EXPERIENCE=1
# 为 .NET / NuGet 的本地运行时、配置与缓存准备私有目录。
export XDG_RUNTIME_DIR="$DOTNET_CLI_HOME/run" XDG_DATA_HOME="$DOTNET_CLI_HOME/data"
export XDG_CACHE_HOME="$DOTNET_CLI_HOME/cache" XDG_CONFIG_HOME="$DOTNET_CLI_HOME/config"
mkdir -p -m 700 "$XDG_RUNTIME_DIR" "$XDG_DATA_HOME" "$XDG_CACHE_HOME" "$XDG_CONFIG_HOME"
export CSharpSourceRoot="$SOURCE_REPO/100CN/02-开发源码/精灵的诗歌/src/FreshRoot"
```

恢复空环境时已实证 NuGet 首次运行的 mutex 需要可写的本地运行时目录；默认 HOME 只读会失败。上述 XDG 路径只针对当前终端的私有 .NET 工具目录，不更改系统权限或绕过数据库 Socket 限制；不要指向共享或其他用户目录。

Rust 的项目 crate 缓存不由本脚本恢复。若新环境缺少 crate，只有确认网络与仓库授权后另行执行该仓库固定锁文件的 `cargo +1.88.0 fetch --locked --manifest-path apps/native-host/Cargo.toml`，随后原对应纯目标使用 `--offline --locked`。不需要启动 Socket/MySQL，不进行全量回归。

.NET 按当前修改的项目离线 restore（示例只选一个已存在纯 oracle）：

```sh
dotnet restore tools/csharp-pure-social-oracle/Oracle.csproj \
  --source "$TOOLS/nuget-feed" --packages "$TOOLS/nuget" \
  -p:NuGetAudit=false -p:CSharpSourceRoot="$CSharpSourceRoot"
tools/csharp-pure-preflight/run.sh social "$SOURCE_REPO"
```

其他模块按 `tools/csharp-pure-preflight/README.md` 显式选择。实际 SQL/TCP 专项仍在合法隔离环境按对应变化单独运行；本地缓存或预验工具不计为新业务功能。

## Scratch 重建时的最小复用步骤

本轮在已授权环境中手动恢复了固定版本工具链，并验证了固定 C# 源的以下四个公开 sparse 路径（先检查已授权 checkout 的固定 HEAD，仍使用上文 `verify-source`；不自动修改 checkout）：

- `100CN/02-开发源码/精灵的诗歌/src/FreshRoot`
- `100CN/02-开发源码/RemoteTransport`
- `100CN/02-开发源码/精灵的诗歌/服务端规则`
- `100CN/构建支持/离线包`

原公开离线包中六个已核 SHA512 的包包含上表四个 net10.0 依赖，以及两个 8.0.2 的 Extensions Abstractions 包；仅按具体项目所需使用，不复制用户的完整 NuGet/Cargo 配置或缓存。首次使用 .NET 时，按上文在自己的新目录创建 XDG config/cache/data/run，确认新 run 目录权限为 700；这解决了本轮实际 NuGet mutex 前置问题。

同一可信工具链和工作区可共用一个本地 Cargo target；各改动合批后一次格式/严格检查，再只运行相应纯测试过滤器（例如下面的模块测试）。让各编译任务协调使用该目录，不删除其他进行中的构建输出。

```sh
export CARGO_TARGET_DIR="$TOOLS/target"
cargo +1.88.0 fmt --manifest-path apps/native-host/Cargo.toml -- --check
cargo +1.88.0 clippy --offline --locked --manifest-path apps/native-host/Cargo.toml --lib -- -D warnings
cargo +1.88.0 test --offline --locked --manifest-path apps/native-host/Cargo.toml --lib pet_growth_ordinary::tests
```

将测试过滤器替换为当前修改的确切模块。固定源纯 oracle 可按上文单独离线 restore；不要把不同项目的 MSBuild 中间输出强行放入同一个目录。

公开工具链版本、官方校验元数据及离线包已核实，另行尝试的隔离自动引导在首次官方下载时遇到 DNS 失败（curl 6），并未完成安装、未合入。只有正常公开依赖源可访问的授权环境才执行下载；DNS/校验失败立即停止，不导入代理、私密配置或凭据，不放宽网络限制。已有本地工具如已核可信可继续局部验证；这些预验门槛不等同于实际 SQL/TCP 或全项目验收。
