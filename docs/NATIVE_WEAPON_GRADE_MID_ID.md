# 原版武器静态品级：500000..835003

固定原 C# d00c43f849ffa1b519cf63bbcdad73f3362f3036，`WeaponRules.Pvf.cs` blob88fa59599e4811a78845aeb4d786e9b07d94c592 中从500000起、下一原范围2200000之前的73个实际闭范围，最大模板835003。范围之间存在空隙，共2528条，逐项从原 `equipment-meta.json.gz` blob232d3b002d535c121039b42a251a81a2069b78b1 实际解码（CRC e6c73900，4326620B）取得三列，逐项另核 `wear-sale.json.gz` blob92734eb0，CRC80208c62，原槽11。实际 `EquipmentMetadata.cs` blob8e7b6bd04b4fb751b7eb116276b9d17953d064cc 第0/1列作为 rarity/level，第三列只保留数字。

2528条原品级全为5，原等级0保留，按模板排序的U32LE FNV1a 指纹187e60a06febb499。并非整个编号区间均存在，不推断品级名称或客户端实际显示。与此前797+3125已核武器目录不重叠，原模块不改；单独查找/枚举，未知或空隙返回None，无 Mod fallback、实际佩戴、支付、扣除、伤害、奖励、网络或存档。

`cargo test -p dof100-domain --test native_weapon_grade_mid_id`
