# C46 原版普通剧情结算请求及窄 N34 展示

C# `GameServer.cs` blob6b604b0d86baf13cfe3c87acf36f9ae4d06bd096 L5755–6050，普通分支明确不发 standalone C46 ACK；须真实 SettlementStarted、尚未 SettlementPublished、选角和账户，实际结算保存后发布。rank=body[10] 若存在、否则0；完整body保留，其他特殊玩法对 body 的规则不解释。原 Packets.cs blob95d9ca89daff35a5d07bf647985a7ee5d35be17d L12713 单成员 PlayResult 16B：0,u32 elapsed,0,rank,1,1,u16 member,u32 elapsed,0。elapsed来自实际进入时间差且被夹到0..2147483647。

真实 C# `NativeJob9EarlyStoryOracle/Program.cs` source8935358，run51739917156/job159948199035（53c63097，整轮 success）：普通3145 dungeon3 boss map76126，实际 C46 输入16零；真实日志 role1 elapsed557ms rank0、N34 len16、N35 len293，实际结算保存及同轮重放不发第二结果/EXP/写入均 PASS。测试的 N34 正文由真实日志值和原构造器推导，不伪称原始完整十六进制捕获。账户编号仅合成描述。

本次仅观察同owner/role/任务/副本/地图普通solo真实已清终局、Dungeon相位、由未发布到真实已保存新结果，明确同一个成员及实际elapsed/rank，并限制已观察16零请求，准备 N34 展示体。其他原请求仍保留字节并表达 rank 有无及原普通 fallback，不准备成功。描述输入不是业务权限、真实提交或完整结果；无 C46 ACK、N35/XP/奖励/牌/发奖/结算状态改变或网络发送。
