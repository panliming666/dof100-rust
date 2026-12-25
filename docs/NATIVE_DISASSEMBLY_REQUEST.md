# 原版 C26/C235 list0 分解/提取请求观察

C# dev89c2ae96840ac2fd2b6a8e8f2e356e137809f520，`AuctionHouse.cs` blob780cb92b04089696f2e6acab72382880d9a606cc L7390–7474 实际 handler：C26 list@0、reference u16@1（FFFF=普通，其他为提取器所在格候选）、bytes3..6原注释NPC但本分支未读，count@7，槽从8开始。C235 owner-role u16@0、list@2、count@3、槽从4开始。均 list0、count1..56、准确长度8+2n/4+2n、槽9..64且不重复。原 C26 list47 另走Miang，未泛化。C235实际还需CurrentPlayer/Town/自身owner角色/副职业3/耐久等，非 wire 权限。C26工具亦需实际存在且副职业条件通过。

本模块仅解析并原样保留请求全部字节、槽及原序，区分两种引用，不做设备/工具真实校验，不授权/分解/付费/扣耐久，不创建任何ACK、N13、奖励或真实材料变更。测试均原源码推导合成，不声称捕获原客户端请求或实际业务通过。

后续共享产出须走原 `CharStore.Disassembly.cs` blob49b3df330d05f2a349170e1bace7d42aa0ae7d8b L76–173 的原子分解语义：实际目标装备、其他普通产物、池中固定材料、副职业、史诗碎片/活动等共同保存，再回真实奖励逐条(slot,item,granted)，允许同槽重复grant行，不将grant错当账户最终余额。原PVF衍生表 `DisassemblyMaterials.Pvf.cs`31fa8762 中普通/机器可产12槽晶块及魂，rarity7魂490023249不属于固定12；`ExpertJobs.Pvf.cs`cb32c271 的108提取映射与固定12交集仅3262。现 `EquipmentDisassemblyRegression`8b7f1cce只原纯规则回归，不证明actual handler/CAS/跨角色到账。
