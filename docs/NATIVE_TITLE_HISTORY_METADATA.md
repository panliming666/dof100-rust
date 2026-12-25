# 称号簿旧任务履历静态资料（FIX-0001）

固定 C# 9dd3c541cf383ecf7debd40df5a72dce32bd82b7 [TitleBook.QuestHistory.cs](https://github.com/panliming666/dof100/blob/9dd3c541cf383ecf7debd40df5a72dce32bd82b7/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/TitleBook.QuestHistory.cs) blob fa7d23be71e80494c4e7ddc9c32cce78859a8f38。原资料明确旧[clear quest]引用的是之前已交付的任务而非多步骤[quest clear]，这些引用的旧任务当前版本不能新接；不能因为目标履历项存在或原等级字段满足就自动补历史完成。

精确抽取68项唯一称号任务ID及各自明确的旧任务引用、原Minimum字段；56项为10、6项为85、2项为86、3项为87、1项为88。源特指移除栏6511/6514/6538（无对应titlebook.etc行），不同于其余未收录ID。只返回原Prior/Minimum字段或显式移除，不提供原奖励字段，不把未知当有效或无条件前置，也不声称原Minimum是充分门槛。

`title_history_source_declaration` 和 `title_history_source_rows` 只供目录读取。源完整字段FNV64指纹 b2ca9a04f1001f29（按原标题任务升序、原标题ID/旧任务ID/Minimum三个LE u32）；追加3项候选测试核全表、特殊引用及移除/未知区别，待实际本地验证。没有补旧任务完成、接取、称号增长、奖励/道具生成、角色、权限、存档或网络行为；不推历史阶段开放。
