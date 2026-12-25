# FIX-0004 冒险团挑战原版目录静态资料

固定 C# 71493a591de50bbee3a6897eb9521ab3b64082ce [AdventureChallenges.Pvf.cs](https://github.com/panliming666/dof100/blob/71493a591de50bbee3a6897eb9521ab3b64082ce/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AdventureChallenges.Pvf.cs) blob f78e8c2eacd7e884808f3bdbf6a767449da03c70，源声明来自 adventurechallenge.etc/challenge.lst。ChallengeRule 结构来自 AdventureChallenges.cs blob118321e3da55402c7cbf10a419cae9db6460ea29。

精确178个唯一ID、81种Category、30种原Kind文本、67个非空Conditions、14个非空Requires。完整保留非单调源顺序，以及每行ID、Category、Kind、Goal、带符号Main/Sub、原有序Conditions/Requires、原Emotion字段；例如203与204的条件顺序相反，70的Goal=20000、Main=25000，两者不能合并或根据名称推断。特意不导入Item/Quantity奖励字段，不解释条件为真实权限。

五个非零Emotion声明：250→34、4→35、60→36、43→37、57→38；不是账号已获得、角色已选择或可使用状态。0保持原未声明，不能据此产生心情效果或奖励。

`adventure_challenge_source_rows`、`adventure_challenge_source_metadata` 返回只读原声明与零基源序号，未知None，不创建计数行或做任何达成判断。原顺序全字段FNV64指纹9f1a6552e069d2cc，按源顺序折叠ordinal、ID、Category、kind字节长度/kind UTF-8、Goal/Main/Sub、两个列表长度及每项、Emotion；所有数字LE 32位。候选3测试待联合本地编译，未实际运行。不修改现有NAC1/计数模型、角色状态、解锁、选择、授权、奖励、网络、DB或登录。
