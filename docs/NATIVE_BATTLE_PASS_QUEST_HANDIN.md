# 原版材料任务交付的战令事实13闭域候选

此模块是已有 `BattlePass` 的独立子模块，使用相同里层 period refresh 和 apply_fact，不新增通用提交事实或独立战令状态，不接真实角色/保存/奖励/ACK。源 100CN C# 同版 dev30f2da79add3efad9f385814be0827d74a3b972e，当前共享修复保留原业务。

- `CharStore.QuestCompletion.cs` b812c74f1558baefaf9cdee1e6679e78368ac9a0 调用 CommitWithPassFact(row,13,handIn?1:0,...). 3622 普通显式C34 和3729父显式C34才是 fact13/count1；3763 NativeEventStep 走 FinishRegularQuest 默认 handIn=false、count0，绝不当另一独立 C34 或额外战令次数。父任务是否继续真实完成由其实际独立事务判定；合法子提交后父失败不假造父 fact。
- `BattlePassLedger.cs` deb45cc0c50c6e8ff811ece60b62cc2666ee8e8c：count<=0或 Activity2520关闭立即原 quest commit、不读/刷新pass；活动有效才在原 gate 内再次检查，按当前账号 revision/period/shape 复制已有或明确不存在的状态。ApplyCommittedPassFact 调用原 BattlePassRefresh 再实际 ApplyFact；无变化则不单独增加pass修订号，刷新有变化即使无当前匹配任务也一起保存。失败/未来日期/不合法 pass 不能产生pass更新，原 quest 自己是否有效与战令副作用分开。CommitStagedPass 原真实 quest 保存失败恢复旧 pass。
- `battlepass-catalog.json` b6c770351b62fe63fa9f7bbcdafcea3166c25fce 唯一 type13 row ID10，required1，XP200，Param=-1，仅按原 daily rotation 出现；没有对应周/季row。 `GameServer.BattlePass.cs` 5a1c32f0c1ab0a82e01bdbe3b672c9554cadb917 的 BattlePassApplyFact 对已claimed跳过、累加饱和required并设置ready，不在此发任务XP/合同/物品；真实显式领取另有规则。原刷新可旋转日/周表和一次当天登录fact30；复用 Rust 现有精确逻辑，不用新算法。
- 真实普通 quest 满级的冒险 XP 是另一个原子账户边界，`CharStore.Adventure.cs`0401b34151fa296c4ea684fe28107cf349c3e588 的 CommitQuestAndAdventure 仅before Lv100且经验非0贡献mastery/Extra/Capsule（原capsule cap）。3763 Exp0无此效果；3622 before Lv<100原role XP，before100源基础505958为账户冒险贡献而非角色EXP；3729 before100原623411同理。这里不实现任何冒险账户状态、奖励或满级升级。
- Scope 使用当前同账号唯一角色选中 generation + role/account material revisions，另需真实 pass 旧revision或明确不存在、原活动状态和可信 server clock；客户端不能提供 witness，也没有双在线假设。已验证原 quest 事务候选才能产生可丢弃的 pass candidate；它不是已发放 fact，也不允许自己检测/声称真实提交。真实 owner 必须在同一角色+材料池+账户pass事务重新核验并按实际 quest 成功后才能发布；失败丢弃候选，不出现独立战令付奖。未来日期/无效 pass 只给 NoChange，不判原 quest 失败。
- 测试 `cargo test -p dof100-domain --test native_battle_pass_quest_handin --locked`，仅独立原版 source facts/current rotation/no-change/rollback-candidate/身份与修订号拒绝，提交时待实际CI。
