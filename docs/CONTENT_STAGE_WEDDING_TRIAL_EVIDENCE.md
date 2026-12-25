# 阶段玩法：Lv30婚礼考验的原任务与单机改编边界

核验基线 Rust d061b0e、C# cca2b246488024c97cb8100f6690f1d1ab876f07、95 S5A9 48bed220。只比较固定源码及源测试断言；未下载外版PVF、未执行外版测试、不认定历史可用性或实际婚礼/角色状态。

|项目|当前CN100|95 S5A9参考源|
|---|---|---|
|等级和任务身份|[GameServer.WeddingTrial.cs](https://github.com/panliming666/dof100/blob/cca2b246488024c97cb8100f6690f1d1ab876f07/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.WeddingTrial.cs#L22-L40) blob9cfb1dda：特定司祭交互，Lv≥30及原任务前置/资格，按20737→20738顺序，已完成者不自动重复。|[MarriageResourceTests.cs](https://github.com/Cec1c/ServerS5A9/blob/48bed22004d8e8f5744936f1fab364c52f3e24c4/Server/DfoServer/SelfTests/MarriageResourceTests.cs#L61-L66) blob792c6a26 的同版PVF参数化源断言最低等级30、任务20737/20738；[MarriagePreparationTests.cs](https://github.com/Cec1c/ServerS5A9/blob/48bed22004d8e8f5744936f1fab364c52f3e24c4/Server/DfoServer/SelfTests/MarriagePreparationTests.cs#L29-L42) blob3737e59e 的合成任务定义同为30级、首任务5次通关、次任务前置20737。均是未执行的源断言。|
|首任务通关语义|[WeddingTrial.cs](https://github.com/panliming666/dof100/blob/cca2b246488024c97cb8100f6690f1d1ab876f07/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.WeddingTrial.cs#L44-L67) 明确“原双人条件改为五次单人普通清图，不创建关系”，且排除剧情、活动、训练类等未适用范围。|[QuestMarriageProgress.cs](https://github.com/Cec1c/ServerS5A9/blob/48bed22004d8e8f5744936f1fab364c52f3e24c4/Server/DfoServer/Game/Quests/QuestMarriageProgress.cs#L13-L35) blob2b3f029e 以实际已定义婚礼关系、两个不同成员及真实冻结共享实例为条件，不能用单人或当前任意队伍代替。|
|重复结算边界|[当前清图记录](https://github.com/panliming666/dof100/blob/cca2b246488024c97cb8100f6690f1d1ab876f07/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.WeddingTrial.cs#L70-L93) 匹配进入凭据、清图、存活和实际任务，单次仅递增一，最多五次。|[MarriagePreparationTests.cs](https://github.com/Cec1c/ServerS5A9/blob/48bed22004d8e8f5744936f1fab364c52f3e24c4/Server/DfoServer/SelfTests/MarriagePreparationTests.cs#L102-L146) 源断言故障回滚、双方共享清图后达到五次准备；另须原交付。不得把合成战斗与源码断言冒称真实客户端。|

两份源码的目标任务身份和等级一致，**首任务的单人/双人规则明确不同**。当前CN100是明示兼容改编，并非声称其与旧版原流程相同；没有证据说明86/90历史版本也使用此单人化规则，更不能据此恢复旧版婚礼系统或创建关系。四种阶段的等级上限均可能达到30级，只有实际角色满足原资格、合法任务/场景等条件后才可能参与当前已实现考验。该等级门槛并不证明历史阶段开放时间或任何奖励完成。

本次仅记录证据，不添加历史允许表、不更改目前默认100，不实施实际游戏任务/人物状态、关系、奖励或其他权限。
