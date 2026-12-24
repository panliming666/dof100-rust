# 原版普通新手教程（纯离线合同）

固定 C# dev 614751a：tutorial-data.json b6205aba530d0850891bea580fc3039749dbeac8，TutorialCatalog.cs 47baf98f3f07e3ec41dd74565934833dc8449956，GameServer.Tutorials.cs 97eeb3514cee03fd79aa9f33c5a5d394b80882dc，GameServer.cs fb9a1000aa120d3a96779eb9129c1edc900e3076，Packets.cs 95d9ca89daff35a5d07bf647985a7ee5d35be17d。16普通职业路由，保留源 room 顺序、明确坐标、敌人及终点 boss actor 枚举；两活动职业教程不启用。10002 非连续地图、10005 首图坐标(0,1)、终图(3,0)都是明确事实而非算术推导。7115 的原始固定 actor 402..404、405..407、408..412、416..420 覆盖通用JSON，支援角色不当敌人。普通终图已证规则为全部指定敌人，或非空 boss actor 集全死；7115仅终图416..420。未知 actor 拒绝，防止把支援角色或未知标识加入可信结算。

NativeTutorialRun 只能从真实已配置 fresh profile 和可信 host 提供的 owner/role/run/revision 启动；外部负责真实身份、唯一run、地图加载与战斗证明，本模块不提供这些权限。第一加载必须为真实首图；其后只核已知原版坐标/地图，不宣称验证全部门路、换房战斗条件或实现地图加载。只有当前终图的独立可信死亡集合才可能生成未提交候选。旧/错属/错图/重复actor/未清均拒绝。不得把 C42、C46、C117 或普通客户端自报视为可信完成；原C#中宽松兼容退出标志有意未复刻成授权。

真正持久化教程完成还无原角色存储。为验证回城边界，仅显式 SyntheticTutorialCompletionStore（独立内存单次提交，非数据库）签发 sealed SyntheticTutorialCompletion，候选与 run 精确绑定才可规划原版普通返回38/0(1677,222)dir5，重复拒绝。真实教程 flag、角色版本持久化及退出事务仍待实现；不得把此测试 proof 用于真实服务。无战斗、经验、掉落、奖励、药品、账号flag、事件教程或网络。
