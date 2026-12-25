# 原版前期3145/4873 C34同角色完整数据候选

本闭域组合已有真实原版数据：原 job9/raw0 stage100 已教程、普通剧情、选中角色、完整同版本 raw/effective accepted/completed，3145真正持久WisdomReady和同次真实已结算/原C42返回/卡片receipt（不由N31、ACK或纯run计划推导），4873真正持久NPC对话就绪。仅原实际低级XP轨迹、疲劳155、明确无额外技能/契约/任务药、战令活动2520关闭。以上是未来实际权威必须提供的观察事实，不是认证或真实角色创建；当前 schema15 真实持久仅到NPQ2付费进图，尚无实际C39/46/42、卡片和背包/ready角色状态写入。因此本函数不能直接用于真实授奖、持久或网络请求。

原 C# `CharStore.QuestCompletion.cs` b812c74f1558baefaf9cdee1e6679e78368ac9a0 L117–150 原当前接受/未完成/资格/remaining0，L152–174 原成本、奖励、EXP与钱包；L208–239 全七物品局部计划成功后完成、移出active并清对应ready，原后继不自动接；L290–315 经验及唯一后继catchup；L324–328 C34真正提交时type13战令fact1包裹同事务。原 `CharStore.Adventure.cs` 0401b34151fa296c4ea684fe28107cf349c3e588 L181–188：未到100且无特殊任务账本项直接角色保存。未知或开启的任务药/成长契约/战令效果、其他角色/阶段/路径不由此纯候选处理。

复用已有 verified XP 源、普通3145 hand-in predicate、原七件放置、4873 wallet、低级原等级自然点数与已验证无catchup证明。观察到的固定技能22行/无付费与额外点数必须与原career一致，Lv5→6仅自然SP+30，原实际两次任务无技能行改变。另实际 continuation 需要可靠 current role storage+receipt，当前候选只提供 before/after、ready清除的任务ID、bag计划或保持、XP/gold/自然点数计算；任何失败只返回Err，不修改观察，成功也不发送或发奖。

实际 C# 隔离 run51739917156/job159948199035 158 PASS：3145 XP7972→9640(+1668), Lv5→6, gold不变, 7件固定奖励, completed=[3145], active=[]；4873 独立C31随后真实C33 38/0保存ready再C34，XP9640→10258(+618), Lv6不变, gold+101, bag不变, completed=[3145,4873], active=[]；两次旧重复C34实际拒绝且数据库版本不变。随机卡本次gold1132/35903@9仅是独立观察既存行，不作为固定奖励。日志未单独证明全部加成有效期；这些测试明确观察无生效效果作为闭域输入，绝不反推真实账号活动。

原成功发布次序（同版实际记录）3145 7×N14→N37→N19→ACK34→N561→压缩N342→N21→N1337；4873 N14 wallet→N37→ACK34→N561→压缩N342→N21→N1337。**本模块不发送、不准备协议或真实提交回执**，该顺序只供实际同角色写入成功后的独立发布层对照。

专项：`cargo test -p dof100-domain --test native_early_handin --locked`
