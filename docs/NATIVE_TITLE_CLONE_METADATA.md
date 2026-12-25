# FIX-0011 称号簿克隆原物静态目录

固定 C# 6b7c51dfae04023d74885ea6c4d892b873a3feb0 [TitleBook.Clones.Pvf.cs](https://github.com/panliming666/dof100/blob/6b7c51dfae04023d74885ea6c4d892b873a3feb0/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/TitleBook.Clones.Pvf.cs) blob ebf549faca4be8965dcf233b3555541c3cb9f545。源注释明确同版grade 3/4与[clear avatar]原物，升级工具/素材不能视作克隆证据。精确列表224个唯一模板；不推相邻ID、不由数值范围推断、也不假定各模板的实际品级或可穿戴部位。

同提交 TitleBook.cs bloba166518f L46–50、168–191，称号任务6582最低10，源目标检查8个普通部位；实际判定还需当前角色每部位仅一件、原品级/本职业、原部位及期限有效。这里只读精确模板列表与原标题ID/最小等级/部位数量，不取得人物穿戴状态、不判断或修改资格，不生成称号/奖励或消费。

`title_clone_source_ids()` 和 `title_clone_source_template(id)` 仅表示静态已列原物；未知None。完整源ID升序LE u32 FNV64指纹12ea0234955f4813，由原表独立读取。2项候选测试（全表完整指纹/已知与相邻未知和升级券）待联合本地编译。无真实装备状态、角色、授权、网络、DB或交易。
