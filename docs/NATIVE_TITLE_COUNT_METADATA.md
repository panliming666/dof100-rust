# FIX-0011 称号簿原计数目标静态目录

固定 C# a6910295c0fdd63409f79b209a406d5dac3eb010 [TitleBook.cs](https://github.com/panliming666/dof100/blob/a6910295c0fdd63409f79b209a406d5dac3eb010/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/TitleBook.cs) blob a166518fab29b48250d55258ae7f30a672b5a170。原Rules中明确正Count者共72项：MinLevel10为45项、35为3项、90为2项、95为10项、100为12项。只抽取原标题任务/MinLevel/Count，不读取或输出奖励字段。

`title_count_source_rows` 与 `title_count_source_metadata(id)` 只展示原声明；例如6575/6576为1000、6578/6579为500，6595为1（真实连续停留时长另由原逻辑处理，不能从1推断时间或登录后自动计数），不推断任何动作/副本的事件来源。持有、穿戴、宠物、装扮、觉醒等其它目标，以及旧履历、克隆6582、明确移除栏和未知任务均不是本目录的正Count行，返回None，不等于当前称号无定义或自动完成。

全表原源指纹3ba9959d896ad7a7（按原标题任务ID升序，ID/MinLevel/Count各LE u32，以FNV64折叠），单项数字与错ID独立回归。候选3项测试待联合本地验证，未运行。没有接入计数、角色状态、旧任务补链、完成判定、发奖、消费、授权、网络或DB。
