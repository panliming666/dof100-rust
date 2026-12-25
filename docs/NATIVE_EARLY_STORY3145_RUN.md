# 原版3145普通剧情房间观察状态（纯领域）

本模块依赖已核对 effective extended room catalog `native_early_story3145`，不重复演员表。

- C# dev30f2da79add3efad9f385814be0827d74a3b972e，`StoryRouteDoors.Pvf.cs` 79031d1848c826a815e1dfa55ca99606bdbe4c58，(3145,3) 原网格 AAJFE/BFGAA；字符减'A'的出入门 bit mask，双方必须合法相邻。原 `CanMove` 额外要求清怪只在 route.Quest==0；`StoryFullClear.cs` 82cf776e6c3d38c541da93a1646d755bd481e50b 的九个独立全清目标不包括3145。因此这里绝不增加 3145 全清才可走门的限制。
- `GameServer.SirocoQuestChain.cs` 5adc907314eac9d05567153d87181796042cbcda：当前 selected/route/phase Dungeon 且原门和其它条件合法，C45更新目标 MapId/Room，清本房 RoomKills，Phase=DungeonSelect，取该 map 的 KilledByMap，用原 N29 报告。当前角色与真实 C45 权限由未来 owner 验明，不能只因门存在就发 C45。
- `GameServer.cs` 632e62c48e27666dd98dda260954061579959c91 的 C37 仅当前角色且 DungeonSelect/Dungeon 有实际 dungeon/map，设置 Dungeon，然后原 ACK37/N30。观察层内部 ordinal 区分回访同房的不同加载，不是客户端字段；仅同一当前 visit 且已真实确认的 load/combat/move 才更新观察。
- KilledByMap 对应每 map 保存已观察敌对 placement，回访不清本次 run 既有集合。非敌对430、其他 map 的 placement、错误 template、旧 visit 或角色、未加载等不收录。重复观察仅返回 AlreadyObserved，不能拿来确认真实事件或奖励。
- 原 C# oracle 已真实覆盖六房28敌、首房四怪与正常 C45→DungeonSelect→C37→Dungeon；终局 original N31/ready 仍在单独验证。本模块刻意不实现任何结算、掉落、XP、费用、授权事件、角色持久化或网络，也不把观察集合当实际 clear receipt。
- 测试 `cargo test -p dof100-domain --test native_early_story3145_run --locked`。测试只是合成可信观察、校验原目录和状态转换；没有真实 C39 或实际角色。
