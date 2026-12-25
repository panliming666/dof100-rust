# 原版疲劳药静态目录

来源：C# 固定提交 d00c43f849ffa1b519cf63bbcdad73f3362f3036 的 `FatiguePotions.Pvf.cs`，blob `39b2d78a392f980a499ef65e15c82d1050886f45`。源码注释 FIX-0008 / 47-疲劳药剂.tsv；以下仅复核实际当前 C# 数值，不声称完整 STK 或旧版兼容。

- Available：33 条，保留 Amount、Daily、CooldownMs、MinLevel、MaxLevel、Below 全原始数字。毫秒和 0 值不改义。
- Sources：354 个唯一 ID，包含全部 33 条；其余 321 项只有来源识别，不补数值。明确日期/过期变种不得由来源集合推为可使用。
- CashShop：490706432、490706433、490709073；原注释的每角色一次是购买限制，不是使用限制。仅保留分类和原始 daily=0。
- 查找分类仅描述原版目录：Catalogued / SourceOnly / Unknown，不是实际角色当前使用资格。没有实际疲劳恢复、购买、库存扣减、票据、日界、冷却、活动重启、网络或存档代码。
- 验证：固定原始数值按模板排序，U32 LE FNV1a 指纹 Available 0x03ad51c182911384，Sources 0xe5e5e0917073957e；本模块四个纯回归。

`cargo test -p dof100-domain --test native_fatigue_potion_metadata`
