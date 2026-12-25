# 原版多目标狩猎批量候选与离线报文投影

固定 C# 基线 `689c4d` 中 `EpicQuests.cs`（1d730f8）遍历一个角色的全部已接任务，并将同一个可信目标事件命中的各目标计数一起写入同一 CAS。普通 hand-in 单独按原业务剩余总量校验。实际隔离 MySQL 回归 `tests/NativeHuntCountMySqlRegression/Program.cs`（a6fa5e0）已对生产的任务计数、旧快照冲突、N561/C33 字段与交付做过真实检查；它输入合成事件事实，不是 C39 实机。

- 3520：63级、前置3519；DGN80、61803×25 / 66315×1；原初始/第一项一次/独立第二项/全部达标的打包值 537→536→24→0。业务剩余 26→25→24→0。
- 674：60级、无前置；DGN163、63021 / 59018 / 59046 各×1，最低难度2；实际序列 0x40201→0x40001→0x40000→0。业务剩余 3→2→1→0。
- 13041 的真实区域目录包含 DGN80，13040 包含 DGN163。分别与上述普通精确怪物任务存在目标匹配重叠。纯批量测试证明完整候选一次涵盖所有匹配任务，不证明原角色真实接受了这些组合。

`TrustedHuntSnapshot` 只接受外部可信当前 owner/character/revision、完整性、原始和有效接受集合（必须完全一致且不重复）、全部对应的已知普通狩猎行、非负计数及已证明资格。混合、过滤、特殊事务来源（2942/17004）、未知、缺行、非法形状或陈旧版本均整体拒绝；不把某个子集伪装成完整 N561。这里没有高等级角色存档生成或合成 QuestJournal 转换。

`plan_hunt_batch` 对一个已由外部验证的尚未消费事件，在不可变候选中统一调用既存 `plan_credit`；无匹配/已消费时不提出更新。提案仅含输入版本、候选行、变动任务，不增加版本、不生成/消费事件凭证、不写真实角色。不应从客户端自报创建可信事件。实际 C39、owner/run/map/actor、完整任务资格、一次事件消费和全部受影响任务原子 CAS，仍须由真实可信服务完成。

`native_hunt_projection` 只针对同一版本完整可信快照调用已有 typed encoder 生成 N561/C33 progress，不能直接接受未提交批量提案、不能答复未接受任务、不向客户端发送或宣称指令成功。C# 真绿两例的原6B字段及 N561/C33 完整 body 独立 golden bytes。零剩余仍只是达标，不是 C34 领取授权，不生成奖励。

验证入口（待实际CI，不在提交前声称通过）：

```sh
cargo fmt --all -- --check
cargo test -p dof100-domain --test native_hunt_batch_contract --locked
cargo test -p dof100-server --test native_hunt_projection --locked
cargo clippy -p dof100-domain --test native_hunt_batch_contract --locked -- -D warnings
cargo clippy -p dof100-server --test native_hunt_projection --locked -- -D warnings
```

只做纯领域与离线 wire 规划，没有真实账户、角色/MySQL保存、路由、网络、客户端或额外资产。
