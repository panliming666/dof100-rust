# 阶段玩法：原版觉醒的静态等级边界

核验基线 Rust 086b8da，当前C#固定8cb9258a，95参考源固定48bed220。本页记录直接源码及源测试断言，不定义历史开放表，不接入实际角色、技能变更、发奖或存档，不将等级条件等同完整觉醒资格。

## 100CN真实现行级别

[AwakeningProfiles.cs](https://github.com/panliming666/dof100/blob/8cb9258a33454dd044279180efe2266c2df9aafa/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AwakeningProfiles.cs#L7-L12) blob69b03b3f 从内嵌 [awakening-profiles.json](https://github.com/panliming666/dof100/blob/8cb9258a33454dd044279180efe2266c2df9aafa/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/awakening-profiles.json) blob2a27044d 反序列化职业、分支、觉醒阶段及 MinLevel。只读结构统计195个不同(job, branch, stage)键，MinLevel如下：

|觉醒阶段|现CN100 profile数量|唯一最低等级|86/90/95阶段的等级上限与原门槛|
|---|---:|---:|---|
|第一觉醒|66|50|均有达到原等级条件的可能|
|第二觉醒|66|75|均有达到原等级条件的可能|
|第三觉醒|63|100|三种较低阶段均不能满足此现行原条件|

上述行数不是完整职业数、实际可用转职数，也不是对195项逐个运行测试。[AwakeningDialogue.cs](https://github.com/panliming666/dof100/blob/8cb9258a33454dd044279180efe2266c2df9aafa/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AwakeningDialogue.cs#L19) blobee4fa421 对指定三觉对话要求Lv≥100、已有二觉以及当前任务资格、已接取、未完成及原条件；[同文件L66–69](https://github.com/panliming666/dof100/blob/8cb9258a33454dd044279180efe2266c2df9aafa/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AwakeningDialogue.cs#L66-L69) 在执行层再次检查等级及第二阶段。仅满足等级不赋予资格，尤其不能由阶段配置开关替代未知职业分支、任务或技能条件。当前100默认不变。

## 95参考源的不同边界

- [QuestProfessionReward.cs](https://github.com/Cec1c/ServerS5A9/blob/48bed22004d8e8f5744936f1fab364c52f3e24c4/Server/DfoServer/Game/Quests/QuestProfessionReward.cs#L35-L50) blob2873462b 的现行职业奖励路径只允许觉醒目标阶段不超过2，并校验真实原任务形状及当前职业状态。该明确闭域与CN100存在第三阶段的profile不同；不能为95主线直接复制CN100三觉，也不能推广为任一历史地区所有玩法的断言。
- [QuestAwakeningTicketTests.cs](https://github.com/Cec1c/ServerS5A9/blob/48bed22004d8e8f5744936f1fab364c52f3e24c4/Server/DfoServer/SelfTests/QuestAwakeningTicketTests.cs#L23-L62) blobdd3f558d 的合成源测试明确一觉券最低50，二觉券最低75，并断言低一等级拒绝资格；其另有同版PVF参数化测试，未下载PVF、未执行，不能标作外版实测。[QuestTicketDefinition.cs](https://github.com/Cec1c/ServerS5A9/blob/48bed22004d8e8f5744936f1fab364c52f3e24c4/Server/DfoServer/GameWorld/Items/QuestTicketDefinition.cs#L25) blob6059939b 的独立券仅区分已见一二阶段，实际资格还读模板资源及地点等条件。
- [QuestLegacyAwakeningTests.cs](https://github.com/Cec1c/ServerS5A9/blob/48bed22004d8e8f5744936f1fab364c52f3e24c4/Server/DfoServer/SelfTests/QuestLegacyAwakeningTests.cs#L22-L46) blob380da803 源测试针对外传职业零分支的一觉路线，明确Lv50、职业、现有阶段与前置等独立限制。不能从普通觉醒任务形状或券测试推断所有角色行为一致。

结论：先用现CN100原等级门槛约束低阶段是可解释的兼容政策；一二觉达到等级条件不意味着历史开放或真实可玩，三觉低阶段不可绕开原100级门槛。86JP、90、95历史实际技能/任务/券完整目录及各地区首发或替换日期仍未知。没有引入外版代码、资源或任何实际角色行为变化。
