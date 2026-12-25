# 原生职业基础属性薄片

固定同版 C# `panliming666/dof100` dev `c4a35ebba4338163410f9674959badeffecc1925`：
- `FreshRoot/CharacterStats.cs` blob `35076e88badbcaa62a0d497a89e759bd8aec2a5e` 的 ComputeBase / BuildStatsBlock；
- `FreshRoot/CharacterStats.Pvf.cs` blob `d7c77aef3302c7f4e5e81188a7141dd1a1c46ea4` 的 job9（黑暗武士）和 job10（缔造者）branch0；
- `FreshRoot/Packets.cs` blob `95d9ca89daff35a5d07bf647985a7ee5d35be17d` L11505–35 的基础属性与装备分离注释。

只计算独立92字节基础属性数据：原始 Hp/Mp 奖励9800/10500、十分位等比例、原始无符号与有符号夹限、原始空状态抗性/保留区、负光抗保留二补码。上述两种职业的初值及成长最多一位小数，Lv1..100 全程不存在半值舍入；整型十分位避免浮点误差，绝不外推其它职业/分支的舍入。

测试 golden 为固定源码数值独立计算，不是实际客户端抓包。严格拒绝其它职业、非0 raw grow及异常等级；不把原版通用fallback用于未知个体。装备、强化、耐久、附魔、技能、伤害及完整N2均不在此纯数据切片；不生成角色入场响应、不发布消息、不写入角色、不声称真实游戏联调。

补充同一固定源码的 job0（男鬼剑士）与 job11（女鬼剑士）raw grow0 完整原始初值/成长：二者全100级同样可使用精确整数十分位；攻击/施放速度分别 8500/7000、9000/8000，不沿用黑暗武士/缔造者的10000/10000。保留原8项 golden，另加8项源码独立计算的 golden，遍历四职业全部400合法等级。其它转职、觉醒与伤害属性仍未覆盖。

继续同一固定源码的 job1/7（男女格斗家）及 job2/5（男女神枪手）raw grow0：精确源表的生命/魔力成长、负重、恢复、光暗抗与各自速度，保留 job7 原魔力每级18（非20），job5 原生命37.5/魔力32.5、自带硬直恢复550（非600），避免按男女模板互相推断。保留已有16组golden，新增16组独立计算数据，完整遍历八职业800等级。未证转职/觉醒仍拒绝，不新增任何实际伤害、角色消息或存档行为。

补齐同一源表的 job3/8（男女魔法师）与 job4/14（男女圣职者）raw grow0。原版四维并非总成对相同：job8 初值力量4/体力4.5/智力8/精神7.5，成长3.5/4/5.5/5；job4/14 初值6.5/6.5/4.5/6.5，成长4.7/4.8/4/4.5。现四维分别计算；已有32组golden不变，另加16组独立源码golden、全12职业1200等级的每级四维增量。未证分支与任何实际状态仍在界外。

最后补齐同版原始 job6暗夜使者、job12守护者、job13魔枪士、job15枪剑士的 raw grow0。守护者真实火冰光暗四抗基础均5（十分位50），其它三行四抗为0；job6 力量/体力/智力/精神各自源成长50/40/50/40（十分位）。原48组golden完全保留，另加16组，合计16职业全部1600合法等级验证。raw grow 非0仍未证、严格拒绝；未接任何真实角色、存档或消息。

补充同版男鬼剑士 job0 canonical branch1..5。真实 `CharacterStats.ComputeBase` 读取低4位选择分支成长，觉醒高4位不参与基础属性；`CharStore.Branch.cs` blob1ee7c34 与 `AwakeningProfiles.cs` blob69b03b3f、`awakening-profiles.json` blob2a27044d3a4052caf2a779ac3ae98c149afa40a5 证实五分支均有 stage1/2/3，最低等级50/75/100。本纯数值接口接收这些已证组合，拒绝低于对应数值包络、branch0未知觉醒组合、高位>3、branch>5；没有声称此角色实际取得觉醒或获准使用技能。源中 job9/10 的低1别名经上游另行归一，本切片不接收别名。现64组raw0 golden逐字保留，新增25组独立源golden，以及全部job0非零raw grow/1..100级边界对照。不读角色或完整消息、无入场/网络/状态写入。

