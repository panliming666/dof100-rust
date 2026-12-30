# F117 普通选择礼包的旧会话凭据补充

依赖首批 `6343fd7ac0d9beef5cb5f50d6e0fc06b36dd1097`；原 34/31 输入与断言保留。C# 固定 `fd72e69992bcdf9cf46257469944832420df8a28`。本补充只有 Source/harness/CI，不调整生产资格或提交规则。

三个独立原见证均使用真实 HTTP → C585 → C8 → C4 前置，正固定材料池由原 `CommitCharacterState` 建立；外部变更也沿原保存入口：

1. 当前角色外部合法金币变更，旧 Selected 原串失效；C160 拒绝，父盒、奖励、账户、全部物理角色与文档无额外变更。
2. 旁角色对固定材料先加一再减一；当前角色投影原串恢复相同，但旧隐藏版本已失效。原 C160 拒绝且无保存。保持原串相等、隐藏版本不等的独立条件，不用值变化代替同值旧凭据。
3. 兄弟角色外部合法金币变更，当前角色旧输入仍合法；C160 成功，持久兄弟新值保留，但当前会话的兄弟名册/raw/隐藏版本保持旧值。随后不经 C7，直接原 C4 选取兄弟，验证沿旧名册输入执行的真实全响应和持久结果。

## 实际通过

- 原 Source：3 个 C160、2 拒绝/1 成功，后接直接 C4；使用原完整 DispatchTestSerializedAsync，不人为替换 Selected 或重置 hidden revision。
- Native SQL：3 个实际保存服务调用、4 帧，逐步执行合法外部写入并强比每一步全部物理状态、原 Selected、名册及 token。没有用 Source 最终状态替代被测提交。
- Native 真实 TCP：同 3 命令加直接选取兄弟，共 121 帧；前置、归档、外部写入和所有后检查都核账户/全角色 raw/世界 revision+globals/全部文档。C637 原只读 ACK 作完成屏障。
- 两条 exact、受影响格式与严格 Clippy 均通过；本轮临时库/用户清理 true。

主输入 SHA256：`0b312d4e4947110845ec82372496ee78af7f73d58d187fa578f167643fe6faba`。完整输入、凭据配置和原日志只保留本机私有目录。

默认计划：`tools/local-parity/gold-contract.ps1 -Suite selection-gift-authority-fd72 -Plan`。

复跑加 `-Execute -AdminDefaultsFile <管理defaults> -CargoTargetDir <独立target> -ReuseSourceConfiguration <本轮私有synthetic-replay.json>`。保留固定源、实例身份、离线包与本轮资源隔离；重放不重建 Source。首次执行亦可传已核固定 `-CSharpReferenceAssembly`，与首批相同 SHA。

专用 CI：`.github/workflows/rust-native-selection-gift-authority-fd72.yml`；精确分支 `feat/prd-selection-gift-authority-candidate-20261230`。不把本家族的三个外部变更样本推广成所有选择礼包、跨账号、活动、宠物或成长奖励的证明。
