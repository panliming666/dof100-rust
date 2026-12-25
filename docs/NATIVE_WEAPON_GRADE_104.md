# 原版武器品级静态目录：104编号闭域

固定 C# d00c43f849ffa1b519cf63bbcdad73f3362f3036，`WeaponRules.Pvf.cs` blob88fa59599e4811a78845aeb4d786e9b07d94c592 的104000001..104040790间全部451原闭范围（下一原范围106000001），共2535实际模板。逐项核原 `equipment-meta.json.gz` blob232d3b002d535c121039b42a251a81a2069b78b1 实际解码 CRC e6c73900/4326620B 全三列存在、`wear-sale.json.gz` blob92734eb0 解码CRC80208c62 全2535原槽11。原 `EquipmentMetadata.cs` blob8e7b6bd04b4fb751b7eb116276b9d17953d064cc 第0/1列为Rarity/Level；第三列只留原数字。

原品级0..6各104/33/469/1269/268/64/328，原0和6保留；原始 level0 不以穿戴最低等级覆盖。排序U32LE FNV1a 3dd5d41bb1069136。与既有13492模板完全不重复；复用描述结构，保持其它模块不改。未知和范围空隙返回None，不使用Mod fallback。此仅静态元数据和纯测试，不涉及实际装备、交易、消耗、奖励、伤害、状态、网络、存档或客户端显示。

`cargo test -p dof100-domain --test native_weapon_grade_104`
