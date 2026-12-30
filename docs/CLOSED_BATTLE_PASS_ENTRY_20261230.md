# 关闭活动后的旧战令账号选角

基线Rust dev f2b9b3d0f796bfa88cd6e8abaca3328df752059c；原C# fd72e69992bcdf9cf46257469944832420df8a28。

原管理接口开启2520，真实C44/C507消费完成券并保存账本，再由同一管理接口关闭master。随后主角、副角、主角分别新HTTP认证、585、C8及C4，原服正常进Town，所有战令账本字段保留，不发送1850/1851/1852。这与#448的输出目录串活动配置事故分别记录；本项使用真实保存的合法历史记录，不清空账本。

实际Socket入口只在可信服务端配置无活动开启、当前账号持有合法旧BattlePass时采用新限定执行口。默认execute/execute_requested等API仍严格；其它DevilServices/BladeSong/RubyChests记录与错误owner仍拒绝。新口读取原typed账本结构，原世界中的未知字段和原值随既有保存原样保留，不调用Refresh/事实登记/购买/领取，不实现活动开启时的一般C4。原RequestedRoster、原串及固定材料令牌流程未改变。

只读selection_packets及source getter Town尾包也接受已校验的旧账本；普通持久入口及非getter Town API保留原pristine检查。没有给任何客户端请求增加活动开关。

已执行证据：Source两次真实业务建立账本，三次新登录；Native独立SQL三组完整Selected/全世界/账户/角色/文档对照，真实TCP三会话371个C4帧，包含主/副/主选角。原管理关闭JSON实际用于Native配置文件。另断言默认入口零保存、零发布的拒绝及三个其它owner系统和错owner拒绝。没有把一般开启活动C4、全部战令操作或发送故障外推为通过。

Source固定私有fixture SHA256：6ceb03fd479339322372d2b04325c9cac0cc44a84c966ba046644b3e21f5bd4d。

定向exact：closed_battle_pass_entry_tcp::actual_fd72_closed_battle_pass_entry_tcp（ignored）。

本地复用：tools/local-parity/closed-battle-pass-entry-native.ps1，显式-Execute -IncludeTcp，SourceFixture/SourceFixtureSha256及LoginProof/LoginProofSha256指定已固定输入；独立loopback数据库、用户、实例身份校验及finally清理。Source生成器为同目录closed-battle-pass-entry-source.ps1，--closed-pass-entry真实原管理和派发流程，支持核验过的原DLL引用；CI固定源fresh build。

定向CI：rust-native-closed-battle-pass-entry-fd72.yml；精确触发分支feat/prd-closed-battle-pass-entry-candidate-20261230。
