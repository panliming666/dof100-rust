# 原版阵营 C32 放弃的专用 CAS（待验证）

固定 C#57de1c829bbfd0afaaf9f5be7b69d5b619ecd869 的 GameServer.cs ae219330 case32、QuestObjectives.cs abf06410 AbandonRegularQuest；epic-quests-meta.json f082f9c5 的锁定任务、父子列表不含3868/3869。源规则只需raw accepted且未completed；不能加入答题所在Town、job、level、前置3867或是否ready门槛。原角色/账号一致，本实现由可信当前选角宿主另绑定角色版本。原事务清对应accepted及quest progress（含wisdom ready和answer），只清该问答，保留prior choice、另一答案、completed与其他字段；无耗材、金币或奖励。75项原版C#合成DB回归 b7dd37bf 验证放弃清除、随后重新接取可再答；Rust本阶段不实现C31重接。

复用已核 `QuestCommandRequest::decode(QUEST_GIVEUP32,...)`：2/3字节从0读quest；>=4从2读quest；prefix/尾部不作为身份也不猜语义；qid范围1..29999，本服务仅3868/3869。原成功body1,qlo,qhi，随后N345/N561/N342/N21；本阶段只返回实际保存的角色回执，不生成ACK或通知、不接真正网络。错误/未知提交不映射成功，不重试。

原V5原始任务状态必须明确存在；纯C32候选移除指定accepted、清其answer及ready，其他角色字段不变，通用save guard继续拒绝任意原版状态改写。专用CharacterFactionAbandonRepository由真实current/version读取、同锁CAS+1；Memory/File及隔离MySQL使用既有真实原子提交/锁/row readback机制，无需改变SQL schema或V5格式。重复/已完成/不存在拒绝并无额外写入。应用先校验真实row预测，专用repo严格保存，独立readback逐字确认完整回执。无真实账号或用户数据。

六具名应用专项（Unix含真实文件重开/重复不rename）；既有MySQL native_faction两ignored测试入口扩展独立角色18002/18003/6900，旧18000/18001/900/1900答题用例不变；真实两连接同version只1成功、角色6900触发器拒绝UPDATE回滚，重启原fixture后读回。追加标记 MYSQL84_V1_NATIVE_FACTION_ABANDON_CONTRACT_PASS / MYSQL84_V1_NATIVE_FACTION_ABANDON_RESTART_PASS；仍仅使用现有独立V1 MySQL fixture，无新schema/真实数据。初稿尚未实际执行，等待统一CI。
