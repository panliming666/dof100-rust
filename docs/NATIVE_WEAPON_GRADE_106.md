# 原版武器品级静态目录：106编号闭域

固定 C# d00c43f849ffa1b519cf63bbcdad73f3362f3036，`WeaponRules.Pvf.cs` blob88fa59599e4811a78845aeb4d786e9b07d94c592 的106000001..106040727间全部504原闭范围（下一原范围108000001），共2713实际模板。逐项核原 `equipment-meta.json.gz` blob232d3b002d535c121039b42a251a81a2069b78b1 实际解码 CRC e6c73900/4326620B 全三列存在，另 `wear-sale.json.gz` blob92734eb0 解码 CRC80208c62 全2713原槽11。原 `EquipmentMetadata.cs` blob8e7b6bd04b4fb751b7eb116276b9d17953d064cc 第0/1列为Rarity/Level；第三列只保留原数值。

旧797中的106040148、106040150、106040494继续从旧模块读取，故新增2710。品级0..6各110/39/449/1300/274/205/333，原0和6保留；原始 level0 不以其它规则覆盖。排序U32LE FNV1a f533765d0814c683。与既有16027模板完全不重复，复用描述结构，不改其他模块。未知/范围空隙/先前已核模板返回None，不使用Mod fallback。静态元数据和纯测试，不涉及实际装备、交易、消耗、奖励、伤害、状态、网络、存档或客户端显示。

`cargo test -p dof100-domain --test native_weapon_grade_106`
