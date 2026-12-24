# 原版纹章限定同背包持久交换

原证据见 [原版纹章基线](NATIVE_CHARM_PROJECTION.md)，C# 最新仓库 panliming666/dof100，原 c3fa367c 冻结目录13个模板；没有新增物品ID、掉落、发放、堆叠、穿戴、分解、修理、真实属性/绑定、真实协议或网络。

V4 已具备原生袋记录、唯一实例、锁、分配编号及专门称号状态，本次仅允许13种已知模板作为**明确可信初始化的单件独立实例**保存/恢复，装备袋9..40+扩展、快捷3..8。旧版本不认识新模板而拒绝，不是对既有存档自动转换，不写真实玩家或C#库。通用 aggregate-only 发放或消费在已知 native bag 时拒绝；赛丽亚/C25固定目录不包含纹章，固定称号交换也不能穿纹章。普通同背包 move/C19 路径对两侧任一纹章明确拒绝；未知相邻模板仍然拒绝。底层可信 create/load/save 全量快照接口仅合成测试范围，不提供原版迁移或实体授权。

新增 `NativeCharmService` 仅可信 host 当前账号、角色、版本及两槽全身份，必须独立核验两个受影响实例没有当前未建模的实际装备记录和 skill-switch 引用；任何 Unknown/PresentUnsupported 必拒，不从 V4 缺字段推断真实记录不存在。现阶段只用自建无外部记录合成 fixture，不连接真实装备资料。由已存原生袋与锁生成现有 `CharmBagProjection`，真实域判据后只变化两位置，保持所有物品数量、实例、保存记录顺序、锁、nextID、穿戴、钱包、疲劳和任务；完整候选经 checked_replacement / CAS，实际成功且准确回读才返回私有构造回执。未知提交不重试，当前无真实主机认证/玩家外部记录核验、不开放实际报文。

## 第七套独立 v1 合成 fixture

使用全新隔离 datadir/socket/marker/password，原 `adapters/mysql/tests/fixture.sql` 已有 ID900 UPDATE拒绝触发器；同版不同合成规则目录不得复用已有六套实例。无 schema/SQL/权限/依赖改动。先运行：

```sh
cargo +1.88.0 test --manifest-path adapters/mysql/Cargo.toml --locked --offline mysql84_v1_charm_service_contract -- --ignored --nocapture --test-threads=1
```

预期 MYSQL84_V1_CHARM_SERVICE_CONTRACT_PASS：独立实例双向交换、移动到空格、锁/错误身份/记录拒绝、真实两连接版本竞争、失败UPDATE完整不变。普通合成内存与V4 roundtrip 验证通用发放/变动/穿戴等仍拒绝纹章。实际正常停止并重启同一第七套隔离 datadir/socket 后：

```sh
cargo +1.88.0 test --manifest-path adapters/mysql/Cargo.toml --locked --offline mysql84_v1_charm_service_restart_persistence -- --ignored --nocapture --test-threads=1
```

预期 MYSQL84_V1_CHARM_SERVICE_RESTART_PASS。未经实际停启与标记验证不得声称真库通过。当前草稿尚未编译，等待统一 CI；旧文档纯领域边界由本独立可信合成后续切片局部扩展，不代表实际客户端完成。
