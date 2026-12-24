# 原版指定地点任务（待验证）

固定 C# 57de1c829bbfd0afaaf9f5be7b69d5b619ecd869，SirocoQuestChain.cs b22cd251、EpicQuests.cs fb5ca287、GameServer.SirocoQuestChain.cs 的 HandleSirocoRangeAsync：仅覆盖 ExileRange 显式的16个真实矩形及 PtInRect 左上含、右下不含。请求形状为6字节 C33 echo + quest LE + 两个零保留字节；不处理阵营问答或其他剧情。在原来地点判定前须由可信原版状态提供当前本人 Town、session accepted、保存 accepted、角色 eligibility 和父顺序。已完成任务不规划重新标记；已 ready 且仍合法到达返回幂等结果。保守地要求保存任务记录仍存在，绝不将未知 NPC、LevelStory 或通用资源范围当作可用规则。

Rust尚无原版位置、完整任务状态和角色资格服务；不得从客户端自报构造可信证据。只读服务验证 caller、账号角色、实际仓储版本及等级与外部可信资格证明一致。将来实际保存须与原始任务、位置及会话校验原子同步。当前不保存、移动、ACK、完成、奖励，不实现原 C35/C623 延迟到达重试。

专项命令：`cargo test -p dof100-server --test native_story_range --locked`。五项具名测试覆盖16个确切矩形和边界、六字节校验、同任务和原本资格、幂等及真实内存仓储身份版本。初稿尚未执行，等待统一 CI；无真实客户端或数据库验收。
