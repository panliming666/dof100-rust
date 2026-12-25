# 原版普通剧情 v20 冒险团现有账号只读前置

范围仅隔离合成schema20 fixture，不迁移、创号、授权、发奖，不执行实际数据库。源 C# 原版 run51785993545/job160096122994 共158 PASS；只读取原独立fixture的 OBS native story state。before C46 world54，rawAdventureSql Presence=JSON-object, rawFieldCount=42, unknown/missing=[]，stableAcrossRead=true，完整raw和normalized值等价（Record/Materials内顺序不同，不是内容变化）。之后C46 world55原42值完全不变、重放55；C42 world56 only ChallengeState 58/59/60各新增实际1142金币；普通C34 world57、60全部字段未变。早前实际975等RNG不同，不固定奖励。

本 fixture 使用该明确存在的 before-C46 原始全部42字段值。源 C# scope不导入；只为独立synthetic realm20001 owner1/5 rules_gen1/adventure_rev1 构造有界 canonical NAA1字节，经独立原NAA1 codec roundtrip和重新编码验证每字段、嵌套NAC1 scope，两个owner不共享字节。每份1533字节。真实原 source CapsuleWeek=461, Month=202612，AradState完整1047字节原样保留（不解析其中历史状态、不执行其他系统）。它们不是登录、新角色或缺失源账户初始化依据。owner7 明确SQL NULL pair，无构造初始值；未来真实适配器必须拒绝。

`pinned_native_job9_adventure_account.rs` 供Story独立schema20 room-session子模块使用，要求既有 realm/account lock+完整caller_roles已真实decode后，同一当前owner行读取 `adventure_revision`, `adventure_payload` pair，严格同realm/owner/rev/gen读取并校验NAA1；缺/半缺/超界/非canonical拒绝。仅在锁内从完整现有角色的 `live_progression().total_exp()` 构建同scope current whole roster，沿用74f1只读投影，非当前角色经验不丢失。没有额外账号账本、角色镜像、写入、持久化adapter测试或实际客户端。此独立helper必须在Story joint tree实际编译后才算已验。
