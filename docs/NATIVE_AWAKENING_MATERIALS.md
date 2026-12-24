# 原版一觉材料任务的只读进度（待验证）

固定 C# 57de1c829bbfd0afaaf9f5be7b69d5b619ecd869：quest-catalog.json f83c616e 的16个实际任务目标（156、903、909、914、919、925、930、936、942、948、957、967、974、981、988、995），Lv50起、前置3427、stage0、各唯一 job/branch。quest-collection-drops.json 50134411 每项同一原始有序材料3034×1000、3035×1000、3155×100、3150×100，Rules为空，无掉落逻辑。CharStore.QuestCompletion dc064f4 的 QuestRemainingCore/普通成本优先级；QuestCollectionDrops f41a9748、NpcQuests dbb813e8及npc-quests.json 085ac505无交集，TitleBook Rules a166518f/History fa7d23be 与 Postal d2b67195 无交集，ExpertJobs fffdba6d路径不含，PetProgress b4010bf0不含，AwakeningDialogue ee4fa421仅6420–6423，SiroccoTrials eba953e2仅8737–8742，SoloDuel 1aea2155非这些任务。没有 ReadyOnAccept 标记。这些是普通材料 objective 而不是觉醒券、职业转换或技能授予逻辑。

Rust 已支持原生持久槽中3034/3035固定晶块、3155/3150普通材料（Roger目录），保留既有7项 collection 服务不改。独立服务只接绑定当前角色版本的可信真实 job/grow（原低4位 branch、高4位 stage）、已接/有效完成，不从客户端或合成QuestJournal推断；真实角色仓储等级≥50，校验账号、角色、版本，真实持久bag与聚合资产一致、锁与钱包宽度。以现有原版真实 collection bitmask/成本计划为预览，锁槽不算，保留原逆保存记录消费顺序。不在仓储写任何字段，不执行任何实际扣除、职业/觉醒变化、觉醒券、C34或成功ACK/奖励；未接入完整原任务状态/客户端。

专项 `cargo test -p dof100-server --test native_awakening_materials --locked` 五个具名测试（Unix包含真实SnapshotFile重开），覆盖16原始职业目标、四材料与拆栈锁、前置/等级/职业/阶段/版本/缺失旧bag、真实仓储无变化、原金宽度。尚未实际fmt/编译/执行，等待统一CI。
