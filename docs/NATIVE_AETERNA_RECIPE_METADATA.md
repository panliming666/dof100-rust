# 原版永恒大陆制造静态目录

最新 C# 71493a591de50bbee3a6897eb9521ab3b64082ce 实际 `AeternaCN.Recipes.Pvf.cs` blob9047de21538536d06cb5d5085febc51378016ff1，来源注释 ilrustrea_manufacturing.etc。与 `AeternaWorkshop.cs` blob442af0fc9c3f171e87f16303daa6045266cd4f1a 中原 Recipe/ Product 定义核字段：Id/Level/Limit/Seconds/Ingredients/Products，产物原Line/Item/Count/Weight/Great。静态保留91配方、347输入pair及652原产物行；原产物Great 0/1共354/298行。原顺序保留（如配方2先line2再line1，共400行）；未知ID不补默认。

原源U32LE FNV1a 39e452d18cc1d20b，词序为source键、source record Id（两者原相同）、Level、Limit、Seconds、材料条数/每项、产物条数/每项五字段。原Weight与Great只作为源数字保留，不计算概率、抽取、权重选择或实际产生物品。原Seconds/Limit/Level只描述，不执行资格、计时、生产、领取、奖励、资源扣减、角色状态、网络、存档或权限。没有移植 Workshop/角色服务。

`cargo test -p dof100-domain --test native_aeterna_recipe_metadata`
