# F118 8111 的后续抽取失败整单回滚

依赖 `91faffcb5d54ec55723f10783e62ef769691bcd8`；原 29/26 输入保持冻结。本项仅追加 Source/harness/CI，生产资格、奖池、随机引擎和保存 API 都保持不变。

## 原实际见证

- 固定 C# `fd72e69992bcdf9cf46257469944832420df8a28`，原 HTTP → C585 → C8 → C4；正固定材料池 3033×23 沿原 CommitCharacterState 创建。
- 合法已持有 8111×3，仅消耗品槽 66 空闲，其它已开普通槽与快捷栏占用，不含 8107/8108 旧堆。每次原批量请求开启 2 个，所以父盒 65 在两抽后仍保留 1 个，第二个不同物品没有其它可用位置。
- 每次先用原单开 Build 验证第一份能放到 66，且纯规划无持久变化，再调用真正原 C160 批量入口。原系统随机有界取样最多 32 次，逐次保存所有真实命令；遇到实际失败即停止，未观察到则真实报错，不强改结果或资格。
- 已取得 3 个实际命令：前 2 次同种结果可堆叠，整单成功；第 3 次后续不同奖励无空位，ACK 失败，全部持久状态保持原值。同步核原日志该次具体原因严格为 `Gift cannot fit in unlocked inventory slots`，排除权限、CAS 或 SQL 故障冒充后续满包。

## Native 验证

- SQL 3 命令/7 帧，真实执行规划/提交/发布，完整账户、所有物理角色 raw、世界 revision/globals、文档、Selected、全部名册和隐藏 token 对照通过。
- 对不透明的原失败随机序列，分别以两种合法不同结果顺序 8107→8108、8108→8107 核整单无保存、原失败回执与全状态不变；不声称测得原隐藏票值或原先后顺序。
- 真实 TCP 连续重放全部 3 次合法归档、重选和批量请求，共 7 帧；全部前后状态与 C637 原只读 ACK 完成屏障保留，未用 Source 最终状态替代计划执行。
- 受影响格式、严格 Clippy 和两条 exact 均通过；本轮库与用户清理 true。首批 29/26 的独立输入未重建。

本项补足“第一抽可放入，后续抽取无空位时整个 Build 规划丢弃”的原行为，不把 Source 的 batch 当逐个成功保存；也不外推其它父盒、多池、宠物、活动或 premium 家族。

固定主输入 SHA256：`9e07e6df554e5e9590ae65b20c376c7a3321a7d53d6f283738d98364f1938620`。

本机复跑：`tools/local-parity/gold-contract.ps1 -Suite random-gift-late-bag-fd72 -Plan`；执行加 `-Execute -AdminDefaultsFile <管理defaults> -CargoTargetDir <独立target> -ReuseSourceConfiguration <私有synthetic-replay.json>`。首次原 DLL 校验、固定源、离线包、实例 UUID 和资源隔离规则沿用首批。

专用 CI `.github/workflows/rust-native-random-gift-late-bag-fd72.yml`，精确分支 `feat/prd-random-gift-late-bag-candidate-20261230`。两段 bash 均已语法检查。CI 新取样的次数随原实际随机而变，仍强比每个真实命令及最终容量拒绝原因，范围固定在 1–32 次；本机这份固定输入为 3 次。
