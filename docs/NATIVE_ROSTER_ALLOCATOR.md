# 原版角色名单纯身份分配计划（仅封闭 ASCII 合成 realm，待CI）

原版C#94f619e347e601d9ba12a3d16fff253ffff55a9e：GameServer.cs fb9a1000 C5、GameServer.Adventure.cs f4602c32 C684/名字、CharStore.cs a18d884c9 CreateCharacter/ListCharacters、AppConfig.cs 7889bcb8、CharStore.Branch.cs 1ee7c34b、CharacterStats.Pvf.cs d7c77aef 与 initial-job-skills.json ed772037 的实际非空分支交集77。九/十号职业raw1归0，其他越界拒绝。旧32配置按原50，其余clamp0..50；按同账号槽升序，取首空位；全world名称忽略大小写唯一、角色ID 1–65535，next=max(1,next,highest+1)，65536耗尽，未使用低ID不会回绕；C684查名不占名；原C5 u16是排序名单位置不是角色ID或slot。

**不是实际创角、预占、账号注册、C5协议或持久事务。** 此阶段接受独立可信封闭全ASCII合成realm的完整账户/成员视图，单realm隔离（不从客户端serverGroup推断原命名域），账号必须已存在；拒未知完整性、跨realm、未知账户、错误版本、同world重复名字/角色ID/同账号slot。原12 bytes GB18030/OrdinalIgnoreCase的严格ASCII子集：1..12可打印ASCII bytes，非全空白，保留真实边缘空格，ASCII uppercase比较键；全量Unicode（特别中文）、含不明名字的世界、旧存档都不支持，不能当作原完整中文名规则。现有synthetic Character/Repository不改。

plan_allocation 仅给未提交的原始名字+ID/slot/owner/原job/branch、候选排序列表index及next/双版本；同一观察的多个proposal没有有效receipt，也不占ID/name/slot。首空slot的同一一致候选下index通常恰等于slot，稀疏既有名单index不等于slot；始终按列表搜索。无实际创建。完整NativeRole初始EXP/技能/装备/坐标、共享账号Cera、各种真实状态尚缺持久化，不把身份计划映射成普通Character。

后续必须独立核实GB18030 54936及.NET OrdinalIgnoreCase真实语义，再审批新的native account/realm roster仓储、同一事务完整fresh profile及真实账号/名字键/slot/ID唯一约束/高水位/版本锁；禁止原schema修改/静默迁移、generic synthetic create绕权或真实用户名/凭据。实际提交失败不预占、未知不重试、角色和索引同一事务后才可返回可信receipt。

专项 cargo test -p dof100-domain --test native_roster --locked 8项：ASCII/边缘及Unicode拒、77分支、配置槽位、完整/重复身份、稀疏索引、错owner/realm/revision、末ID与高水位、竞争纯计划/版本溢出。尚待实际CI，无真实网络或数据库操作。
