# C6删除自身保存失败：原零ACK关闭及重登重试

依赖F-020首批51b3和转换失败补充347，固定C# fd72；本分支已整合正式dev9e762db06b23cacb7b00325a48313b2b7b48faa0（#434）。

## 实际差异与修复

原 DeleteCharacterByIdentity → SaveRosterRemoval → SaveFile 没有吞掉SQL保存异常。新原HandleAsync真实Socket夹具只用一个已转换角色、两次C6：cn100_world触发器拒绝第一次删除，角色/世界完整回滚，原连接零ACK/零名单后关闭；删除触发器后重新HTTP入口函数认证、C585/C8，再次同身份正常删除。原普通重登零世界保存，成功删除一次保存。

未修Native实际首个多余包为 class1/opcode6/length19，保留失败日志。fa773把存储Err传播到原连接关闭路径，只有bool资格拒绝继续原Fail20；CommitOutcomeUnknown专用语义保留。修正后关闭和重登均过。

随后完整Globals断言又定位到最后成功删除时漏补一个外国账号的基线零余额钱包。原SaveFile始终PrepareMissingAccountCera。2aa仅抽取store/selection.rs既有no-delta相同循环并由C6同事务复用，不改变该writer原算法、不新增保存、不扣款/发奖，不把镜像重新相加。失败触发器仍回滚这项待写变化。

既有Native-only game_role_delete_proof此前假定SQL异常返回Fail20，本批按实际fd72证据校正成零前缀关闭→普通只读重登→重试；原全部回滚、身份、公会、外户、重复、Selected保护、重开存储断言保留并实际全部跑过。旧Source68 pin及断言未修改。

## 最终实际结果

提交8218bbe107b6ab39c0a0256b11a48a5365595f9c在整合434后，局部strictClippy及两份独立新schema/user本地专项全部通过：

- 标准suite：Source217原API + 原2条C6/Native完整7帧 + world/revision、全部账号、角色物理raw/metadata、文档、断线前后及重登后强比。summary：private-blade-delete-storage-fd72-runs/20261229231414164-c5026416/summary.json。
- 独立旧保护回归：Native原native_role_delete_tcp全流程，新增noAck/reconnect/fullRollback标记。summary：private-blade-delete-storage-fd72-runs/20261229231614914-5a04ea8b/summary.json，LegacyRoleDeleteRegression=true，仅表示该独立回归，不伪称此轮重复执行了Source/Native2条C6。

两份summary均passed、ResourcesCleaned=true。原失败记录仍留在private-blade-delete-storage-fd72-runs/20261229225246766-b1f0c302（多余ACK）和20261229225625017-19300e31（钱包差异）中，未减弱原状态断言。

## 固定输入及执行入口

根目录D:/dnf/rust-parity-audit/local-env。固定原Source由a02febe467生成，目录private-blade-delete-storage-fd72-runs/20261229225246766-b1f0c302/blade-delete-storage-fd72：

- source.json SHA256 c915ec05fd355a4b9b1744f4bf34f6908904518b446b04788f02ab39e221af47。
- source.json.guard.json仍为原217项 SHA256 1e2ac60963225782f331ae5c274601208277f5edb71bd3ee710e9fcc62c0eac6。
- synthetic-replay.json保持私有，包含合成登录凭据；通过既有ReuseSourceConfiguration验证固定Source散列后复用，不重建原33或转换失败5条Source。

runner tools/local-parity/gold-contract.ps1 -Suite blade-delete-storage-fd72：默认两个exact：@lib blade_delete::tests::actual_fd72_blade_deletion_restriction_matches_original_api；target blade_delete_tcp exact actual_fd72_blade_legacy_delete_native_tcp_and_complete_physical_state。

同suite增加-LegacyRoleDeleteRegression并要求固定ReuseSourceConfiguration时，只跑独立新schema的@lib exact game::game_role_delete_proof::native_role_delete_tcp；默认旧环境字段和旧临时库前缀仍保留。新临时随机用户仅可使用明确dnf100_golden_rust_数字库前缀。

CI rust-native-blade-delete-storage-fd72.yml，精确候选分支feat/prd-blade-delete-storage-candidate-20261230：fresh固定Source2+217，Native7帧，再在第二个独立Rust schema跑原保护回归。

本批仍未覆盖活动开放下的新成长账号注册、典藏额外绑定或多在线删除；未把F-020整卡记为完成。
