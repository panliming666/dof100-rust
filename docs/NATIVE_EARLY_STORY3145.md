# 原版 3145 初期剧情副本源目录（未接真实角色）
 
C# 100CN dev `30f2da79add3efad9f385814be0827d74a3b972e` 的独立源码核验；不迁移 86/90/95 的 ID 或放宽原规则。

- FreshRoot `epic-quest-layouts.json.gz` blob `91ea24f928343886944334e5619232e0beb40fb2`，解压 CRC32 0bf939c0、长度 204888；3145/DGN3/maze1, First=76121, Boss=Target=76126。
- `epic-quest-rooms.json.gz` blob ef88fe9c（已核 CRC32 bc1c666e、长度 801817），基础目录含六房放置 ID、模板、基础 Lv5、敌对列表和终点 boss 标记，但不是最终服务端房间。`extended-quest-rooms.json` blob 304a7bcd1aeab55d93a287a1dd484249ff85e083 明确覆盖全部六房；`Packets.ExtendedRooms.cs` d499f43c000c5d13c95f9083f28553d12b333321 实际先加载 gzip 再用同 ID 的 extended 行覆盖。采用最终覆盖：所有演员 Lv3，唯76125/427为Lv5；仅终点明确 Teams 429=100/430=0。保留无显式 Teams 为 None，不擅自从此推断伤害或经验。76126 的 430 是非敌对原始放置，不属于敌人。未推断未说明的 actor 坐标/属性字段；房间网格坐标来自 layout。两份同版本 gzip 由 Foundation 实际解码，仅转移数值目录，不包含媒体或客户端。
- `StoryEntry.Pvf.cs` df76fc0d9c82dff7f16a06a0737f209ff1eca3b2: Gate 38/2→2, Lv1, no finished quest; Door 3 绑定 gate2/Lv1/Party0/Fatigue0/DifficultyMask31/FixedDifficulty0/Active[]/Finished[]/LockQuest0/StartCost1。这里仅记录原元数据；实际普通合法入场与付费由未来 owner 负责，不能把 1 当已经扣除。当前 100CN 同版不是历史阶段证据。
- `GameServer.StoryEntry.cs` 2a2623ccf906c41b6c0c780b45a59b19658df356 和 `SirocoQuestChain.cs` b22cd251d1177c9ecf6fb7ff0a9cbb8685ffca2c: 原门槛和选择独立；实际 active/未完成/step 可用和角色资格决定剧情布局，不能无条件进入。
- 源目录支持已知 room 邻接关系，不宣称真实 C45 门已解锁；actor 观察匹配不是 C39 死亡、去重、结算或任务完成授权。必须有未来实际当前角色、已验证入场/房间加载权威，独立原始奖励、经验、疲劳和持久化记录均未实现。不改 Stage12/NPT1、原阶段 manifest 或正在使用的角色状态。
- 当前 C# 已有独立 job9 教程 oracle；其 tutorial 后普通 3145 的实机或实际同角色完整 oracle 尚未证明。本模块仅纯领域目录和严格成员观察合同，无客户端、网络、数据库、ACK 或授奖。测试命令：`cargo test -p dof100-domain --test native_early_story3145 --locked`；提交时等待真实 CI。
