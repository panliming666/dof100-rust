# 原版 3763 共享材料子任务回城续交：闭域事务候选

Rust 仅纯候选，依赖已验证 NPC 材料 scope/remaining 和唯一账户池。没有持久化、玩家/会话/副本、真实扣款、成功回执、父任务奖励。真实高等级角色和原始完整 CAS 仍未接入。

## 原始证据

- 100CN C# dev30f2da79add3efad9f385814be0827d74a3b972e、同版当前共享修复源。 `epic-quests-meta.json` f082f9c5d11b15968f54f1e8bbe731e5e82e2615：3729 SubType2 Required=[3762,3763]。3763 是最后子任务；完成该子任务只使父任务目标就绪，父本身仍未交付，不杜撰后续步骤。
- `LevelStory.Pvf.cs` 87065e5867906eb12d6e4a7b93bafabe7e0fb6f0：3763 EventStep 无独立交付NPC；`LevelStory.cs` e05bf6fe8353b5cdad77d71b0a6fd3fe970a42a1：ResumeStoryEventAsync 须真实当前城镇角色+已接父/子、NextStep、父原资格与前置、子原资格及实际 Remaining=0，原 FinishStoryEventAsync 调用原任务事务；失败不应用该子完成/奖励更新。源 C33 parent resume 只续交原子步骤。原 C34 parent 可以先续交子，再判断父剩余并独立尝试父原交易，不能把所有父 Fail(7) 解释为先前合法子事务回滚。
- `NpcQuests.cs` dbb813e8766a0d71b7e3ac47e3475039a910821e：NPC对话是角色原 ready，缺料仍可先真实保存；共享余额后续变化不能复制另一角色的对话或自动完成。子材料3033/3034/3035/3036各200；四项足量前不许任何部分消费。
- `quest-rewards.json.gz` 4dedd8123891b01720a86eb464bfce81cffe6690，Foundation 已实际解压 CRC32 8a7e27a9，decoded462645B：3763 Lv81 Exp0 Diff30 Epic0 Ign0 Gold0 Fix[] Sel[]；`QuestRewards.cs` e184ba1d6ecb331aea3b97c583264d05bb008d99 中 Gold0 按 GoldTable[81] = 6768，非零，Exp0无经验、无固定/选择物品。因此原子候选加角色金币6768（intmax溢出拒绝），不额外给XP或物品；原子任务完成后清其NPC ready。
- 同源父3729 Lv81 Exp623411 Epic1 Ign0 Gold-1 Fix[[10164775,1,-1,-1]] Sel[]；ItemCats[10164775]=4（原任务物品栏177..232）。父奖励仍独立原事务，若父容量/真正提交失败，不能撤回上一已提交子。不能由本源静态证明实际父失败已发生；3763是最后孩子，正常父可能在同一C34调用后继续成功。
- `CharStore.QuestCompletion.cs` b812c74f1558baefaf9cdee1e6679e78368ac9a0：原子任务完成在原奖励/成本/状态私有候选中 append completed、remove active child、AddNextSteps，清子 ready。沿用 Rust 已有 next-step helper。C# `tests/QuestEventRegression/Program.cs` b76527d584b1712a105dc212c683aa61c5e93d1b 实际原服务端隔离 fixture 源（SetLevel81合成角色，非自然升级）：先3762，错镇拒，缺一种199时对话但不扣，补足各203后C33子交付每种剩3，不发父物品，子重放不扣，父另C34得10164775×1。该 fixture 未证明同账号共享补料或父C34失败分支。

## Rust边界

只有实际 selected role/账户 realm+owner+role/revision+selection + shared revision 对应完整 canonical material owner 才可候选；异常固定槽/任何锁、旧物理镜像冲突、未知/陈旧/矛盾账本或角色金币溢出拒绝。角色 met 必须由真实 owner 提供：A 合法见NPC缺料只得到对话候选，B 外部补齐后需要新 pool revision，未对话的 B 仍欠512；A 旧 scope 拒绝，只有新可信原 scope 才能提出完整 child-only account+role candidate。4种各扣200，pool revision拟增1，角色gold拟+6768，子从active移出、append completed、清子ready，父仍 active/remaining0。父回执或奖励另行原事务；已完成最后子观察不再产生扣款候选。候选从不授权消费，真实 role+pool+world CAS、原义验证、成功回执和故障恢复尚待实际 owner。真正 MySQL 事务失败、父奖励满栏、并发同账号等未来必须独立验证；这里测试仅 source-scoped immutable before/after proposals 和拒绝/no candidate，不称已证明 SQL rollback。

测试：`cargo test -p dof100-domain --test native_shared_resume3763 --locked`；提交时待实际 CI。
