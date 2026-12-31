# 86 和 90 阶段的入口、深渊和新手礼包

在仓库根目录运行下列命令。把 DNF100_STAGE_RESOURCES 指向本地配置包 v1 解压后的 server-config-only 目录。服务端只读取 entry-routes.json、hell-routes.json、legacy-epic-pools.json 和 starter-tree.json，逐份检查字节数和 SHA-256。更新配置时应核对差异、更新摘要并重新跑专项。原始资源和私有配置留在本地。

```powershell
cargo +1.88.0 run --manifest-path apps/native-host/Cargo.toml --locked --offline --bin dof100-native-host -- --check-stage-resources "$env:DNF100_STAGE_RESOURCES"
cargo +1.88.0 test --manifest-path apps/native-host/Cargo.toml --locked --offline --test stage_resources_private -- --ignored
cargo +1.88.0 test --manifest-path apps/native-host/Cargo.toml --locked --offline --lib stage_resources::
```

命令只校验本地数据，不连接数据库或启动监听。模块提供入场判断和奖励计划。分阶段启动仍受 StagedRuntimePending 限制。上线接线还需原生选图、迷宫、组队及库存事务检查，不能只凭一次 resolve 成功就扣票或发奖。

## 入口

StageResources::resolve 同时匹配城镇、区域、世界地图、副本、模式、阶段上限、角色等级、任务、指定难度和队伍人数上限。活动开关、实际队伍关系、可用迷宫和连续剧情进度由原生业务验证。Route::required_item 保留原始材料 ID、数量及第三个字段。

263 条有门记录按副本去重，86 阶段覆盖 130/139，90 阶段累计 141/150。天空之城使用 40 / 7 的 185 号图，旧 3 号图未登记，9503 加速过渡仍由原会话流程处理。60 仅见于地图 10，166–172 和 1003 仅见于地图 25，目标版本均缺少对应城镇门。保留这些记录供查阅，不向玩家返回虚构入口。

## 旧版深渊

使用当前 100 的门票、入口和波次，装备和概率选用 95 参考规则。按副本等级区间和装备创建权重抽取，含 138 件 85 级、110 件 90 级装备。14 个柱子副本只有最后一波最后一个有效敌人死亡时结算，7533 只在终点领主死亡时结算。沿用 95 的区域任务 2002 对 10108 的兼容判断，不写入任务完成记录。

encounter 接收按背包顺序汇总的可用数量。普通通行证优先，时空裂缝仍收邀请函。调用方应在入场事务中扣 ticket，保存同一次入场的 Encounter。档位和随机数来自服务端，随机范围为左闭右开。自动档按权重选 A，A/B/C/D 分别为 8、6、4、0 骰。95 参考表 B 档归一化后的史诗概率为零。每骰先按 1001 分母判命中，再按百万分位判史诗。death 返回空列表代表已结算未命中，返回 None 表示未触发或重复事件。持久化掉落时还需按原生击杀流水去重。

## 新手礼包

仅在任务 3145 首次结算且确认无领取记录时调用 quest_reward。总礼包无租期，开箱生成 15 项。open 读取当前角色实际持有的 Grant、职业、选择和开箱时间，返回消耗箱子、额外钥匙及全部产物。原生库存应一次核对空间、所有权、材料和领取记录，在同一事务提交，失败时全部回滚。

每个限时盒从自身生成后的下一个北京时间 06:00 加 15 天。选择装备时才生成对应的 30 天期限，按生成时刻加 30 天。落库时保留绝对截止时间、绑定、强化和附加字段，穿戴及重登不重新计算。
