# 称号簿历史任务剩余数纯显示

固定 C# `fc0bf97` 的 `TitleBook.cs` blob
`a166518fab29b48250d55258ae7f30a672b5a170` L186–189：仅原 History 分支，
已观察的原等级达到该条 Minimum，且明确已观察的历史完成列表含其 Prior 时，
返回剩余显示数字 0，否则 1。其余称号簿规则不在本范围。

既有 `tests/NativeHistoricalTitleReadRegression/Program.cs` blob
`537103393f7c163a63a5d0dbec5d7c83aa5cbf7e` L98–125 的独立显示断言，
原 unrelated / level below minimum / exact prior and minimum 对应 1 / 1 / 0。
原专项已记录 [CI](https://github.com/panliming666/dof100/actions/runs/51822985224/job/160214012365)，本切片不执行该原回归的其他路径。

Rust 复用 [68 条原静态元数据](NATIVE_TITLE_HISTORY_METADATA.md) 与三条 RemovedSlot，
只接收明确观察的合成完整历史标志列表和等级；未知列表、等级或原项，以及移除槽位，
明确拒绝而不是制造一个显示数。0..100 的非法边界仅支持其中 1..100，
不声称异常原数据行为完全等价。输出只有原目录行、观察等级和剩余数，不表达实际任务完成、资格、解锁、补历史记录、授予或奖励，不接真实角色、状态、存档、数据库或协议。

独立纯测试：
`cargo test -p dof100-domain --test native_title_history_display --locked --offline`。
覆盖 68 条原行的明确空/无关任务、原前置但低于最低级、前置与最低级精确匹配及更高等级；
输入不变，未知、移除、非法等级拒绝。
