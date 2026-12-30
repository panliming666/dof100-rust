# D-073 遗忘之地既有次数展示：源空值和日期读修复

Rust 基线 `50fa86dd0aa0315f0328571d7a5c29270068f6fa`，C# 固定 `fd72e69992bcdf9cf46257469944832420df8a28`。源 CharStore.LostLand.cs（LandLeft）及 GameServer.LostLand.cs（PublishLandCountAsync），日期依据 GameServer.ElfProgress.cs（FestivalDay）。

现有 Rust `entry_dungeons::land_count` 已被普通选角城镇显示调用；源对 JSON 显式 null 与字段缺失均使用原读默认（day=-1、used/ticket=false）。原 Rust 显式 null 会拒绝整个展示；日期超出 i32 会被当作可比较 i64。此处仅修复该既有读函数的字段值语义。保留等级 25 门槛、未来日期 0 次、历史日 1 次、同日读 used/ticket 的顺序和未到同日字段不求值。出错不改存档；合法/旧档展示也不写档。既有 06:00 中国时间换日保留。

只执行受影响 native-host lib 的 `lost_land_count_tests`；合成的选中角色记录覆盖缺字段、显式 null、无对象、同日 0/1/2 次、边界整数、错误类型/超范围、等级门槛和北京 6 点换日。未接入新路由；没有入场、创建副本、扣出票、追加次数、邮箱投递或实际 TCP 验收。这不是 D-073（资格、入口及建运行）的完整交付，也不代表 D-074/075 或灵魂之冢、Gathering 已支持。
