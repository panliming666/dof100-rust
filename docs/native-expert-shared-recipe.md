# 原版 C238 2600141 共享晶块纯成本合同

单一已证配方，闭合实际源测试形状。未执行生产、共享材料扣减、装备/道具发放、副职业经验写入、DB或响应发送。Rust 当前原生角色尚无这个合法高等级副职业存储状态；下述纯观察不代表实际玩家或实际账户余额。

## 来源

C# 当前 `0b922aab78452d5cc0e279ff24eee6181125c9b9`：
- `ExpertJobs.Pvf.cs`cb32c2713422071e6fee63f483fd5fa6a09f8675，2600141 = job1/rank1、2610034×1，输入3033×10和2610030×1。
- `CharStore.ExpertJobs.cs`c1847214b4e3f299b24f44b468195b81ac894faa，生产检查已学习配方、rank、数量1..999、catalyst=FFFF；固定晶块旧错槽从候选剔除，普通材料保持原逆序合法消费；完整产物/容量/经验计算后一次提交。这里不推知多份、其他配方或非原测试普通背包布局。
- `ExpertJobs.cs`fffdba6d8f36be8f398bf6949a42aef6f02ba9e9，job1原本每次 Random.Next(2)，Lv63/rank1/exp0单份合法观察只0或1经验，rank和机器耐久不变。不指定或固定实际随机数。
- `GameServer.ExpertJobs.cs`b158e6f1a45285bf2625fc1540823aaa91387c60，C238请求8B recipe i32、quantity u16、catalyst u16；原成功19B实际产物、数量、success/fail、经验gain，另有库存/副职业通知。当前模块仅成本预览，不生成任何成功body。
- `tests/NativeExpertFixedCubesRegression/Program.cs`7633e10a2f78dde20a75bbf15e552336f7997336，原合成真实 handler/MySQL测试源码：Lv63附魔师rank1 exp0，旧错误槽10材料100不合法，固定363数量0/9拒；固定363数量100消耗10；普通233槽2610030×3→2，234槽2610034×7→8；人物金币1000不变，机器耐久300不变；真实经验0或1，原ACK及一次修订核验。这里依据该受限原测试形状，不用旧错位原余额自动修复或复制到新账号池。

## 闭域

仅完整明确当前 actor/role/account revision，原玩家和Town由未来当前role authority提供，完整共享账户池、固定位置合法plain元数据与已知锁；当前普通角色背包观察为原测试两行（不把它们计入共享池）；其他普通槽数/属性、新产品槽、批量/其他配方或其他副职业状态均未覆盖，显式拒绝，不称为原游戏规则禁止。返回描述性固定材料cost10、普通cost1、产出1、期望数量和允许经验范围，无任何真实状态写入/发放。

纯测试：`cargo test -p dof100-domain --test native_expert_shared_recipe`，三项。实际运行结果由之后云验证。
