# NPD3 原版普通剧情 C46 清图候选

纯观察准备，无真实提交、奖励、客户端/账号/网络或会话恢复。原 C# pinned ea113d3804：GameServer.StorySettlement.cs e6d43ae1、CharStore.RaidCards.cs c7b94c03、DungeonRewards.cs 2b0835a2、GameServer.AutomaticCards.cs 9e1a61fe。实际 158 PASS source oracle run51776314820/job160065171839：XP6604→7972、Lv5/SP120/TP0不变、ready[3145]、角色 Gold0、真实 normalized 完整42账户字段不变、world54→55、重复55且零结果，原同entry pending free与clear receipt exact ticks；paid round一次冻结，不是持久字段。另一实际样本卡不同，不做固定奖励。

原始 numeric pool：dungeon-rewards.json c00ab020（4012源行），card-reward-items.json 423535a1，wear-sale.json.gz 92734eb0（gzip CRC及length验证），EquipmentMetadata.cs 8e7b6bd0；按实际 Card() 原范围、固定 exclusions、named+wear 11..23、rarity0/1/2、Lv<=5、top5及top-5过滤；在明确无活动 MOD title补入的原始范围内 414 非重复ID，保留原表顺序，仅存必要数字，不复制原始资源。13个低级候选无原wear记录，closed无补入时源WornSlot=-1排除。Free/paid都是实际观察候选源事实；只证明池中成员和原范围，不虚构原 RNG index，不自行抽取。level5金850..1150。

NPD2保留历史，仅加crate-private描述性observer getter；NPD3是独立canonical当前 XP/NCA1，roleRev+1 assetRev不变，复用实际source清图公式和terminal条件，两个精确u64 entry ticks相等+free item/gold，paid只存在未提交观察 round，不写入payload、不从decode恢复、不发金币/道具。CRC与规范编码只验证结构，无法证明实际历史来源。账户规范仍需NAA1完整源字段与真实事务后读回；此处显式完整账户不变候选和活动/宠物/任务副作用未知拒绝，不能借描述布尔当实际证明。实际v20待独立库C46触发、rollback/restart与v19真实前置，不声称已提交或测试运行。
