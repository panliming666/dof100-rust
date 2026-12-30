# F117 父盒 → 子盒 → 装备的同会话连续证明

依赖 `54de8d8db4aca0cccd7d45c7a035be0955ebaf87`，原 76/34/31 输入不动。固定原 C# fd72，只有 Source/harness/CI 补充，不新增或放宽生产资格。

原合法 85 级与经验、正固定材料池前置沿原保存建立，完成原 HTTP/585/C8/C4 后，不经换角、重登或外部库存替换，直接连续执行：

1. C160 消费原父盒 10304847，实际生成子盒 10304375。
2. C160 再消费刚收到的子盒，实际生成独立装备 100312095。

随后关闭原连接/主机、重新打开 SQL Store、重新认证/名册/选角；装备与所有物理状态保持。整个链条仍走各自唯一既有 parent/nested 入口及相同普通 receipt/save/publish，不把父盒回执当装备已到账。

实际 Source 2 命令；Native SQL 2/5 帧、真实 TCP 2 命令及完整冷读重登共 133 帧通过。全账户、所有角色 raw、世界 revision/globals、文档、Selected/名册/隐藏版本、全部回包及 C637 原完成屏障保留。受影响格式、严格 Clippy、临时资源清理均通过。

主输入 SHA256 `9291f0501a1f5c5234286f84f9b301a354b500928ffd1d835168c807c96e0be4`。完整源输入和合成配置只留私有目录。

复跑 `tools/local-parity/gold-contract.ps1 -Suite nested-selection-chain-fd72 -Plan`；执行加 `-Execute -AdminDefaultsFile <管理defaults> -CargoTargetDir <独立target> -ReuseSourceConfiguration <私有synthetic-replay.json>`，保留原离线/实例隔离规则。

CI `.github/workflows/rust-native-nested-selection-chain-fd72.yml`，精确分支 `feat/prd-nested-selection-chain-candidate-20261230`；两段 bash 语法已通过。此同会话补充不扩大其它父盒、三选子盒或其它职业的完整宿主范围。
