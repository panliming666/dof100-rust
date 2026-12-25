# 原版武器品级静态目录：109编号闭域

固定 C# d00c43f849ffa1b519cf63bbcdad73f3362f3036，`WeaponRules.Pvf.cs` blob88fa59599e4811a78845aeb4d786e9b07d94c592 的109000001..109040482间全部199原闭范围（下一原范围114000000），共1848实际模板。逐项核原 `equipment-meta.json.gz` blob232d3b002d535c121039b42a251a81a2069b78b1 实际解码 CRC e6c73900/4326620B 全三列存在，另 `wear-sale.json.gz` blob92734eb0 解码 CRC80208c62 全1848原槽11。原 `EquipmentMetadata.cs` blob8e7b6bd04b4fb751b7eb116276b9d17953d064cc 第0/1列为Rarity/Level；第三列只保留原数值。

旧797中的109040035、109040037继续从旧模块读取，故新增1846。品级0..6各93/40/235/944/202/93/239；原0、6及原level0、第三列0保留。排序U32LE FNV1a 7fcbb836fb138b7c。与既有21347模板完全不重复，复用描述结构，不改其他模块。未知或范围空隙及已核两项返回None，不使用Mod fallback。静态数值及纯测试，不涉及实际装备、交易、消耗、奖励、伤害、状态、网络、存档或客户端显示。

`cargo test -p dof100-domain --test native_weapon_grade_109`
