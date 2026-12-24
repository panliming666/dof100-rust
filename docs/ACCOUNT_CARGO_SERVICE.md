# C305 可信本地应用服务（无网络/协议）

基线 C# `500250b85c0a1f99e830bd800d7330bd40482620`：`CharStore.AccountCargo.cs` 的 `CreateAccountCargoAsync` 要求 CurrentPlayer、Town、空请求体；原业务 `CreateAccountCargo` 的等级≥60、金币100000、capacity 0→1，由角色与账号真实原子存储提交。原版成功发送 C305 与两类 N13。Rust 本片仅连接已有核心 AccountCargoRepository，**不接收任何客户端消息、生成 C305 ACK 或 N13**；不把缺失账号仓库物品/金币伪造为空列表。

- `AccountCargoContext` 由独立已授权的可信宿主提供当前角色 Option<CharacterVersion> 及 Town/Other/Unknown phase；不是授权令牌，不能由原始客户端数据获得信任。caller 必须与选角owner、请求角色owner、请求账号owner精确一致，且角色ID/版本等于可信当前选角；无角色/错owner/错角色统一 CharacterUnavailable，版本不一致 Conflict，非Town或unknown InvalidCommand。所有这类检查先于任何仓储 I/O。
- `AccountCargoService<R:AccountCargoRepository>::open_trusted` 只传递预期角色/账号版本，不接受客户端成本、容量、仓库内容或初始化。通过上述范围检查后**恰好一次**调用实际 `open_account_cargo`，不在应用层重新扣费、自动刷新版本、补建未知头或重试。仓储执行原版规则与两实体CAS。错误映射保留 StoreError 的冲突、溢出、不可用及 CommitOutcomeUnknown；错归属/缺失统一CharacterUnavailable，已开通Conflict，金币不足InsufficientGold，等级不足或超原版金币范围InvalidCommand。
- 只以实际成功的 AccountCargoReceipt 构造 `CommittedAccountCargo`，校验角色owner/id、账号owner、两个revision精确+1及已开通1格；若成功回执异常，一律保守返回 CommitOutcomeUnknown（不能假定未提交，也不自动重放）。仅从返回的真实账号头派生 owner/account revision/capacity；不宣称完整仓库 Gold/Items 或当前实时状态，不生成任何wire。
- 可选 `read_header_trusted` 先核实可信Town选角，然后按owner/id实际读取角色并比较revision，再读取实际账号头且核实owner；两次独立查询并非跨实体一致快照或提交确认，开通仍须由仓储双CAS。未知账号头不假定0或自动创建。
- 不改 C19 LocalSessionHost，现宿主没有Town phase且依赖 native bag/wear trait；不假造该会话资格。仅新应用模块，Memory 与此前已获真实MySQL v2验收的AccountCargoRepository都满足泛型约束；真实MySQL服务/客户端组合本片未运行，不开放普通 Command。原文件/MySQL schema、锁、C306、点券、物品移动及完整账号仓库后置。

## 测试

真实Memory：开通返回真实receipt、精确角色扣费/版本/账号头，其他角色和原生状态不变，账号共享；错scope/无当前角色/非Town/revision mismatch 首次 I/O 前拒绝（调用计数）；实际双CAS冲突、未知头、原版等级金币条件拒绝，读取头部只提供可证数据。成功动作恰一仓储调用且无额外读取。

故障替身只在实际Memory事务完成后模拟丢失/异常成功回执，测试 CommitOutcomeUnknown 无成功结果、无自动重试，另校验错误账号读取不泄露。此不是实际 MySQL COMMIT故障、真实身份认证或游戏验收。

本片固定 Rust 77658b，在隔离 Dot 云实际 Rust 1.100.1、原锁文件离线模式下核心249/249通过（含8新增应用测试），fmt/Clippy -D warnings、Release与六个已有CLI自检通过。未单独运行1.85或MySQL组合应用测试；两锁、schema与所有旧仓储源码不变。
