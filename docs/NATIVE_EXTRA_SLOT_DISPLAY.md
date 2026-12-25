# 原版额外装备栏显示位只读转换

C# `CharStore.cs` 471481ee 的 `GetEquipSlotStat` 源 ex_equip_slot_stat：原注释明确649辅助装备位1、650魔法石位2、2636耳环位16。 `CharStore.GmPanelRole.cs` 32b845b8 原面板 extra 显示值为 raw & 19。 `Packets.cs` 95d9ca89 Mode1Dynamic 原 display byte来自raw；另有原宠物位32，不等于上述三个显示位。本纯模块保留已观察的合法byte原值0..255，仅描述三项显示位与mask19，不解释其他位，不构造实际消息或全stats区域。未观察、负数、超byte范围拒绝（不模仿原 unchecked byte 截断的历史异常输入）。

仅转换原始显示数值，不根据等级、任务完成、持有或材料推导实际装备栏状态，不实现实际解锁、佩戴许可、角色认证、任务操作、状态修改、发放奖励、DB/网络或客户端。没有真实负数UI/装备栏问题修复证据。

测试 `cargo test -p dof100-domain --test native_extra_slot_display --locked`：可证原位与混合示例、全部256原byte值、缺失及非法原宽度边界。
