# O-030 全量验收元数据门禁（离线）

当前状态：**阻挡，未运行全量功能验收。** 只记录配置边界，不启动 Actions、修改最终触发器、读取原始日志或含玩家信息的工件。

## 当前静态证据

以 Rust dev `43268301e2f8b9514af3f620b9247727e58780f5`（tree `eabd2329b81fecf352ac73071558a8a6f93c5a9f`）审核：

- `rust-core.yml`（blob `3c12aefdf30eb70ddd91a797ad31fe4dde1e1d9f`）：push 必须同时匹配 `integration/prd-final-*` 分支和配置 paths；两 job 的检出 commit 与 tree 可核。其 stable/minimum 检查是根 workspace，不含独立 native-host。
- `rust-integration.yml`（blob `e1af9655097cc6a55ed66fe94f6ec67a5076770b`）：push 同时受最终分支和 paths 限制；另有手动入口，不能视为最终分支保护或现在执行的授权。其两 OS core 和六 MySQL adapter case 不能代替 native-host 的源对照。
- 根 `Cargo.toml`（blob `3df0c9e3e969fc879ada298bedd5a8949c8831a8`）未将 `apps/native-host` 纳入 workspace。上述两个 workflow 均没有完整 native-host C# 原端/MySQL/TCP 对照矩阵。仅它们绿不能判定 O-030 或 PRD 全量完成。
- 固定公开 C# 源提交：`68d38fbd5e2a26e6cbef6a500325a27299ddac1f`。现有定向绿不能在不同最终 Rust 提交上自动视为全量绿。

## 最终才适用的离线条件

1. 按用户要求先完成全部功能，再由有权操作者明确决定最终集成。不得为了满足路径条件伪造变更、修改现有最终触发器或提前手动启动。
2. 固定同一最终 dev commit 和 tree，独立确认实际全量运行的最终分支、GitHub run ID/job ID、最终 attempt、已执行及成功状态。core 两 job、integration 两 OS 与六 adapter job 全部完成成功；失败、跳过、取消、缺 job 均拒绝。
3. 另须提前批准完整 native-host 源/MySQL/TCP/持久结果用例清单，并逐例独立核实实际来源：同一 Rust commit/tree/最终分支、固定 C# 源、真正执行的宿主对照和相应实际 run/job ID。不能用 core/integration、组件、预期响应文件或未执行用例替代。仅 O-030 宿主清单的形状不是全部 PRD 卡片验收；本地/非 TCP 功能仍需各自真实证据。
4. 此工具仅检查**提交给它的元数据结构一致性**，它不是 GitHub attestation、不会认证输入真实性，不自动认定用例清单完整、不声明发行版通过。当前完整宿主矩阵没有独立批准及实际同 SHA 全量运行，故仍阻挡。

`tools/ci/verify_final_evidence.py` 从 stdin 读取有限大小的精简 JSON，仅返回固定类别。操作者需要在外部独立核实 metadata、提供独立确定的 `--expected-rust-sha`、`--expected-rust-tree`、重复的 `--required-case`（完整宿主清单，不是来自待核证据的子集）。缺清单、重复/缺 case、SHA/tree/source 不匹配、跳过或失败均非零拒绝。根 JSON 只允许 `rust_sha, rust_tree, source_sha, branch, core, integration, host_cases`；各字段形状与合成单测示例都在同目录代码中。不要把日志、工件、账户、密钥或其他敏感值传给此工具。

唯一成功标志 `FINAL_EVIDENCE_METADATA_CONSISTENT_ONLY` 只表示结构一致，不等于完整功能验收通过。
