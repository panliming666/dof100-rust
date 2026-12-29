# C1787 神器装扮整合审查

整合基线：Rust `255f2816493427e0179eebca1e1950cfef8f9076`；固定原实现 `fd72e69992bcdf9cf46257469944832420df8a28`。组件目录仍保留 c1 来源及 SHA，不将旧目录的产生时间重标为 fd72。

## 当前已执行证据

原候选 `03a440f3117cff59ef8742c0ee0cf09342c62b3e` 的源证据 SHA256 为 `2743a3f8ae25c4cc8fba77616076dc56059483aec5346621ebf88103d57cb675`。它包含原 Store121 例（98 次提交、32 次随机失败奖励）及四职业的真实 Dispatch40 步。源随机失败奖励只按原奖池支持集与独立原概率阈值对照，不声称两端密码学随机序列相等。

整合后 `9744f3d698a2662771362d467f2551cc6dcf2fb4` 已完整本地通过：严格 Clippy、普通5、模型3、计划121、SQL121/98次提交、490个逐包发送中断及真实TCP四族40步。28个非 C4/C7 命令批次完整包级对照；C4比较原完整时装背包及全部持久状态，C7比较实际ACK与全部持久状态，不代替独立的完整 C4/C7 套件。

本次未重复执行已固定的 Source。runner 核对 fixture SHA256、原 producer、fd72 pin、121/98与四族40步结构，并要求完整 oracle 目录从 producer 到当前 head 没有差异；summary 独立记录实际 Native RepoCommit 与 SourceProducerCommit。测试保留原来源断言，不改写 fixture 的 RustCommit。临时数据库与随机用户已清理。

## 生产保存与发布

- `game_unique_avatar.rs` 先从保留的 Selected/固定池缓存构造实际视图，保持当前在线所有者检查，不用新SQL覆盖旧授权。
- 原角色、body与库存资格检查先于账号读取；原可信随机源在 CurrentPlayer/Town/特殊本/团本 guard 后抽取，保底模式及合法上下文中的坏body也保留原第一次随机抽取。
- `unique_avatar::service` 保留旧固定池 revision 与原 StateJson CAS。header-only差异不额外充当原串CAS条件；新角色仍携原 Selected header 进入原保存语义。拒绝时不刷新旧令牌。
- `save_native_unique_avatar_stage` 将当前角色与同owner冒险团账号 UniqueGauge 放在同一次 world CAS/SQL 事务中；复用原 switch prune、固定材料剥离及缺省钱包准备，不额外修改点券。
- 保存后只更新当前ID的名册及 authority，保留其它缓存角色。逻辑角色与SQL物理角色分别从原返回点投影。
- 保存与采用在ACK之前。后续包按需构建：ACK1787、N1929、主背包N13、锁恢复、时装N13、N488。发送或getter失败立即终止后缀，已提交状态和成功前缀保留。
- 普通保存失败与 CommitOutcomeUnknown 分开处理，后者继续向宿主传播，不转成已知回滚拒绝。

## 普通频道准入证据

当前 NativeGameConfig 只含公共地址、relay端口和角色槽数，不导入 C# 任意频道表。`game::login_body` 固定频道Type22，频道列表固定 group99/channel14。原 `GameServer.Anton.cs::IsAnyRaidChannel` 判断 Type23/group112 或 group115/114/113/109；当前宿主没有对应路由。

Rust的私有 Session 与唯一 RoomRuntime 无可反序列化的 SpecialRunKind/Party 字段。C16 先限制 `ordinary_catalog::native_ordinary`（3及分别实现的15个普通基图），源特殊战役创建命令未接入。C3/C585 handoff只携原已验证owner/mac/ip，不导入战役或团本会话。因此当前 C1787 上下文中的特殊本0/party0/raid=false来自实际可达宿主范围，而非客户端body或注释声明。未来开放特殊频道或战役时，必须同时传递真实上下文，保持 Source 三项 guard。

## 当前整合门槛

fd72 `AuctionHouse.cs::SendItemMain13Async` 在主背包N13之后调用原 `ReplayBagProtectionAsync`，然后 C1787 才发时装N13。03a 的40步网络链无其它旧锁，不包含该分支的证明；不得据此发布声称旧锁完整覆盖。

独立 `bag_protection_replay` 只提供无分类/无存储依赖的有序恢复reader与逐包回调，不注册267/268/705/706编辑入口。须在原 Source 新前缀案例对照通过后接入本次最终候选；最终整合后重新运行受影响 Native 专项。背包保护编辑业务继续保留在独立未完成候选，未随本块开放。

CI仅触发 `integration/prd-unique-avatar-20261229` 或手动调度，固定 fd72。日志和原帧留在临时私有目录并随该次实例清理，仅公布固定摘要；此文件不是整个外观合成或完整PRD验收声明。