补充女鬼剑士 job11 canonical branch1..5：固定同一原角色成长表 `CharacterStats.Pvf.cs` d7c77aef；`initial-job-skills.json` blob ed772037e0d71df76f68483c576096b0c4b3df98 的 job11 branch0..5 实际行数8/7/7/12/10/6，`awakening-profiles.json`2a27044d 同五分支各stage1/2/3最低50/75/100。数值边界共用，成长仍分别读取两职业自己的原行，尤其女鬼剑branch4 (50,20,5.5,5.5,3.5,3.5,300,4,2) 不等于男鬼剑branch4。保留前89组golden，新增25组独立源码计算与全非零raw/100等级范围验证；不是实际觉醒获得或角色授权，不接其它非零分支、真实数据或消息。

补充 job1/7（女/男格斗家）实际 source 各5个成长行（含raw0，转职低位仅1..4）。固定原表 `CharacterStats.Pvf.cs` d7c77aef，真实 `initial-job-skills.json` ed772037 的两职业branch0..4均非空，`awakening-profiles.json`2a27044d 每职业4×3项最低50/75/100。八条分支各自原成长，而不是把男女 HP/MP 增量视为一样。保留114组原golden，新40组独立源码计算，四职业完整非零raw/100等级边界，拒格斗branch5以及未证高位；不是实际觉醒取得或角色授权，无真实角色、消息、状态、网络、存储。

补充男神枪手 job2 的原始raw0+五有效转职分支。固定源 `CharacterStats.Pvf.cs` d7c77aef，真实 `initial-job-skills.json` ed772037 对job2的branch0..5行数7/8/6/7/10/6，`awakening-profiles.json`2a27044d 各branch1..5三阶段50/75/100。分支4原四维成长4.7/4.3/4.7/4.3独立；保留154组原golden、新25组独立来源计算，所有有效数值阶段及错误raw范围验证。女神枪手非零分支仍未接入；不视为实得觉醒或角色授权，无真实交互/状态。

