# 原版装备栏内部索引到显示索引纯转换

原 C# `CharStore.cs` 471481ee L726 ActorSlotForEquipSlot 明确内部11..24的下列映射：11→12、12→15、13→14、14→18、15→16、16→17、17→13、18→22、19→23、20→25、21→19、22→20、23→21、24→11。原 `CharStore.Vagabond.cs` b579c218 L8–10 明确 OffHandSlot=25，因此原表25→24；该源同时注记 internal24 为原 avatar 显示11，不能把它与副手混淆。仅描述原静态索引，不代表物品类别/真实佩戴状态。原未知default透传不在闭合范围，Rust只接受观察到的11..25内部值或明确拒绝缺/未知。

保持已有starter六位映射不变。本模块仅单向展示值，不实现反向请求转换、发包、角色装备许可、装备栏解锁、任务、真实装备移动、真实角色状态、奖励、DB/网络或实际客户端。

测试 `cargo test -p dof100-domain --test native_equipment_slot_display --locked`：15完整数字行、原avatar与offhand区分、未知和宽度边界。不是实际佩戴/客户端验证。
