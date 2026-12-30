# A-055：花篮任务页（仅独立只读展示组件）

固定源：C# `fd72e69992bcdf9cf46257469944832420df8a28`，Rust
`50fa86dd0aa0315f0328571d7a5c29270068f6fa`。

依据：

- C# `Activities03/GameServer.FlowerAttendance.cs` 中
  `FlowerTasks03.At/Available`、`PublishFlower03Async`。
- `DanjinAndFlower.Pvf.cs` 的 32 格计数、8/16/24/32 四个累计档位。
- 既有 Rust `festival-defaults.json` 中 FlowerDay、FlowerCount 与 Flower03
  的原始默认值。新 reader 只消费已经由既有账户读取器完成默认合并的 document；
  不对不存在或畸形的字段制造任务事实，不改写 document。

独立组件 `apps/native-host/src/flower_panel.rs`：

- 本人、已选角色、当前玩家、活动可见、原 MySQL 路径；源端活动可见、账户选中等
  条件必须由可信现有 host 提供，组件不是授权/开启活动入口。
- 未来日期不展示；当天和累计状态、旧负 Paid 掩码、跨日重置均为临时 read projection，
  不保存；四档位、当天次数、按钮状态与首次格数按原字段顺序。
- 37 字节展示结构为 detached layout，只用于当前模块测试；
  不是任何真实客户端响应证据、领取凭据或实际资格。

本地 Rust 1.88、与 native-host 相同 serde_json =1.0.157 preserve_order 的独立 Cargo
harness：9 tests 通过；rustfmt --check 与 Clippy --all-targets -D warnings 通过。
无 C# 实际发送、真实宿主、MySQL、Socket 或客户端验收。

生产 host 不应接入本候选为活动开启条件：现有 `JourneySchedule` 并未支持
2370，`NativeFestivalCatalog::require_supported` 仍拒绝非默认花篮进度。
源端发布还包括持锁前后再次验证、发送成功后的 session clock 和文字提示，需要在
真实入口、本人 durable document 与合法活动生命周期充分支持后独立闭环。
未实现事实累积、每日/累计领取、奖励、活动开关，未改任何资格；不得以 synthetic
stored progress 或展示按钮状态替代真实合法资格。仅 A-055 组件/静态证据；
不能计为完整需求或实际窄范围端到端通过。
