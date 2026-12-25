# 原版等级100非武器装备静态数字子集

固定 C# `71493a591de50bbee3a6897eb9521ab3b64082ce`，`EquipmentMetadata.cs` 8e7b6bd0 的原 `WornSlot`、`Rarity`、`Level` 读取两份原数字表 `wear-sale.json.gz` 92734eb0 与 `equipment-meta.json.gz` 232d3b00。两gzip完整 CRC/ISIZE 已验证；原记录数82014与217751。仅提取两原表的交集，严格 level100 且原内部槽12..16或18..23，排序唯一正i32 item template ID，共3023项。没有提取价格、其他模板属性、资源、名称、图片或MOD补表；raw rarity仅原数字，不解释为实际类别或者佩戴权限。

原槽计数：12 449；13 599；14 439；15 499；16 499；18 96；19 89；20 89；21 91；22 92；23 81。原 rarity 0/1/2各42，3为104，4为1994，6为688，7为111（5无本范围记录）。独立提取 numeric FNV-1a64 对 (item LE四字节、slot、rarity) 顺序摘要为 c9a837077ddc151c，仅作精确全表回归，不是完整性/鉴权凭据。

纯查找和只读迭代，未知/不在子集返回None；不推断当前物品状态、装备适用、游戏类别、任何价格/扣费/收益，不修改装备、角色、权限、状态、DB/网络或实际客户端。不声称该范围外模板已迁移或实际游戏可用。

测试 `cargo test -p dof100-domain --test native_level100_nonweapon_metadata --locked`：全3023唯一排序、逐行查询、原源slot/rarity计数和数字摘要、原样例与超范围拒绝。
