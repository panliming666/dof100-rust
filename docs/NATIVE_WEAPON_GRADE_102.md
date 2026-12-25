# 原版武器品级静态目录：102编号闭域

固定 C# d00c43f849ffa1b519cf63bbcdad73f3362f3036，`WeaponRules.Pvf.cs` blob88fa59599e4811a78845aeb4d786e9b07d94c592，102000001..102040767间全部422原闭范围（下一原范围104000001），共2498实际模板。逐项核原 `equipment-meta.json.gz` blob232d3b002d535c121039b42a251a81a2069b78b1 实际解码 CRC e6c73900/4326620B 全三列存在、`wear-sale.json.gz` blob92734eb0 解码CRC80208c62 全2498原槽11。原 `EquipmentMetadata.cs` blob8e7b6bd04b4fb751b7eb116276b9d17953d064cc 第0/1列为Rarity/Level；第三列只留原数值。

原旧797闭域已有102030225、102030227，故此模块只新增2496，明确没有重复原值（旧模块查找不改）。品级0..6各102/34/393/1265/272/106/324，原0/6都保留，排序U32LE FNV1a df5f7882d594dd30。独立只读查找/枚举，不给未知或间隙补默认，不使用Mod fallback，不推断品级真实客户端显示、等级穿戴规则、交易、消耗、奖励、伤害、状态、网络或存档。

`cargo test -p dof100-domain --test native_weapon_grade_102`
