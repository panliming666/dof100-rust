# 原版勋章48项静态数字目录

固定 C# bd056dcec0d08ecf370bcbacea131dfb7be28fb8：`medal-daphne.json` f05a2150 仅取 Flags 的48项模板ID与原bool，`equipment-meta.json.gz` 232d3b00 完整CRC/ISIZE复核，48项全部有原raw Level/Rarity（EquipmentMetadata.cs 8e7b6bd0）。`GameServer.MedalDaphne.cs` ac219a74 的原勋章显示读取 Flags.ContainsKey；本模块只保留源bool，不解释其适用/权限/效果。

原47项raw Level50、1项500380000 raw Level17（唯一true且rarity6）；raw rarity0:6,1:6,2:8,3:14,6:14。全原数值排序后 FNV-1a64 摘要8ad9104ec102e851（ID LE、bool0/1、level、rarity），源回归非真实性或权限凭据。不提取 Offers、价格、宝石、Emblems、装扮、资源/美术、名称或任何属性效果/适用规则。

仅静态查询与只读迭代，未知拒。无实际购买、佩戴、镶嵌、强化、属性效果、费用、人物状态、权限、DB/网络/客户端或消息。

测试 `cargo test -p dof100-domain --test native_medal_metadata --locked`：48项全查、各源计数/摘要、原已知条目与非成员拒绝。
