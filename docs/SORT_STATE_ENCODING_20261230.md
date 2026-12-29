# C20 真正保存后的旧键编码

固定 C# `fd72e69992bcdf9cf46257469944832420df8a28`，独立于已冻结 C20 锁恢复10例。原10例只有无操作包含 `+67` 别名，未证明真正保存时的原字符串编码。本补充以相同原创建/原档案提交/实际 HTTP+C8+C4 前置，整理两个已有消耗品，保留 `09`、`+67`、`068` 旧锁键，实际保存1次、发送主包/ACK/4个恢复包共6帧。

真实差异：原 `SortInventory` 的 WithInventory/CommitCharacterState 使用 JsonNode 默认编码，写回 `\u002B67`；Native 候选走普通 serde 字符串，写回 `+67`。修复前新增 SQL 对照先证明整个状态 Value 相同，再在原串强比较失败。没有缩短名字、更改原档案或把 Value 等价当作 CAS。

生产只在 main_bag_sort 的已有 Save 分支、commit_candidate 与实际保存之间调用唯一 `source_state_json::state`。输入 before 的 CAS 字节、所有者/隐藏令牌检查、无操作、库存、锁内容和保存次数保持原语义。没有复制新 encoder，也没有把新编码扩散到其它保存路径。

独立 `--encoding` 模式复用原 C20 导出器，但只导出新增1例；默认10例及其原源文件、pin、SQL/TCP断言保留。Native SQL 精确比较 Selected 原串、全部物理账户/角色/世界/文档与6帧；真实 TCP 独立1例完整6帧及前后物理状态也实际通过，清理成功。C20 TCP helper 只提取公共连接流程，旧入口仍明确断言6例/22帧；新增入口明确1例/6帧。

入口 `tools/local-parity/sort-encoding-source.ps1`、`sort-encoding-native.ps1` 均默认 Plan。Native 复用 SourceFixture+SHA256，IncludeTcp 与 LoginProof+SHA256；精确目标 `actual_fd72_sort_saved_state_encoding_sql`、`actual_fd72_sort_saved_state_encoding_tcp`。新增独立 CI 只触发 `integration/prd-sort-state-encoding-20261230`，固定 fd72/NET10.0.100/Rust1.88，仅受影响 strict、原源1例、SQL1、TCP1；上传静态摘要及源哈希，不上传原始源夹具、回应、日志或登录资料。两段 bash 已通过本地 `bash -n`。

此补充没有把所有未知 Unicode 字段、全部类别、旧缓存或并发 C20 场景记为已验证，亦不声明整张背包卡完成。
