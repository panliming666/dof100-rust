# 原版 C19 主背包普通材料拖拽合并（待 CI）

C# dev928d7ed39da118ba3fa1a93d343f280a571c5a94: CharStore.MaterialMoveMerge.cs 245cb17a、GameServer.cs ae219330。原始 list0→0/Town/current player/count0/同模板非独立物品，在两个真实合法未锁槽PlainSortMaterial、准确三元组、无未知容器字段及槽引用时，实际移动 min(源数量, 真cap-目标数量)，源余量0删；目标已满原count0交换、move_value=0；原C# CommitBagMove一次保存。真实C#回归 NativeMaterialMoveMySqlRegression/Program.cs 156af323 核实完整、部分、满栈fallback与回滚。四个现有Rust普通材料资格来自实际C# oracle run51642344551/job159627844347：2680313/2680314/2680328/2680329均plain=True/1000/tab121/[free]。不引入3300或其他未证明模板。

新的专用 NativeMaterialDragService 仅上述同模板、真实原list0/count0、当前可信选角/owner/version/Town，完整双槽identity及原三元组分别明确Exact、两槽metadata/references和**外容器未知字段**明确Absent。Rust缺记录并不证明不存在；未知或不支持一律拒绝，不模仿原有属性fallback。原有 NativeMoveService 的普通 count0交换不变，不自动接入C19或其他容器。

纯计划用当前真实槽计算amount；有空间复用已验证原positive-count planner，满栈复用已有count0 planner，保留完整原角色状态。合法fallback仍按原C#一次保存（即使两满栈数量相同）。候选走一次真实角色CAS、完整回执匹配，否则未知不重试。不生成ACK/N13/N561或真实客户端UI结论、无物品新增、奖励、个人/账号仓库、V5/snapshot/schema或迁移。

专项 server native_material_drag 七项，含四模板完整/部分/满栈、旧API、锁/过期/缺失证明/不支持、竞争、未知提交及真实Unix File failure/reopen。现有真实MySQL native_services v1 contract/restart扩展独立角色8800–8804，四个模板完整/部分及满目标fallback、双连接竞争，失败复用已有C20测试创建且已拒绝的1900行（再次实际UPDATE拒绝，原行不变）；不重复创建该ID、不改原trigger或fixture/权限。实际重启保留完整Vec、来源消失、余量/交换及旧版本。原两MYSQL84_V1_NATIVE_SERVICES markers不变，尚待统一CI。
