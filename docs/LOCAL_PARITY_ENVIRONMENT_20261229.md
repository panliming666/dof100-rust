# 本地 C# / Rust 对照环境

用户 2026-12-29 已授权本地搭建环境验证，Actions 补充验证最终候选。开发、冻结候选、局部验证和合入继续并行；环境或编译成功不增加 PRD 完成计数。

## 本轮实际环境

- 环境根：`D:/dnf/rust-parity-audit/local-env`，独立 `RUSTUP_HOME` / `CARGO_HOME`，Rust 固定 `1.88.0-x86_64-pc-windows-msvc`。未替换原全局 Rust 默认版本。
- 使用现有 .NET SDK `10.0.100` 和 VS 2022 Build Tools MSVC `14.44.35207`。
- 官方 MySQL ZIP `mysql-8.4.13.1-winx64`，实际服务版本 `8.4.13`，仅绑定 `127.0.0.1:33360`，MySQLX 和 local_infile 关闭。独立 data / log 目录，未安装系统服务。
- MySQL 官方下载页公布 MD5 `d05e97a33b1bb0f49d88f09447bc3f9c`，下载后已核对。另存的 SHA256 是本机计算值，不冒充供应商签名。
- 原 86/95/100 部署、端口和数据库保持隔离。本轮不部署服务或修改 PVF。
- C# 固定干净检出 `c1a8d2be81b08db83ca07f8595bc9188253f1f09`。历史 `68d38fbd` 专项仍保留自己的基准。

## 使用方式

公共 Cargo 输入使用 [校验缓存工具](../tools/ci/seed-cargo-public-cache.md)。指定待测候选自己的 Cargo.lock，核对已有和下载归档的 lock SHA256；不复制个人 Cargo 配置。后续 Cargo 使用 `--locked --offline`。

.NET 从 C# 仓库 `100CN/构建支持/离线包` 读取四个固定公共包，核对 SHA512 后使用隔离 NuGet 配置与缓存。向 MSBuild 显式传递 RestoreConfigFile 和 RestorePackagesPath，避免上级 Directory.Build.props 覆盖。多个 C# 专项共用 `locks/freshroot-c1-build.lock`，防止同一参考树构建冲突。

测试数据库每轮随机新建，只使用当前实例 UUID 和本轮成功 CREATE 的准确名称清理。认证文件、临时输入、响应及日志保留在私有目录；公开记录仅含提交、命令、退出码、固定 PASS 标记和实际范围。

## 已取得的环境证据

- `skill_sort` 离线测试：4 通过、0 失败、1 忽略；首次编译约 52 秒。
- c1 SwitchPacket 纯对照：真实 C# 43 组与 Rust 43 组通过，双方摘要 `28c6d9513c6f2bc8d0545b0a9f077edfddda833457b064f3f10eb02d3428436f`。此时尚未接通完整宿主，不等同 C1421 / 进城 SQL 或 TCP 验收。
- `title_craft` 纯测试：2 通过、0 失败、1 忽略。未证明 C272 真实 SQL 或 TCP 链路。
- 首登随机输入宿主依赖的 `cargo check --lib --locked --offline` 通过；个人仓库 runner 的格式和 Clippy 通过。个人仓库 head b2169602871ae5c2002784addc5216e3fd935e86 的完整专项随后通过：Source27 / Rust27、SQL54 与并发单胜者、TCP6 命令 / 9 帧；包含原 C4 全状态与保存次数、ACK 和过期令牌断言，测试资源已清理。账号仓库和其余集成结果继续单独登记。

完整 PRD 最终回归仍待全部功能实现后执行。每次合入必须核对被验证的真实提交及有效范围，既有绿色结果不自动升级为后续整合提交的成功。
