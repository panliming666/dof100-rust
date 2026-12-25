# 原版武器品级：第二低 ID 闭域

固定 C# d00c43f849ffa1b519cf63bbcdad73f3362f3036，原 `WeaponRules.Pvf.cs` blob88fa59599e4811a78845aeb4d786e9b07d94c592 中前19个范围之后、500000开头范围之前的74个原始闭范围（29000..39399，存在多个间隙）。对这些范围展开后的3125个模板，逐个从原版 `equipment-meta.json.gz` blob232d3b002d535c121039b42a251a81a2069b78b1 实际解压 CRC e6c73900，4326620B，获取全部原品级/等级及原始第三列；另从 `wear-sale.json.gz` blob92734eb0 实解 CRC80208c62，逐项核对原槽11。来源当前 C# `EquipmentMetadata.cs` blob8e7b6bd04b4fb751b7eb116276b9d17953d064cc 第0/1列用于实际 Rarity/Level，第三未命名列只保留数字。

品级0..5各468/509/1104/663/311/70，模板排序的U32LE FNV1a指纹38324b7c0d2435ce。原等级0保留。与已核797模板完全不重叠，原模块不改变；这里只提供原数据的独立查找/枚举，未覆盖或范围空隙返回None。不使用 Mod fallback，不推断实际武器穿戴、品级显示、支付、消耗、奖励、伤害、网络、存档或玩法。

`cargo test -p dof100-domain --test native_weapon_grade_legacy`
