# C25实际生产提交后的一觉材料 N561 完整规划（待验证）

固定 C#57de1c829bbfd0afaaf9f5be7b69d5b619ecd869：RogerProduction.cs blob9256c8cc实际提交后发送 N561；Packets.cs 95d9ca89 ActiveQuestList按任务号升序，u32 count + 每条u16 quest/u32 progress；CharStore.QuestCompletion dc064f4 与 quest-collection-drops.json 50134411 的已验证16个一觉材料普通 collection objective。参照已合 NativeAwakeningMaterialService 和原七项只读 NativeCollectionService。

兼容新入口：可信角色版本、完整原始/有效接受列表（两集合一致、无重复）、真实有效完成与原job/grow，绑定实际 C25 CommittedRogerProduction 私有成功回执。支持原7项加至多一个当前职业匹配的原16个材料任务；任何未知、被过滤、重复、过期、不同职业、阶段、前置不满足或源数据未知时，整份不输出，双方完整空列表不通知。完整性须从未来可信原版任务宿主获取，不可用合成QuestJournal或客户端自报，不因本地测试具备原版会话。一次真实仓储读取必须完整等于已提交记录，原两类计算复用同一读回角色；旧7项API保持不变。

新专项真实合成 C25 recipe5076 生产3155：已有99个材料+本次1，实际提交扣1400金并新增材料使任务974原缺失bit2清零；混合676仍缺无色，输出升序完整列表；锁住3150时该缺失位仍保留。验证 wire body encode/decode、读回无额外资产变化、可信前置/职业/阶段、错误集合、旧入口兼容、错身份及并发修改失效。五具名 `cargo test -p dof100-server --test active_quest561_materials --locked` 未实际执行，待统一CI。此处仅离线规划，不再扣料/费用，不执行觉醒、奖励或任务完成，不发送实际网络/ACK。
