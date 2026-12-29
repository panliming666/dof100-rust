# C1787 神器装扮整合审查

最终整合基线：Rust dev `0c7004e30f4f72874cc4ded2f1fea9183d69b74a`；固定原实现 `fd72e69992bcdf9cf46257469944832420df8a28`。组件目录仍保留 c1 来源及 SHA，不将旧目录的产生时间重标为 fd72。

## 当前已执行证据

完整组合验证提交 `a6cf19ccf3ab8e58a6054e24b3f18555f81d6c06` 已包含上述最新 dev，本地严格 Clippy、普通5、模型4、原锁恢复30、计划121、SQL121/98次提交、490个逐包发送中断、真实TCP四族40步以及正固定池与旧锁组合发布7全部通过，临时资源清理成功。

最终生产代码验证提交 `d96ce76e4283d79f0410147044e98fa28554930d` 只额外移除私有染色字典键的 `trim()`，按真实 .NET10 拒绝空白和尾NUL；新增 Source39/Native39 全类型、整数别名和插入顺序对照通过。该提交再次通过 strict Clippy 与受影响的计划121；SQL121/490/TCP40/正池7保留在 a6cf 的既有实证，不无理由重复本地全套。完整最终head交限定 Actions 补充确认，发布分支为 `integration/prd-unique-avatar-20261229`。

源证据分开配对复用，不拼接或改写原文件：

| 来源 | producer | SHA256 | 实际范围 |
| --- | --- | --- | --- |
| 原三模式及网络 | `139e5ba9c5d96888dd763bfe5e708de3a12e762e` | `81f189bfe18275b8ecaee4098cbdb362097cb29124ed8a1595b9e7dce5033426` | Store121/98次提交/32随机失败奖励、Dispatch40步 |
| 正池旧锁发布 | `a7372e1550e050c484f1f1efb5be57464f4121bd` | `3419c630ed849fd3acf4c0ae587c71dd64ef2cbdfcbf0eac1ced2e7d25993a85` | 原IO5、getter异常1、正池与旧锁组合1 |
| 原.NET10锁恢复 | 原fd72已编译DLL | `92a9bb22fe6eef44a9888bc8a79b61c5a5a396912a76b0b0e143dd6f722100ed` | 原方法30例，24种ushort键、3个lazy错误和18帧 |
| 原.NET10染色字典 | 原fd72已编译DLL | `e75ebd509f8ff22a247d75eb0f65634ef428e39b961466eceb5bfa2e5f74c291` | 原方法39例、29种int键、缺省/颜色边界/键序 |

runner验证各文件哈希、原producer、fd72 pin、用例结构及对应Source定义文件的git内容无差异；summary独立记录实际Native RepoCommit及两个SourceProducerCommit。正池输入保留原Selected字符串及原hidden revision，先核对原Source fresh见证与完整逻辑字段相等，未替换测试输入或刷新旧令牌；还强制检查实际正池恢复例数为1。

三模式随机失败奖励按原奖池支持集与独立原概率阈值对照，不声称两端密码学随机序列相等。40步真实TCP中，28个非C4/C7命令批次完整包级比较；C4比较完整时装背包与全部持久状态，C7比较真实ACK与全部持久状态，不代替独立完整C4/C7套件。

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

## 已接入的恢复与原串边界

fd72 `AuctionHouse.cs::SendItemMain13Async` 的主背包N13之后、时装N13之前，现已接入唯一 `bag_protection_replay`。实际Source发布7覆盖发送/读取异常前缀及正池旧锁组合；原Source30另完整对照family顺序、原键插入顺序、别名、忽略value、尾NUL以及lazy重复错误发生点。该模块只读、不依赖分类、不注册267/268/705/706编辑入口；编辑业务仍是独立未完成候选。

最终角色写入使用UniqueAvatar局部原JSON字符串编码，并在固定材料剥离和switch prune后再编码最终physical next。只改变新写入的字符串表示，不修改旧Selected/CAS输入，数字指数仍走原Formatter。字典恢复的 `ushort.TryParse` 与染色JSON字典的int键规则分开实现，未互相放宽。

## PRD映射与交付边界

本块是已有 F-144 的 fd72 C1787 三模式子行为；C99 的旧68证据单列保留。本次不增加613叶计数，不将保底TCP外推成概率模式逐次网络随机相等，也不宣称整张外观合成卡或完整PRD验收完成。无未完成的背包保护编辑入口随本块开放。

CI仅触发 `integration/prd-unique-avatar-20261229` 或手动调度，固定 fd72。日志和原帧留在临时私有目录并随该次实例清理，仅公布固定摘要；此文件不是整个外观合成或完整PRD验收声明。
