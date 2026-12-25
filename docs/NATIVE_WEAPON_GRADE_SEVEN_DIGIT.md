# 原版武器品级静态目录：七位编号闭域

原 C# d00c43f849ffa1b519cf63bbcdad73f3362f3036 的 `WeaponRules.Pvf.cs` blob88fa59599e4811a78845aeb4d786e9b07d94c592，从2200000至2747842全部146实际范围（下一源范围起100330146；有真实空隙）。825实际模板逐项通过 `equipment-meta.json.gz` blob232d3b002d535c121039b42a251a81a2069b78b1 实际解压（CRC e6c73900，4326620B）获得三列，并与 `wear-sale.json.gz` blob92734eb0 实际解压 CRC80208c62核对全数原槽11。原 `EquipmentMetadata.cs` blob8e7b6bd04b4fb751b7eb116276b9d17953d064cc 第0/1列为Rarity/Level；第三列只留原数字，不能推断含义。

原品级0..5各4/37/518/265/1/0，保留等级0及第三列0；按模板排序 U32LE FNV1a 指纹813e631daefd2a00。与既有797+3125+2528目录不重复；复用既有描述结构，不改变其他模块。未知/空隙返回None，不推断其他编号或Mod fallback，未实现任何穿戴、品级变换、实际伤害、消耗、交易、状态、网络、存档或客户端显示。

`cargo test -p dof100-domain --test native_weapon_grade_seven_digit`
