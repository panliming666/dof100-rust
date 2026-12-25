# 原版普通凯丽首次强化（封闭候选）

来源：C# 当前同版 dev 0b922aab78452d5cc0e279ff24eee6181125c9b9，`FreshRoot/KiriUpgrade.Pvf.cs` blob d714de7173362f66d711b88f1dd7501ab0365d56，`PortableReinforcement.Pvf.cs` blob 9fec3c2e724c7952367d2437cde431bf0fcdfbd0，`CharStore.EquipmentCraft.cs` blob ed29689ca899de8ebf328cc52bbaa613d671c666，`GameServer.EquipmentCraft.cs` blob 42c8a484da88a797d2304bae4cdaaca86d844395。既有真实 MySQL 专项 fixture `tests/NativeReinforcementDurabilityRegression/Program.cs` bc4050889be4e6781c0f9962619b0e9cb47a71fd（本次不重跑 C#）。

本模块仅覆盖该专项已证的 Lv100、101040585 武器、最大耐久48、无明确装备加工记录、无折扣、账本内共享无色晶块3037/槽367 普通凯丽 +0→+1。原 NPC Town39/0 (2701,156) 误差 ±180/±100，普通场景且完成有效任务3156。原首级强化费用为 73875×1.2×8×0.5（每步 C# float 四舍五入）354600 金币及10无色，失败率0，无保护券。原高等级武器不在当前初始六件装备模型内，不把它伪造进旧角色。

观测须完整确认该目标实际实例、原可强化条件、锁、耐久记录和无加工记录。只接受已证不存在耐久字段/当前满耐久48，未知旧字段拒绝；原有有界读取对超最大值等遗留数据的处理不被本模块扩展。允许已证装备合法背包格和穿戴 actor12→内部11。非该模板、强化票、便携机、折扣、其他强化等级与未知服务状态均明确不支持。已有账户共享材料的12行完整观测是唯一材料权威，候选只减3037且账本版本+1，不建立角色局部晶块余额。

未来存储适配器必须在同一真实事务中重核角色/账户/当前装备及共享池、金币和原始资格，修改原实例的 Upgrade=1、不变更其位置/其他资产，提交原版战令16类型事实（`CommitWithPassFact`）；+1不触发 TitleBook.Reinforced 的>=10条件。现在返回的是未提交候选，绝非真实强化结果、成功响应或实际存档写入。
