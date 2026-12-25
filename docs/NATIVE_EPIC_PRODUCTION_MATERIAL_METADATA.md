# 原史诗制作材料整数静态目录

最新 C# c0c76691b79f62b469f481fa672797bdefd9dcea 实际读取 `EpicProductionCN.Pvf.cs` blob b3c8891a0342098030fe96a9328d3c5220c6bd93，原 Points 整数 switch 中全部337个明确材料ID，五组原值100/120/150/300/500各161/149/24/1/2。材料ID排序U32LE FNV1a ea92e40a8c9bbc50；原3033→100、3038→120、10099774→150、10099775→300、10158124/10088692→500。未列ID返回None，不使用原 switch 默认0来猜模板。数值只读，不计算或估算实际积分、不判断资格、不执行转换、制作、支付、价格、材料扣减、奖励、角色状态、请求、网络、存档、认证或权限，也不移植职业选择目录。

`cargo test -p dof100-domain --test native_epic_production_material_metadata`