补充女神枪手 job5：原始成长表 d7c77aef 仅5行（raw0及有效branch1..4）；真实 `initial-job-skills.json` ed772037 对branch0..5行数7/8/6/7/11/**0**，虽然 `awakening-profiles.json`2a27044d 存在孤立branch5 stage1/2，但无有效原成长行及初始技能行，按原 `SkillBranches.HasBranch` 严格拒绝branch5，不能借用男枪手第五分支。1..4均有真实三阶段50/75/100；保留179组原golden另20组，共199，女branch4 HP/MP与男表不同。依原始基础纯数值，不是实际角色、觉醒获得或授权；不接真实状态、网络或存储。

补充女魔法师 job3，固定原表 d7c77aef 含raw0及branch1..5六行；`initial-job-skills.json` ed772037 的branch0..5各7/8/12/14/9/6条非空，`awakening-profiles.json`2a27044d 五分支各三阶段50/75/100；四维不成对假设，尤其branch2原3.8/3.7/5.3/5.2，branch5负重成长300而其余250。保留199组旧golden，新增25组独立源数值，共224；完整数值范围测试扩job3。男魔法师非零仍不接；无真实状态、角色授权、登录、网络或存储。

补充男圣职者 job4，固定原表 d7c77aef 仅raw0+有效branch1..4。`initial-job-skills.json` ed772037 的branch0..5为7/12/9/11/9/10条，且 `awakening-profiles.json`2a27044d 残留branch5 stage1/2；然而 `SkillBranches.HasBranch` 明确与 `CharacterStats.HasBranch` 求交，原成长表无branch5，不允许仅据孤立技能/觉醒集合伪造第五成长行。有效1..4各三阶段50/75/100。保留224旧golden，另加20组独立源数据，总244；branch2原四维增量5.2/5/3.9/3.9，各初值亦独立。无真实人物、状态、登录、网络或数据库。

补充暗夜使者 job6：原成长 d7c77aef 仅raw0+有效branch1..4；技能表 ed772037 各branch0..5为7/8/9/10/9/**0**，即使 awakening-profiles 2a27044d 残留branch5 stage1/2，原成长缺行故拒绝。1..4的真实三阶段50/75/100。原branch3 fire growth **0.05** 是当前首个非整数十分位源斜率；仅这项保持原 C# `(base+growth*n)*10.0` 的binary64计算顺序与Math.Round midpoint-to-even，不能将源斜率先四舍五入或假定精确十进制半点。独立源数据测试全100级（例如Lv6真half-even2、Lv30浮点14.500000000000002→15），非C#实际抓包/执行测试。保留244旧golden、新20共264；不接真实人物、状态、登录、网络或DB。

补充男魔法师 job8：原成长 d7c77aef 含raw0+有效branch1..5；技能表 ed772037 的branch0..5 行数9/7/7/7/5/10均非空，觉醒profiles2a27044d各五分支三阶段50/75/100。原branch1/5成长行确实相同而branch4独立四维5.5/5.2/3.5/3.8；保留264旧golden、新25共289，全raw和100级数值范围扩大job8；原暗夜branch3 IEEE火抗半点测试不变。未接真实角色、状态、网络、登录或数据库。

补充黑暗武士 job9：原成长 d7c77aef 仅canonical branch0一行，初始技能 ed772037 仅branch0的22行，觉醒profiles2a27044d 只有branch0的stage1/2/3（50/75/100）。严格canonical grow 0x10/20/30按同一原始base成长，不增加分支或觉醒成长；`CharStore.NormalizeCareer` 1ee7c34 的low1归0是上游存储规范化，此纯数值API未经规范化的raw01/11/21/31不自行猜或接受。保留289旧golden、新3原源码数值，共292；全255非零grow×100级边界同时保留原火抗IEEE。无真实觉醒资格、角色、登录、网络或DB。

补充缔造者 job10：原成长 d7c77aef 仅canonical branch0一行（初始hp120/mp200，成长35/35，原base独立于黑暗武士）；原技能表 ed772037 仅branch0的10行，觉醒profiles2a27044d仅branch0三阶段50/75/100。严格0x10/20/30同一本职业成长，无额外觉醒数值；低1别名仅原上游 `NormalizeCareer` 规范化，本纯API不接受raw01/11/21/31。保留292旧golden、新3独立源数值，共295；扩job10全非零raw×100级集合，原暗夜IEEE不变，非真实角色觉醒证明，无实际状态、登录、网络、DB。

补充守护者 job12：原成长 d7c77aef 五行（raw0及有效branch1..4）；初始技能表 ed772037 branch0..4各7/8/10/6/7条，觉醒profiles2a27044d四分支三阶段50/75/100，无branch5。源branch1/4成长相同，branch3不对称5/5.5/2/5.5；四元素原初始5（十分位50）且各分支均无增量，保留全部原数值。原295组golden逐字保留，新20共315，原IEEE火抗完整保留。无真实状态、觉醒授权、角色、登录、网络或数据库。

补充魔枪士 job13：原成长 d7c77aef 五行（raw0及有效branch1..4），初始技能表 ed772037 branch0..4各7/7/6/6/6条非空，觉醒profiles2a27044d四分支三阶段50/75/100；无branch5。原branch3的四维增量3/4.5/6/4.5与branch4的3.5/3.5/5.5/5.5不同，虽然两者HP/MP源成长相同，必须分列。315组旧golden逐字保留，新20共335，原IEEE火抗测试保持；纯静态数值边界无真实人物、状态、登录、网络或数据库。

补充女圣职者 job14：固定原成长 d7c77aef 五行（raw0+有效branch1..4），初始技能表 ed772037 branch0..4各7/6/7/5/6条，觉醒profiles2a27044d四分支三阶段50/75/100。无branch5；原branch3/4虽四维与HP/MP相同，但负重成长270/300、MP恢复5/2.5、硬直恢复1/2，保持各自原行。335组旧golden不变，新20组独立原表对照总355，原IEEE保留。纯数值，未实际人物、状态、登录、网络、数据库。

补充最后枪剑士 job15：原成长 d7c77aef 五行（raw0+有效branch1..4），初始技能表 ed772037 branch0..4各7/5/5/6/6条，觉醒profiles2a27044d四分支三阶段50/75/100。branch3原四维5.2/5/3.5/4.3独立，branch4的HP42.5/MP28/负重270成长与前面不同。355组旧golden逐字保留，另20共375，原IEEE火抗保留。

**静态数值覆盖汇总**：同固定原版完整16职业77行（16 raw0、61实际非零转职源行）。原195份觉醒profile中189份对应实际成长，三阶段各63（61转职分支及黑暗武士/缔造者各canonical branch0），另外男圣职、女枪、暗夜的branch5各stage1/2共6孤立项缺实际成长行，严格拒绝。在16职业×255个非零raw×100等级穷举中，按原profile数值包络应接受11014组合（6100未觉醒转职+3213/1638/63各阶段），另raw0的1600组合，合计12614。非法职业/等级/分支/阶段/未规范化别名仍拒。375组golden及IEEE专项目标是当前同版92字节基础属性静态计算，不代表技能、任务、觉醒获取或实际角色、存档、登录、网络、客户端联调；没有完整消息或真实状态写入。
