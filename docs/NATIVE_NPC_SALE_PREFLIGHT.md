# 原版普通 NPC 出售两个证实模板（纯前置）

C#当前原码 b69e75048b268bb9ae4cb8130b3862d03c668a08，`tests/NativeNpcSaleGearCountMySqlRegression/Program.cs` blob1e379efa6d79acb0dd0431b20eca235c7226d35f，run51759308912/job160010543088 实际9项PASS，真实隔离MySQL原合法旧档 fixture Lv100（不证明Rust当前已有该实际角色）：

- 101030782 主背包9 count1 单件装备、存耐久20，实际C22按原售价115卖出，gold100000→100115，清已消耗耐久/装备元数据且其它穿戴不变。Rust native starter metadata 同价/最大耐久45。当前只支持这一个已证模板和格，不推其它装备价。
- 3166 主背包121 count5，实际卖3、源每件2，gold+6、余2。不把它误作12固定账号共享池，也不动任何其它物品。
- 同一旧格设备count2（即使只请求售1）真实拒绝；合法材料行在前加一件旧count2装备的整批也拒绝，原金币、背包、耐久与world revision完全不变，实际错误码20。

原 `CharStore.Sale.cs`d5770af2fc72b91df1cf64f948102277caf92b41 一次完整原背包快照检查，原独立装备只count1/请求1，材料数正且≤原数量；拒固定保护、任务、锁、融合等；gold+total≤i32max。原 `AuctionHouse.cs` HandleSellAsync NPC/商店字段位于前8B，后count和11B/行，源checksum接受(list+slot+count)*2的u32值或严格+1。当前闭合仅用真实fixture NPC1/shop2、Town38/0、主包list0、精确两个商品与格。其它组合/未知源模板/源默认10价格一律不提供，未用其他职业或任务/固定池私有逻辑。

纯前置需要实际独立可信当前realm/owner/role/revision与原规则、完整物理背包/锁和金币，匹配当前闭合版本。引用只是报价和预期元数据清理描述，不修改角色、出售物、金额、活动、账号或网络。不提供真实交易权限、当前选择/商店授权、ACK或实际C22。真实原子保存必须同时验证当前唯一账号角色租约、实际授权/context、完整原资产和world/role/account CAS，并且仅在成功提交后发原回执；不得用本纯输出伪造金币或实机测试。

`cargo test -p dof100-domain --test native_npc_sale`（独立合成纯规则）。
