# 原版武器品级静态闭域

固定 C# d00c43f849ffa1b519cf63bbcdad73f3362f3036，以下不等于全量原版装备表，不执行装备判断。

- `EquipmentMetadata.cs` blob 8e7b6bd04b4fb751b7eb116276b9d17953d064cc 实际 Rarity / Level 从 `equipment-meta.json.gz` blob 232d3b002d535c121039b42a251a81a2069b78b1 读取第0、1列；该gzip实际CRC e6c73900，解码4326620B，217751条。只选原始表存在的记录，不用后续 Mod fallback。
- `WeaponRules.Pvf.cs` blob 88fa59599e4811a78845aeb4d786e9b07d94c592 前19个原始闭范围（27000..28334，有间隙）含788模板；`WeaponRules.cs` blob86e7ce4d8138a321796f3210189e37fcbe269142 明确列出的9个任务武器，均存在原始表。另以 `wear-sale.json.gz` blob92734eb0 CRC80208c62 实际核对797项原穿戴槽值11，仅证明它们属于原武器样本，不作实际佩戴逻辑。
- 797个模板保留原品级/等级（包括原0）/未命名第三列，按模板排序，FNV1a U32LE 0xbf909eb70dda6545。原品级0/1/2/3/4/5各121/154/264/163/80/15，不推断品级名称、升级、实际客户端显示或伤害。
- 未覆盖及空隙返回None，不推断全武器或其他装备。无实际穿戴、消耗、网络、奖励、存档。

`cargo test -p dof100-domain --test native_weapon_grade_metadata`
