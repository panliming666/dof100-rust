# 原版普通 C4 待入场独占预留（不是实际上线）

原版 C# GameServer.cs fff019e613877f2e8685aba2bfe3f4895bd3b800 L64–125 `RegisterOnline` 按角色ID、同实际账号及同 GameSession 引用登记：同一连接允许，其他已占用连接拒绝，不替换；C4 L3141–3142 同连接先解除旧记录再登记；C7 L3281–3307 回到 CharacterList，C3 L2962+ handoff 及连接 finally L261–272 按同连接撤销。原 CurrentPlayer（GameServer.PartyInvites.cs eff67d955 L13）还需真实未失败传输、鉴权、当前 Selected、同账号、同登记引用；ChannelPresence 7b25f89 还需当前 Stream 与频道，Transport 6f76fca1 L43–67 发送失败标记/关闭/退出。CharStore.Arad.cs a1e75fb L37–66 真实账号首/末连接还涉及 Arad campaign 时钟及持久化，此行为未实现。因此本阶段只实现**待入场独占**，不声称online/Selected/CurrentPlayer/Arad/好友presence/实际C4/Town成功、认证或真实连接。

同一个真实合成 pinned Memory 仓库持有唯一私有预留表；不同应用 service 无法各自构造第二张登记表。可信宿主从实际 issued CharacterList 开启不可复制的局部连接 capability（私有唯一 Arc 引用，绑定repo/realm/owner/profile），不是鉴权或已选角。预留前必须拿同repo、同列表token、文档已确认的实际 pending admission、已实际保存 Present 共享文档观察；保持原 realm 读锁，将完整当前账号/名单/各角色全状态及当前 shared document revision/值使用同一既有验证器重新核对，然后在仍持锁时取得唯一私有登记锁并插入。锁顺序 realm→registry，不允许逆向获取；没有 check/unlock/insert 竞态，没有角色/world/roster/wallet/shared document 写或 revision 增量。

角色ID只允许同时一个连接预留；其他连接的申请拒绝，不解除现有预留。当前同一连接、同已发行 list token、同角色/account/doc/索引完全匹配时幂等返回原私有预留token；新列表/更改状态/切换角色必须显式 return-to-list/解除原token后才可下一次申请，此为已证闭合子集，原版 C4 隐式切换暂不覆盖。仅匹配 repo、connection 和确切 lease 引用的 receipt 可显式 return；旧 receipt 即使描述同角色也不能释放新预留。显式 close/transport failure 或 connection Drop 执行准确的 matched release；receipt Drop本身不释放。任何登记锁poison/异常不恢复为空，不能据此抢占。当前角色/共享文档后续变化不会将旧预留升级成新的权威，未来实际选角发布仍须重验全部当前状态与未支持的原版副作用/完整初始批次。释放旧资源不依赖仍当前的角色版本。

测试使用真实同repo C5 birth、实际 saved document、actual issued N2/pending admission，经两个独立服务争用同一登记，测试同时申请唯一成功、同token幂等、错误owner/repo/未证文档、doc-only stale、名单变化 stale、unknown wallet/ASCII拒、同连接显式返回重领旧token拒、其他role独立、Drop/close准确清理，并比较真实role/wallet/roster/document未变。只涵盖同一Memory仓储的单进程合成范围；SQL独立连接或多进程不宣称共享此登记，后续须有明确单一host/authority隔离设计。
