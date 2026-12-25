# 原版晶块/灵魂固定槽共享材料 wire 投影

C# 当前89c2ae96840ac2fd2b6a8e8f2e356e137809f520，CharStore.cs d080d6d69761aa63a473188e27867a36c65bdd3d L1717–44 12固定ID 363–374（旧存档 per-role 是待修的账户材料权威，不是 wire 格式变化）；GameServer.cs L1258–1300 C19 list36/37仅主包0别名，36旧354..358+9，3262旧359→368仅兼容，ACK原 list/source保留，实际目标为规范槽。C35/C623是移动定位，不是材料交易。Rust现有 `MoveItemspaceRequest` / `MoveItemspaceReply` 与 `InventoryNotification` 已支持原 N13/N14，故不新增opcode/仓库界面。

Packets.cs blob95d9ca89daff35a5d07bf647985a7ee5d35be17d L11199–11225 / L11617–11636：N13主背包 container0、extraSlots+rowCount u16、153B row(slot u16, item u32,count u32,属性143B)；N14同一row加3B [0,1,0]；源清空行MAX/0。原测试 NativeExpertFixedCubesRegression / NativeKiriLegalCubesRegression / NativeEnchantFixedMaterialMySqlRegression 真实固定槽消耗合法规则，与账户池后续权威集成相分离。旧金色3262实际121..176兼容由原规则/账户迁移处理，本层决不合并、迁移、加总或给它新位置。

只接收上游完整明确实际账户池的12条原模板/原槽/已知计数及明确无属性；内部已知0不是N13物品行。提供同一账号/角色/账户与角色版本标签的原完整非池主包，投影正数固定槽、严格保留其他行属性与extraSlots，任何固定槽/原模板重复或旧镜像拒绝。前后明确同账号同角色且账户版本前进、角色版本不回拨，才从实际差异生成既有N14；已知清零使用MAX/0。标签非授权或实时权威，须由上游实际提交/当前观测提供，不以此声称真实共享完成。无存储/真实迁移/写库/通知发送/N916推断。
