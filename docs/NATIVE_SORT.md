# 原版 C20 主背包窄排序（待CI）

C# dev e491d39fbfc94d8e80c1b61dd850871a49d11943：GameServer.InventorySort.cs d31315d8、CharStore.MaterialSortMerge.cs a096e00e、CharStore.Bag.cs b4ca7e52。原版 list0/current player/Town/order0；类别2消耗65–96+扩展，类别3材料121–152+扩展；排除锁定空/占槽，模板升序及原槽升序，目标可用槽升序。只有类别3/10可能合并，C#真实回归 a4c9c30f 证明3300等合并必须经过真品绑定/元数据等规则。

本切片仅现有原生白名单：六个原赛丽亚普通消耗1106/1107/1108/1112/1113/1114完整保持栈分立；类别3仅每模板最多一个未锁可移动栈（带锁同模板不参与），潜在合并明确拒绝。不添加3300、装备、其他栏、个人/账号仓库、扩容、历史错位纠正、实际绑定信息。已初始化原生记录必须守恒、原有效扩展/锁/序号/快捷和其他栏不动。按原槽映射一次，保留原向量顺序，未移动角色字段不变。

可信当前选角/账号/版本/城镇，以及完整参与分类（源和空目标）的槽metadata、未知记录、引用均明确不存在，缺证拒绝，不能把已有 Rust snapshot 不含原字段当作已证。纯计划不授予资格。真实无变化仅读取验证旧版不保存；变更走一次原完整角色CAS，回执与预期完整候选相符，否则未知拒绝，不重复尝试。Memory/File/MySQL使用既有角色仓储，无新持久格式/依赖或schema。

不提供C20 parser、ACK、N13/N561、奖励、原客户端或网络接入。尚待真实CI：server专项 native_sort（6项，含实际Unix File重开/写失败；Memory竞争、旧版本、未知提交不重试）。既有专用v1 native_services contract与实际restart测试加入独立合成角色8600/8601/8602及既有拒绝trigger 900，保留现有 `MYSQL84_V1_NATIVE_SERVICES_CONTRACT_PASS`、`MYSQL84_V1_NATIVE_SERVICES_RESTART_PASS`，无需新DB或修改fixture。
