# 原版史诗碎片四字段静态目录

最新 C#71493a591de50bbee3a6897eb9521ab3b64082ce 实际读取 `EpicPieceCN.Pvf.cs` blob adf915cdd64bb27f02fb4d6e9f49a12f3b39c904，固定原 epicpieceinfo.etc 源注释。原 Recipes 1370明确模板，每项 equipment/recipe.Piece/Legendary/Epic，equipment 与 Piece 各1370唯一。原 `EpicPieceCN.cs` blob4c1596cd3dc27a772b153ad1006fca7ec5959073 只核字段含义，不移植兑换过程。

两独立静态索引分别按 equipment 和 piece 查同一四字段原记录，不猜其他模板、礼盒、历史活动、资格或原料数量。原两数值相同的1334条，原36/17的36条保留独立；原Legendary 12..36，Epic12..18。U32LE 四字段按equipment排序 FNV1a 8d66633cd5efc9fb，按piece排序 e5ebeee9878fce57。未知或ID类型错误返回None。

仅原版数据和纯测试，无兑换、角色资格、实际材料扣减、发放、资源/存档、请求/网络或权限。

`cargo test -p dof100-domain --test native_epic_piece_metadata`
