# 原版装备耐久度只读显示

源 C# `Packets.cs` 95d9ca89 L11286–11297 ApplyDurability153：原 `RepairCatalog.MaxDurability` c2801673 的max<=0时不覆盖原模板字段；正max时无已存在当前耐久记录则显示max，存在明确 raw signed记录则 clamp(0,max)，显示为U16。本模块只使用明确观测模板ID、已有原模板显示字段、已证最大耐久和该行完整当前记录（KnownAbsent/Recorded），未知拒；max0代表明确已观察原无覆盖，不从缺失目录猜0。max负/超过U16、模板非正或超源正i32范围拒，不模拟unchecked截断。已观察负current可按原显示公式归零，并不改变其原记录。

只返回展示数字及来源；不决定维修、收费、实际可用性，不把展示值当真实装备状态，不修改实际耐久/角色/装备或权限，不构造实际消息、DB/网络、客户端。

测试 `cargo test -p dof100-domain --test native_durability_display --locked`：源0/max/known absence/clamp/宽度及未知边界。源公式合成，不是实际维修或客户端验收。
