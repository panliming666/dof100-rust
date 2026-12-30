# 快捷品质偏好：F-251 独立文档组件

- Rust 起点：`50fa86dd0aa0315f0328571d7a5c29270068f6fa`。
- C# 目标：`fd72e69992bcdf9cf46257469944832420df8a28`。依据 `FreshRoot/GameServer.Shortcuts.cs` 中 `ReadGearPreferences`/`StoreGearPreferences` 与 `HandleShortcutAsync` 的 `settings`、`disjointsettings` 两支；`GmApplication.cs` 仅用于确认固定旧设置文件名。
- 出售设置文档 `gear-preferences-shortcut-sale.json`、协议版本2、未保存默认3；分解设置文档 `gear-preferences-shortcut-disjoint.json`、版本3、未保存为草稿15且保存前值须为-1。保存过的0不得当作缺省。有效 mask 0..255，保存前值不符拒绝，不更新其它角色。旧文件仅在无原生文档时要求明确导入；坏文档拒绝，不降为空/default。
- 仅实现经过现有可信入口确认的当前角色的纯文档读取/编辑计划（不建立角色授权）。保存成功的返回仍须由未来调用者在原序列化边界内真实写入后决定。计划保留其他角色字典条目和插入顺序；不读取旧文件，不执行导入，不输出完整文档给角色。
- 本地 Rust 1.88.0：实际运行仓库新测试文件 `apps/native-host/tests/shortcut_quality_preferences.rs`，6 tests PASS；同文件严格 Clippy `-D warnings` 通过，rustfmt 2024 通过。为避免无关 host 构建，使用独立临时 Cargo manifest、复用仓库锁定版本 serde=1.0.230、serde_json=1.0.157（preserve_order），从固定仓库依赖缓存 `--offline` 编译；未运行整个 native-host crate。

## 验收边界

该模块未接入生产宿主。原 C# 入口属于编译条件 `CN100_SHORTCUTS` 的本地快捷助手，尚未发现对应 Rust 安全入口，因此没有打开新的 GM、快捷操作、网络或真实账号路径；未连接 MySQL，未证明持久重启/重登或客户端响应。未运行独立 C# fixture（仅固定源码核对），非标准 JSON 整数键/重复别名边界尚未实测原 .NET 行为。F-251 只可记组件证据，不增加实际范围验收分子，不改用户的 PRD 统计。
