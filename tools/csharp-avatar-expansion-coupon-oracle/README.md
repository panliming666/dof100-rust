# C1 C44 时装背包扩容券

固定Source c1a8d2be81b08db83ca07f8595bc9188253f1f09，依据 `GameServer.cs:1536..1698`、`CharStore.AppearanceShop.cs:73..87,197..215`。本券必须已在角色普通背包或快捷栏，不收点券；只在Town按下一档使用一份。独立旧+7物品不作为45档券。完整C44允许零物品码按格找到实际券，短10字节请求则必须非零码；错误列表、码、格、重复格、锁键、错误档及非Town均保留原12字节失败回执，携带原列表/实例/码。

成功顺序为ACK44→N14（减少一份或清空）→完整时装背包N13。保留原空格清除4类实例属性、剩余份数保留属性、原严格WriteReceivedItems槽唯一性及周期清理；普通物品与未知字段不额外重建。固定材料旧凭据、原串CAS、同次世界与角色提交以及当前ID会话采用沿用已有稳定接口。模板本身无VoucherDays，伪过期时间不被当成可删除的限期券；高模板号原GrowthUntil隐藏规则仍使用原getter。

SourceCore120包含45档各成功/重复、一次只消耗1份、快捷/扩展槽、false锁键、错容器、零码/短请求/截短及多余字节、Town、重复本格/其他格、旧raw/同值hidden、真实角色/世界触发器、清除/保留实例属性、其它已过期券清理、旧时装容量下限、GrowthUntil、外来期限、满包、换装引用修剪和最高档。预计58成功、236完整帧；SQL逐项对照且并发只一个提交。另经真实HTTP/585/8/C4和C637屏障，完整Dispatch/NativeTCP10条5成功5拒绝，预计20帧，保留世界/所有角色/账户/文档及旧名册缓存/凭据全断言。

依赖C64时装容量候选2d58db0c，但不混用购买回包或点券扣款API。新增模块`avatar_expansion_coupon`，原API/其它C44入口保留。三个exact由同名workflow精确分支及本地现金runner `-Suite avatar-expansion-coupon`执行，独立loopback33360临时两库前缀`dnf100_avatarcoupon_`、环境`RUST_AVATAR_COUPON_*`和`CSHARP_AVATAR_COUPON_SOURCE_JSON`。

当前为待执行候选；Source、SQL与NativeTCP结果以实际执行摘要记账，不以编译代替响应证明。
