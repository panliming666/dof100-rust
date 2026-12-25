# ASCII原生Memory 7115固定金币实际事务

证据见 [NATIVE_FIXED_TUTORIAL_GOLD.md](NATIVE_FIXED_TUTORIAL_GOLD.md)，原 GameServer.Tutorials.cs 97eeb3514cee03fd79aa9f33c5a5d394b80882dc 固定 key415/actor412/room2→18、key421/actor416/room3→17，且原调用 GrantDungeonLoot(row,$"pickup:{s.DungeonEnteredAt.UtcTicks}:{key}",...,gold:amount) 使实际每run/key领取唯一。当前synthetic host预分配的真实独立run NonZeroU64不是原始时间戳或实际客户端权限，仍须每run独立可信当前地图、真实actor死亡及已发布原定Op38_Clear170事实，拒绝客户端C43/C39自报、未发布、任意数额及其它地图。

唯一ASCII实际原生Memory角色live_gold由真实birth已证0初始化，历史birth_profile仍原始0；角色私有实际领取记录(run,key)仅由成功事务添加，防重开同run session绕过本地pending。真实start_tutorial仅7115初始化一份纯gold状态并绑定当时world rev；其他教程不支持固定金币。可信发布观察在same repo/session/realm/owner/id/current full role/world及当前run scope核验后记录pure pending。实际pickup仅key+当前scope：同唯一RealmMode ASCII RwLock重查、使用真实role live_gold及原pure staged_pickup计算，原pure状态未消耗。checked world与role版本各+1，暂存新的真实余额、receipt set和角色快照一次发布；成功后仅不失败的同session.before、world revision与pure候选状态替换，不重置run/token或结算权限，不接受外部角色状态更新作为可重绑定。失败/未知/overflow/交错修改不消费pending不写入。真实提交receipt含当前已保存角色和前后金币计划；Memory-only，不是持久SQL/File、客户端N14/C43 ACK或奖品执行。

正常原版合成教程后续终点、真实完成、固定Lv2、正常return plan及已证Town技能事务依旧使用这个自己成功更新的角色快照，余额保留18+17=35；装备/角色EXP/技能、任务、Cera与其版本、roster及其版本、ID next、他角色原样。无任意掉落、金钱消费、活动或真实玩家。进程重启无法恢复，PINNED/旧Character/真实客户端网络不在此范围。
