# 原版初装分解 NTD1 后继候选（非实际写入）

真原始 C# 100CN oracle: run51752406356/job159988107667, `tests/NativeJob9StarterDisassemblyOracle/Program.cs` blob91dbd3a682db266c6924802819f9effb06623562，83实际断言。实际 job9 C5→原教程完整→C42/C4→C19 actor15 初装肩甲400180181/max32 移主包9→C36 area40/1→NPC11 C26 raw `00ffff0b000000010900`。实际 ACK `0101090000FFFF026F01DD0B0000090000007101931D9A0001000000` 观察3037×9/10100115×1，原代码只保证3037随机5–10（不是固定9）和10100115×1。实际原实例消失、五件保留、N13 exact、共享账号兄弟角色/重开见余额、原重复C26无再次写入、gold/EXP不变。

原 `DisassemblyMaterials.Pvf.cs`31fa87626... rarity0 无其它材料、SoulOf=10100115；`AuctionHouse.cs` L7360–7474 与 `CharStore.Disassembly.cs`49b3df33... 真实奖励、原选中实例及锁/租赁/元数据、原活动副作用。源证明此一初装白装不是租赁/特殊/charm，未命中史诗碎片表。当前不新增普通装备或其它 C26/C235 规则。

纯候选仅接受独立可信 current NTW1 role25（原场景首任务未接）、同一 realm/owner/account material rev、actual selected-role/ready/entry0/无副本、已独立确认 C36 Town40/1/NPC11、source/两个材料格未锁、完全精确原请求和服务器拥有的随机值5–10。精确重解 NTW1，消耗唯一肩甲 local instance，生成**唯一剩余五件**当前候选、独立 asset rev2及 role26，allocator不倒退；历史六件不可作为当前装备。账户独立十二材料行只checked加3037实际draw、10100115+1，所有其他数量不变，cap/rev检查、任何失败无候选。角色候选不携带账户余额；单独账户前/后候选须在未来同一锁和同一持久事务原子提交才可发布 N13/ACK。不能把纯候选已有roll或历史重放当授权；必须对实际角色、账号材料、选择代次重验，没有任意grant/在线变更入口。

实际原事务还需 Pass17（已接受件数1）和 Journey389 状态及原回执；本候选只明确列为必须由未来真实权威解析的效果，未假定关闭、未发放或跳过。没有当前NPT/NTW/NTQ/NPQ变更、实库写入、可恢复NTD1持久编码或主线/付费后继；后续须原版完整资产与活动/持久化权威批准并验证，再用真实同角色获得路径。不能将此纯代码视为已实现实际晶块获取。

`cargo test -p dof100-storage --test native_pinned_job9_starter_disassembly`。覆盖5–10源范围、真实纯NTW1前序、五件保持、单账户完整候选、错误身份/原请求/area/gate/锁/roll/上限/stale拒绝。非零余额仅合成上限测试，不是原角色已有真实余额或迁移。
