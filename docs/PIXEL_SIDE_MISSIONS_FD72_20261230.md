# A-142 像素勇士支线任务：只读资料组件

- 固定源 C# `fd72e69992bcdf9cf46257469944832420df8a28`，Rust 基线 `50fa86dd0aa0315f0328571d7a5c29270068f6fa`。源依据 `Activities03/SideMissions.Pvf.cs`、`GameServer.SideMissions.cs` 的 `SideLog.At/Value` 与 `GameServer.PixelView03.cs` 的支线展示循环。仅活动 601，不涉及活动 2557、飞空艇窗口、事实累计或领奖。
- 4 日常与 18 累计任务的定义、源顺序、类型参数、目标和奖励描述与固定源逐项核对。两类可以有同一数字 ID，但读取独立 Today/Total 和 DailyClaims/OnceClaims。当前日期比存档日期新时，只读投影清除日常进度及领取标记；保持累计信息。当天或更早日期保持原值；源展示不裁剪旧值。任何读操作均不改原账本，也不凭展示认定可领资格。
- 本地 Python 逐项核对两份固定源码中的 22 条有序规则和完整字段一致；Rust 1.88.0 对 `crates/domain/tests/native_pixel_side_missions.rs` 使用 `rustc --edition 2024 --test -D warnings`，4 tests PASS。独立无依赖临时 Cargo manifest 对同一测试严格 Clippy `-D warnings` PASS；rustfmt 2024 和 diff --check 通过。
- 当前未发现已支持的 Rust 像素活动展示宿主入口；本模块尚未接生产宿主，只消费由可信调用方确认归属及日期的既有状态，不接受请求选择账号，不创建活动、发奖或资格。未运行 C# 实际 oracle、MySQL 或客户端网络；A-142 仅可记组件证据，绝不是独立真实交付。A-143/A-144 等未改变。

O-029（部署隔离）仍待明确部署授权和真实目标；当前未建立实际可验证的部署 manifest，未新造格式或更改监听/转发/网关/数据库配置。故本批改选独立 A-142，只实现以上源支持的纯显示模块。
