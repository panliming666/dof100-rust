# 原版普通共享晶块 C21 数据准备

本模块仅纯确定性数据准备，输入已验证当前角色、独立完整的账号材料前后观察，以及同一真实账号 Cera 钱包观察；**不是实际提交凭据、成功公告、认证、扣款或客户端发送**。现 v18 实际账户材料兑换尚不接本模块，未来实际存储层须在提交成功后才可将其结果用于回应。旧 generic Seria21 角色存储不参与。

## 确切 C# 源与测试证据

当前原版 `0b922aab78452d5cc0e279ff24eee6181125c9b9`：
- `GameServer.MedalDaphne.cs` blobac219a74ee6ab01686789ff26e578e6d3d8453d7：原 SKU3033..3036 普通 NPC2/shop15；实际购买成功后 `ApplyTicketRow`，ACK 长171B：1、当前角色金币u32、两个0 u32、当前账号Cera u32、购买后绝对目标153B行、末0；之后原 `SendCraftChangesAsync` 与独立 `GoldWallet14`。没有把 Cera 当成 N13 的 item1。
- `GameServer.EquipmentCraft.cs` blob42c8a484da88a797d2304bae4cdaaca86d844395：实际变化槽号升序；四目标363..366在源367之前，源不足不发成功；合法消费耗尽使用 MAX/0 清空行。普通材料两行属性源实际为零，但未知固定槽metadata不得猜。
- `tests/NativeAccountFixedMaterialsMySqlRegression/Program.cs` blobc67a0438e4390cc06caf9ac4d65018a0e52f273d：原真实处理器/隔离MySQL，L198–207检查ACK171长度、完整绝对目标153B及源/目标N14，L258检查清空行。未得到完整171+3×156原全包捕获；本阶段 golden 是源规则独立字段构造，明确不是原捕包。
- 复用 Rust `Seria21Request/Accepted/Reply`、`PreparedSharedMaterialView.changed_deltas`、`InventoryNotification::BagDelta`、`GoldWallet14`，非新协议编码器。

## 安全闭域

仅实际原 single-item（数量1）四色交换。当前有效 canonical NPT1 terminal24 或 NTD1 consumed26，前后角色值相同；明确拒未知状态；复用已验 `native_closed_starter_bag` 的当前完整 ordinary bag/金币观察。账户修订恰+1、角色修订和选角代次不变，同realm/owner/role，纯sealed候选必须与独立完整账户余额观察完全一致。Cera前后真实观察 realm/owner/profile/amount/rev一致，非负，不能默认0。旧账户/角色/缺元数据或者观察不一致不返回数据。所返回的已知份件顺序为 ACK、目标N14、来源N14、独立金币N14；不把它宣告为所有原版状态的完整消息序列，不构造未知活动/任务通知。

纯专项：`cargo test -p dof100-server --test native_shared_seria_reply`。三测试使用实际 synthetic memory 出生和受控钱包7000、canonical terminal role、独立合成完整材料观察，不声称真实DB交易。分别测试源派生171+3×156和绝对目标/源耗尽、四颜色及来源残量、错角色/版本/账号/钱包/请求/metadata拒绝。实际执行结果由之后云工具链/CI验证。
