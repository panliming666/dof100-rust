# 原版 C305 开通与 N13/12 初始容量子集（离线）

固定 C# `3a80e8414c5935bc627b5490b52754c5315d3da5`：CharStore.AccountCargo.cs blob182dd62 的 CreateAccountCargoAsync（空请求、1/305成功1或Fail20、随后主背包N13及账号仓库N13）；Packets.Fail 返回三字节 `[0,code,0]`。CharStore.AccountCargoItems.cs blob70641c5 的 AccountCargoItems13：容器12、容量LE16、金币LE32、行数LE16、153字节行，按槽位排序，追加真实开封、耐久、打造及能力记录；CharStore.PersonalCargo.cs 证实仓位从0起。

本切片实现严格空 C305 body、成功 `[1]` / 明确拒绝 `[0,20,0]` 的离线编解码，以及限定初始容量0/1的N13容器12合同。容量1保留显式金币与0或1行，唯一合法仓位0；143字节属性原样保留，不默认零。其他容量和无效行拒绝，未实现扩容、现金购买、货物移动或真实网络发送。

只有真正双版本提交并通过服务层回执检查的 `CommittedAccountCargo` 能派生应用层成功 body；普通只读header不能。未知提交结果不等价于拒绝或回滚。不从容量头推断金币/物品列表：C#开通会保留既有body，本Rust仓储仍只维护金库头，缺少实际仓库内容及主背包钱包/属性，因此当前不提供完整 C305 成功后的 N13 序列。独立N13 codec仅供显式提供完整内容的离线测试，不代表真实账号状态。

Dot 云端 Rust 1.100.1 对 d0d9a54 基线与 C305/N13、C21 两独立协议模块组合的精确119文件源码执行 workspace 322/322 全绿（313基线 + C305五项 + C21四项）、fmt check、严格 Clippy、locked/offline Release、六项既有 CLI 全通过。两独立分支仅拆分共享 wire/lib.rs 追加导出；合并两追加段得到实际测试文件。测试提交 C305 `351cd14027cc9d17bd0233735e1b1b98e53c60fc`、C21 `0a8072f69f5a73bd1e61e4422825c84d978c65fc`。当前仍待统一 GitHub 复验，不宣称客户端或实际网络/新数据库业务验收。
