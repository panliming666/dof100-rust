# F-020 旧刃影角色删除与名单转换的首个实际入口范围

固定原源 fd72e69992bcdf9cf46257469944832420df8a28，基于 Rust dev dad979cfe6。原 Source217 参考由 1b3ba36a868139d783dd79a66cd57922740d9813 提供，保留其 host=false/store=false 标签；本批新增原 HandleAsync 登录与真实 C6 对照。

## 生产差异

此前 Rust 把任意非 null 的角色 blade_song 一律当作禁删。原 BladeSongRestrictions.Parse 仅把对象当活动角色，converted 必须是 JSON true；已转换或记录等级达到100时，旧角色限制解除。原 C6 用 CharRow.Level 判断一次，CharStore.SaveRosterRemoval 另从物理 StateJson 的 level/job 整体 ParseState 后再判断一次。解析失败回退 level1/job0，两层保护都保留。

实际 Source 进一步证明，C8/C6/C7 等 SendRosterAsync 都先执行 BladeSongConvertRoster，再 PrimeRosterAdventure 和 N2名单。每个满级且未转换的旧标记角色独立 CommitCharacterState，写 converted=true、converted_reason=level100、converted_at；已转换者不重复保存。失败删除后的名单也执行此转换，因此同一身份下一次请求可能合法。Native 在 publish_roster_snapshot 同一位置接入该循环，逐个使用既有 no-Cera-delta 保存器和 Source JSON 编码；拒绝保存保留该行继续，CommitOutcomeUnknown 保留不明确结果语义并停止连接。转换本身不发放奖励、不改变等级/背包余额。

账号级 BladeSong 注册保护、原公会/身份/在线/原串和固定材料隐藏版本保护保持原路径。没有为了允许旧标记删除而直接移除这些保护。

## 已实际验证

- 原限制 API217条：18种原始状态×6记录等级×2活动结束输入+null行；完整 Parsed、Restricted、CanDelete 逐项一致。没有把217条当作217次实际删除。
- 原真实登录 HTTP入口函数、C585/C8与Native实际TCP：16组旧角色状态、33条C6、10次真实删除、5次独立转换保存，完整231个命令响应帧一致。C637只读ACK作完成屏障。
- 包括 null/数组/数字/文本旧字段、converted=true/false/文本/大小写、满级未转换、记录与物理等级不一致、job损坏导致整体ParseState回退、未知中文/加号字段、正共享材料池、重复请求和外账号身份拒绝。
- 初次名单完成3次转换；另两次物理等级/损坏job负例在C6前经原Commit重新落未转换状态，C6拒绝后各有一次独立名单转换，下一次相同身份才删除。Source每次独立保存次数都有显式断言，Native全world/revision、全部账号、全部物理角色raw字符串/metadata、全部文档逐步强比。
- 三条受影响纯回归通过：原身份输入、公会/注册/旧凭据保护计划、ParseState整体回退。局部严格Clippy通过。

Native只复用原额外操作前的合法外部输入，不复制Source After作为执行结果。converted_at 作为原外部时钟样本用于测试HostClock：限定在原请求开始/完成之间，短转换循环同秒，再由Native真实转换器生成状态。

## 固定证据与复验

生产者 fff9261241aaff2ab63fed5ba55b02befe9036e6。目录 D:/dnf/rust-parity-audit/local-env/private-blade-delete-network-fd72-runs/20261229223836488-82bf8700，summary.json 为 passed/ResourcesCleaned=true。

子目录 blade-delete-network-fd72：

|文件|SHA256|
|---|---|
|source.json|9e38fbc074a309946ee77162d182650fab841c9479cdd7c4586c8aaba441608c|
|source.json.guard.json|1e2ac60963225782f331ae5c274601208277f5edb71bd3ee710e9fcc62c0eac6|
|synthetic-replay.json|4b78df122a1438715e0b3fd03b297b3fc694b7610ade7797bb7694233a7850ba|

复用配置含合成登录凭据，保持私有。runner suite blade-delete-network-fd72；测试一为 @lib exact blade_delete::tests::actual_fd72_blade_deletion_restriction_matches_original_api，测试二 target blade_delete_tcp exact actual_fd72_blade_legacy_delete_native_tcp_and_complete_physical_state。CI rust-native-blade-delete-fd72.yml，精确候选分支 feat/prd-blade-delete-candidate-20261230。

## 仍待独立验证的边界

本批活动主开关关闭、账号级新成长注册缺省。没有把它计作开放活动注册、典藏 AdditionalCharacters、多在线删除、全部角色类型的完整F-020完成。名单转换的逐次SQL失败、发送失败及活动注册闭合语义将继续独立补证；现有注册保护仍保守保留。旧68证据和pin未修改。
