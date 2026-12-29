# 双连接发送故障最小验收

固定原源 fd72e69992bcdf9cf46257469944832420df8a28，基于已交付 dev dad979cfe6。

四个独立原 HandleAsync 双 TCP 流程均经过 HTTP 登录、C585、C8、C4，随后主连接真实使用升95胶囊并重复请求。接收连接只在目标 N1331、N1878、N2 或 N1337 的原 Stream 写入边界抛 IOException，保留已发送前缀、失败尝试完整帧、当时真实缓存与全部持久状态。Source 端的异常流包装是测试夹具，未修改原资格或业务实现。

Native 的四项均运行真实 Host 和两连接，使用既有仅编译进 lib test 的 accepted socket 写侧关闭夹具，原 NativeServerWriter 实际 OS write 返回错误。逐包比较全部已发前缀及失败尝试帧，逐步强比世界 revision/globals、全部账号、全部物理角色 JSON 原串与 metadata、全部独立文档。主请求继续收齐 C637 完成屏障，重复请求无第二次发奖；接收方 handler 释放原在线绑定，失败计数恰1。

缓存比较取真实共享 helper 已采用值，观察器只存在于 cfg(test)，不改变缓存/写入结果：AdventureOwner、AdventureDay、完整 AdventureProgress、Challenge1763、ChallengeMasteryLevel、LastMasteryExperience、ChallengeAwardPending、LastChallengeState，逐项等于原 Source 失败写入当刻。断线后的生产 endpoint 仍按既有规则清除绑定/缓存；没有为了测试保留退役端权限。

四项 Source 与 Native 均通过，共 1035 个命令响应帧：1331=257、1878=258、N2=259、1337=261。每项4条命令、两连接；包括失败前已完成的独立角色/世界/挑战保存，没有回滚已提交资产，也没有中断原请求连接。

此次是既有生产行为的边界证据，未发现需另改生产共享规则的差异，不扩大其它故障类型或副本范围。Source217删除限制API不是本批C6证明，后续作为独立P0处理。

## 固定本地证据

根目录：D:/dnf/rust-parity-audit/local-env。各目录的 summary.json 均 passed、ResourcesCleaned=true；fixture 为子目录同 suite 名的 source.json，复用配置为同处 synthetic-replay.json（含本次合成登录凭据，保持私有）。生产者提交 f8a97e401f。

|失败opcode|private目录|Source JSON SHA256|配置 SHA256|
|---|---|---|---|
|1331|private-golden-capsule-peer-send-1331-fd72-runs/20261229221821933-83b51522|a3176211f889dc86fc758fd9d75b103cac9274aca47cb29f61cc50e4cf0bd4fe|144312e94a39f50f6646db5cbcc3a17218ac1e324bda938baf1715bc35872efd|
|1878|private-golden-capsule-peer-send-1878-fd72-runs/20261229222020826-1040c27d|823fb2d3feec8dfd2948dd6d5edbeef6e1b5c4616cb626b32ffacdb685c63c97|9e3b970e61850d503bf2b77488a1cd7e34ea836f1449cfc2704e9dff6192a04c|
|2|private-golden-capsule-peer-send-2-fd72-runs/20261229222036226-240a81e6|f4d1f98ef8fafd54e202f81259e88103cf87bebc96d84d66c8be69ac8de79dc1|d7a908572047be2210f32505640b3de444bca12afd90b8c6627efaa3dda6c06a|
|1337|private-golden-capsule-peer-send-1337-fd72-runs/20261229222051734-94cda566|14cad1e64a4a3eb58203d49cedfd26200806cba1ce14e9f168c912bb021c4e99|202b2cb8dfaf1cc111978cb25aac414ca0e4078761ab738a3f52d860a7e09b34|

runner suite 为 golden-capsule-peer-send-{1331,1878,2,1337}-fd72，复用配置按原 runner 的 ReuseSourceConfiguration 参数，不重建原源。target @lib，exact game::golden_peer_send_proof::actual_fd72_golden_capsule_peer_send_failure_host_prefix。

CI：rust-native-golden-capsule-peer-send-fd72.yml，精确候选分支 feat/prd-golden-capsule-peer-send-candidate-20261230。CI fresh build 固定 fd72 原源，再执行四项完整原/Native对照。
