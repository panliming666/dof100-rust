# 原版副职业提取器静态元数据

固定原 C# d00c43f849ffa1b519cf63bbcdad73f3362f3036 的 `ExpertJobs.Pvf.cs` blob cb32c2713422071e6fee63f483fd5fa6a09f8675（原 CN100 expertjob.lst / .exj / stackable recipe 生成表）。

- Tools18：原 job1/2/4 各6，保留 MinLevel、Rank、MinExp/MaxExp 原始数值；不计算副职业熟练度、权限或升级。
- Extraction 108：全部18工具各对应原 rarity0/1/2/3/5/6 的品种和 decimal 倍率，4/7 无原条目返回None，不猜。每个 decimal 用分母10000精确表示（0.0345 -> 345，不使用float）；只提供原倍率与原product，不计算或实际获得数量。
- Recipes 仅对应上述18工具的原配方，保留原job/rank/product/count、输入顺序和数量（2600620 是2600478×1、3035×200、3037×800），无实际材料扣除/生产/收益；其他配方包括已经独立验证的2600141仍不属于此静态范围。
- 原表按模板、(tool,rarity)、recipe分别排序，U32LE FNV1a 指纹 b54f53c4725865ea / f4827d1e428caf19 / da0ab5f85ce556ee（配方词序含输入项数）。

当前 Rust 已有单一原提取器观察及单配方/副职业等级独立模型；此模块不更改它们，不实现C26/C238、真实佩戴/消费/交易/奖励/角色状态、网络或存档。

`cargo test -p dof100-domain --test native_extractor_metadata`
