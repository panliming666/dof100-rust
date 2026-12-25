# 原武器品级静态闭域：100330146..101501192

固定 C# d00c43f849ffa1b519cf63bbcdad73f3362f3036 的 `WeaponRules.Pvf.cs` blob88fa59599e4811a78845aeb4d786e9b07d94c592，从100330146起、102000001下一原范围之前的717实际闭范围。共3721模板，原 `equipment-meta.json.gz` blob232d3b002d535c121039b42a251a81a2069b78b1 实际解码 CRC e6c73900/4326620B，逐项全部原始三列存在；另实际解压 `wear-sale.json.gz` blob92734eb0 CRC80208c62，所有样本原槽11。原 `EquipmentMetadata.cs` blob8e7b6bd04b4fb751b7eb116276b9d17953d064cc Rarity/Level为第0/1列，第三列不猜含义。

品级0..6各106/44/554/1893/288/464/372，原值6不截为5；原等级0及第三列0保留（如101040717，原WeaponRules的穿戴最低等级覆盖是另一规则，不能据此修改原metadata）。排序U32LE FNV1a 指纹134f6b8f336f9346。与先前7275模板闭域完全不重复；复用同一描述结构，其他模块不改。未知/空隙返回None，不采用Mod fallback。没有实际穿戴、状态、消耗、交易、伤害、奖励、网络、存档或客户端显示实现。

`cargo test -p dof100-domain --test native_weapon_grade_100_101`
