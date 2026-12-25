# 原版武器品级静态目录：114及116编号闭域

固定 C# d00c43f849ffa1b519cf63bbcdad73f3362f3036，`WeaponRules.Pvf.cs` blob88fa59599e4811a78845aeb4d786e9b07d94c592 的114000000..116601516间全部189原闭范围（114段97/1287模板，116段92/1053模板，下一原范围400990031），共2340实际模板。逐项核原 `equipment-meta.json.gz` blob232d3b002d535c121039b42a251a81a2069b78b1 实际解码 CRC e6c73900/4326620B 全三列存在，另 `wear-sale.json.gz` blob92734eb0 解码 CRC80208c62 全2340原槽11。原 `EquipmentMetadata.cs` blob8e7b6bd04b4fb751b7eb116276b9d17953d064cc 第0/1列为Rarity/Level；第三列只保留原数值。

品级0..6各263/153/207/943/288/90/396，原0、6及level0、第三列0原样保留。排序U32LE FNV1a 4fa3938f8ac300e4。与既有23193模板完全不重复，复用描述结构，不改其他模块。未知或范围空隙返回None，不使用Mod fallback；无实际装备、交易、消耗、奖励、伤害、状态、网络、存档或客户端显示。

`cargo test -p dof100-domain --test native_weapon_grade_114_116`
