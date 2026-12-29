# 同级冒险团进度共享边界

本批固定 C# fd72e69992bcdf9cf46257469944832420df8a28，基于已交付 dev1749805588。

通过原 CreditMaxLevelAdventure 对合法满级角色记入 250 次 uint.MaxValue 范围内的任务经验，真实达到冒险团等级40及点数上限；没有注入积分、已完成挑战或领取标记。随后执行原 HandleAsync 双 TCP 登录、选角、胶囊、重复、双端退选、另一角色使用及重选九条命令。

Source 与 Native 两连接完整 533 帧、世界保存版本、全部账号、物理角色完整原串、文档逐步对照通过。此次升级不改变冒险团等级，另一连接只收到 N1337，没有 N1878 或 N2；保留原旧 Selected 与退选后不再接收的断言。

新增满级选角触发 MarkLevel100HighestMailSent 的真实独立保存。原源使用 JsonNode.ToJsonString，Native MailMarker 曾使用默认 serde_json 字符串，导致未知中文和加号字段在 Value 相等时原串不等。只在该实际写入点使用既有 source_state_json 编码，保留零池原串 CAS 与其它未写入读取路径。先前尝试的 source_selected_physical 广泛编码修改已经撤销。

本地 Source fixture：private-golden-capsule-progress-peers-fd72-runs/20261229215901923-84b109b8/golden-capsule-progress-peers-fd72/source.json，SHA256 a93300a2876fa7de9a42886fc2988b25a0aba1ae5b4a2f1a592dbe2cef04ebc0。

最终 Native 复用此固定 Source，summary 在 private-golden-capsule-progress-peers-fd72-runs/20261229220937561-02c3bfa7/summary.json，status=passed、ResourcesCleaned=true。没有重复构建旧 Town527/Dungeon580 Source。

本地 runner suite：golden-capsule-progress-peers-fd72；测试 target golden_growth_capsule_peers_tcp，exact actual_fd72_golden_capsule_two_connections_share_skills_and_cached_actor。新 CI 分支精确匹配 feat/prd-golden-capsule-progress-candidate-20261230，workflow rust-native-golden-capsule-progress-fd72.yml。

本批没有声称发送故障缓存边界已经验证；该部分继续独立开发。
