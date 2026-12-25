# 原版仓库反馈两种普通材料的静态观察字段

原版已隔离测试 C# `NativePickupCargoMySqlRegression/Program.cs` ad27673ba9eb186909e53383787d6b1f111f8bc4 L26 / L131–198：3221普通拾取×1使804→805，重复不多给，模拟已回城后806仓库请求被拒，实际805是合法转移；独立3300×10账号仓库数量11过大被拒。此处不复刻任何动作，仅查这两个已知材料的原有效服务器分类、数量及锁观察。

原数据：DungeonRewards.WorldMaterials.Pvf.cs fbe97ff9e8da7b9dffdd2af3a43b8ba4f9491e99 L24 包含3221，DungeonRewards.StoryFragments.Pvf.cs 3f2f743b092f1cb58a93cec27c46a16258a8d80c L10 包含3300；GameServer.StoryDrops.cs e891eff34f0ebb7e3fe9d7d406a77a4175241ff6 L31–33 两类均 IsDropMaterial。CharStore.cs 471481eea6dc07d0ae2ad1fc5a8af8666cb53971 L1847–50 分类121–176、L2103–20 expansion stage 0–3 ×8；CharStore.Bag.cs b4ca7e527c8e0766fa1117c7499dab8945ea894f L14–20/43–50实际普通材料121–152(+0/8/16/24)，不含快捷栏。CharStore.SpiritStones.cs 07f198715ac02ccf4d918019807018727e757c21 L16–69：这两低ID无已知原例外、无MOD时 StackCapacity fallback int.MaxValue（实际 C# NativeMaterialMoveMySqlRegression 156af323 L98–102/183–190 使用现行真实3300 cap做边界测试），不是原PVF STK栈上限声明。

绑定来源原未压缩 account-cargo-policy.json d25eee6b0eaa43ef524ef48b48f36d3f6779c1f9 两项均 [free]；运行时实际 gzip blob6981efa5cf8ee821d2683cb8486fd5aaea5ff809 已经内存严格解压853535B→6815158B、CRC32=DB74F0F4及原ISIZE一致，两项同样 [free]。此是原嵌入绑定表文本字段观察，不代表现行仓库许可或实际账户权限。

Rust新增独立两物品的只读metadata及单个已观察物理行结构校验，未知模板、无MOD条件未知、锁证据未知、错栏、扩展非法、零或超cap拒绝；合法已锁行如实保留锁，不授权消费/移动。未接入NativeBagState恢复/移位，不改现有仓库/拾取/存档/网络，不新增物品、账户或原始规则。
