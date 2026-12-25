# 原版收集任务共享材料只读候选（限定七项）

用户确认仅原固定槽363..374的12类物品共享，唯一账户池由 `native_shared_materials` 提供。依赖 GM exact commit2ecd305163bd06655ede5b6e660e23aaa673e56a，source blob0a22f6d75faecf22eba3c47b6de85bd6ca266e7d；不增加第二套材料账本。此 adapter 不接受角色镜像或物理槽，不加总重复实例，不假定任意旧角色使用共享模式；host必须先绑定真实同 realm/owner/role/version/selection generation、共享池 revision 和已完成迁移、原任务资格、完整原锁证据，未来统一事务 owner 才可消费。

原始 source 100CN C# dev30f2da79add3efad9f385814be0827d74a3b972e，`quest-collection-drops.json` 50134411c3027980f80a55c15a85668b60fb3239 396条；72条与12类交集，逐项对比 Rust `native_collection_quest_catalog.rs` 97336a520f28f7922690df5ee6b3b30dc44d1a4f 完全匹配成本顺序。NPC目录另有3622需3037×500及3763需3033/34/35/36各200；必须保留NPC对话和原就绪条件，非本适配范围。72+2交集只3033–3037及3262（12829×100），其他6种固定灵魂无命中。非该规则集合的专家/宠物/称号/奖励等额外路径未纳入，不能据此宣称任务全部融合。

仅原有 `apps/server/src/native_collection.rs` 1441c68d6acc7c124801da28d13f943472bb117d 七项已明确门：
- 649 Lv60 prev674: role gold150000，3033和3036各1000
- 650 Lv65 prev675: role gold400000，3034和3035各1000
- 676 Lv60 prev649: 3037×100
- 677 Lv65 prev650: 3037×200
- 2711 Lv90 prev2636: 3037×300
- 3209 Lv29 prev3208: 3037×100
- 3270 Lv38 prev3269: 3037×20

原版 `QuestCollectionDrops.cs` 69f7b112b0c950af71a4c917d670e82b950c1d8f 的 Held/Remaining：item0角色金币，其他只计未锁定同物品数量，原 pair 顺序的 bitmask，对重复物品采用累计总要求，每个未满足的原 pair 均置位。当前 `CharStore.QuestCompletion.cs` b812c74f1558baefaf9cdee1e6679e78368ac9a0 C34消费未锁定角色背包并和原资格/奖励/容量/完成一次提交；现共享改造仍需真实同角色/账户池 revision CAS，故本模块仅 read-only 预览，不创建虚拟槽、不扣账户/金币、不改旧 bag，不返回实际完成/领取回执。原固定材料锁信息必须由真实 selected role owner 提供（未知或重复拒绝；明确锁定不计 held）。其它角色 gold 绝不共享。任何候选不应被解释为 debit 或成功 C34。

测试：`cargo test -p dof100-domain --test native_shared_collection --locked` 以及 `cargo test -p dof100-domain --lib duplicate_pair_uses_total_for_every_original_bit --locked`，涵盖真实七项对应原元数据、同账户双角色但不同角色金币、锁/来源/资格/版本拒绝、重复 pair 合计；高等级任务在测试中只用元数据的合成观察，不创建或声称实际合法高级角色。等待实际 CI。
