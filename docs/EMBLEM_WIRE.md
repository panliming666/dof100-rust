# C907 / C908 原版徽章镶嵌与开孔离线报文

证据：C# 仓库 `panliming666/dof100` 固定提交 `3a80e8414c5935bc627b5490b52754c5315d3da5`，GameServer.MedalDaphne.cs blob `ac219a74ee6ab01686789ff26e578e6d3d8453d7` 的 HandleEquipmentEmblemAsync（更名后同blob已重新读取核对）、Packets.Fail。仅按处理器实际读取与实际回包构造，不推断其他字段。

- C908：8B请求 = targetSlot LE16，targetItem LE32，toolSlot LE16；成功1/908为5B = 1,targetSlot LE16,toolSlot LE16。
- C907：7+7*n字节请求，targetSlot LE16、targetItem LE32、count U8（1或2），每项sourceSlot LE16、sourceItem LE32、socket U8。原始模板与孔位字段保存，不当作实际装备实例或资格。
- C907成功1/907：2+6*n'字节（n'=实际去重后来源数量，1或2），1、count、按请求首次出现顺序每个来源slot LE16、已提交后绝对剩余 LE32，剩余0合法。不是扣除差额；源slot可在请求中重复，但成功体不得重复来源。
- 明确拒绝1/907或1/908为 `[0,1,0]`。未知提交结果不能等价映射为拒绝或成功。
- Shape codec/关联检查仅校验形状、方向、opcode与可证明回显来源；没有授权、资产层、孔位/孔色/等级判定、真实客户端或网络。暂不接真实成功回执或 N14 属性更新。C907/C908 的装备属性/锁/材料等未知领域不得由 wire 推测。

本分支草稿待实际格式、编译和回归，不宣称客户端或数据库验收。
