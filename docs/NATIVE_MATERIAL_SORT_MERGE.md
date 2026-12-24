# 原版 C20 普通材料背包原子合并（待CI）

原版证据 C# GameServer.InventorySort.cs d31315d8、CharStore.MaterialSortMerge.cs a096e00e、CharStore.SpiritStones.cs 07f19871、CharStore.SeriaShop.cs 4008ad5b。C#实际隔离MySQL run51642344551/job159627844347 共26 assertions，其中生产 PlainSortMaterial/StackCapacity/CategoryRange/Binding 原 oracle 四个实际结果全部 `plain=True cap=1000 tab=121 binding=[free]`：2680313/2680314/2680328/2680329。旧C#真实回归3300及真实活跃任务不代表Rust已实现对应玩法。此次仅四个现行Rust原生白名单模板可合并，未知重复材料拒绝，3228等不纳入；不扩模板或修改其他C19规则。

先按当前可用材料槽121–152+合法扩展排除锁空/占位，模板ID升序再源slot升序；同ID相邻逐个填前者至真cap1000，后栈保留余量且仅数量归零移除。合并时保留未selected原Vec顺序并追加已经映射的compact有序行；无合并时保持既有Vec源映射。每个变化用原row→Some(实际剩余栈+最终槽)/None(完全吸收)记录，原地数量变化也须提交，稳定无变化不写。保留原有聚合资产、锁、实例、钱包、任务、穿戴、疲劳及其他角色状态。

独立可信当前选角+账号/角色版本+Town，完整参与分类源和空目标 metadata/未知引用明确不存在，且原始准确三元组/完整占用有独立证据；Rust缺字段不证明安全。原 `NativeSortService` 重复材料拒绝维持不变，新专用 `NativeMaterialSortService` 先生成完整候选，单次真实角色CAS，回读实际匹配才返回，未知不重试。未提供真实宿主/客户端或 C20/ACK/N13/N561，尤其不声称修复客户端6/30显示问题；无物品新增/奖励、真实数据迁移、V5/schema、数据库fixture/权限或锁文件变更。

专项 server `native_material_sort` 七项（所有四模板、6+24→30、998+5→1000+3、锁定同模板与空锁、满栈、无转移/保留原Vec、有merge重排、证据缺失、未知模板、并发、未知提交及真实Unix File失败/reopen）。现有native_services真实v1独立fixture contract/restart增加账号204合成角色8700–8704及原trigger1900（此stage此前未占），真实部分/完全合并、原子拒绝、并发、reopen/stop-start，原两marker不变，不增第十库。尚待统一CI。
