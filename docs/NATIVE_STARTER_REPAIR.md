# 普通原版初始装备修理报价（纯候选）

固定 C# dev 08fb6be184b130b99875181278f7f0bdfb885112：RepairCatalog.cs c2801673cdd6217a756427ea8071c2b63b0426a1，equipment-repair.json e6ef26aedf248f5636f71d56974bfbac132f304e，GameServer.cs fb9a1000aa120d3a96779eb9129c1edc900e3076 L1020–1135 HandleRepair，CharStore.Bag.cs b4ca7e527c8e0766fa1117c7499dab8945ea894f CommitRepair。复用已证61件原版starter模板的PVF修理价格、grade1、最大耐久18..60。公式 (price*(grade+5)/10.0)*f64(0.08415f32)/max*(max-current)*强化倍率（本版108项均1）*quick倍率（1.5）+0.5截断。未知模板、未知耐久和强化、越界均拒绝，不把旧存档未知值解释成0或满。手动普通修理只允许可信城镇或已结算有效活着的Dungeon，紧急修理才允许其他有效战斗场景。单件已确认role、instance、模板及实际槽；手动C23全修仅穿戴及快捷格3..8，**不含普通装备格9..40**；不与未接入的Gitee C217全包规划混淆。

纯quote只从可信完整当前六件初始实例及其明确role/asset revision和金币观测计算（不是恢复角色、认证或真实提交），原锁保持，损坏但价格四舍五入为0仍生成实际拟修目标，已满耐久无变化，金币不足整批拒绝。canonical key worn=65536+internal slot（非actor）、bag=slot。无实际扣款、无修理券、premium自动修理、C217、战令事件、战斗耐久估算或C23/N14网络；未来真正接入同一角色权威的金币、装备属性和该原版附属交易后才可提交。C23未知旧存档模糊目标问题独立待证，不声称修复。
