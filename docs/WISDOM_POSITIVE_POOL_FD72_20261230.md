# 智慧正固定材料池的读取边界修复

固定源仍为 fd72e69992bcdf9cf46257469944832420df8a28。本独立树从 d3dac6f7dc 冻结候选起步，合并当时业务 dev f0aeb3c22b；未修改旧冻结树。生产仅三处智慧文件，普通3行为与原字面 CAS 完全不动：

- `ordinary3_pickup` 的智慧分支直接对已保留的逻辑 Selected 执行 GetInventory；原来再传入只接受物理行的 `inventory::runtime_row`，正池存在363..374视图行时会 InvalidRecord 并关闭连接。普通路线仍走原路径。
- `wisdom_pillar/entry` 的 N561直接读取原逻辑 Selected；只在调用明确要求物理行的旧 dungeon profile 时，临时用唯一 `source_selected_physical` 逆转该只读参数，让其只投影一次。Raw-CAS输入不改，已扣费前缀不回滚或重复扣费。
- `wisdom_pillar/settlement_session` 的 N561同样直接读取逻辑 Selected，消除结算后的第二次投影。没有新增资格或排除正池角色。

原 Source 两组都先以原 CommitCharacterState 写 canonical363/3033×23，确认原 FindCharacter 的正池视图和实际SQL物理剥离；第二组再有32个原 GetInventory 可见的材料栏记录。随后实际 C4→1715→78门→付费 C16→37/45→清房/携奖柱→拾取。请求选择原必掉材料10313459；正池组一次成功、重复零写；满材料栏组原Fail22、重复零写。再原显式46/重复→42，固定池始终23。Source 使用短合法测试账号，初版长测试名导致HTTP400的样本不作为业务失败证据。

实际通过：

- Source2 / Native逐包SQL4，所有 Source Selected 原串和完整头字段保持不适配，物理/逻辑及回传原串强比较；原 `RawMatchesCurrent=true` 与 Native exact fence 同时成立。满栏零角色/世界/文档变更，正池成功后物理行无3033、全局原池不变。
- Source2 的显式46/重复/42共 NativeSQL6，逐包正文/Selected/Runtime/SQL完整比较；覆盖新增正池结算读取点。
- 真实 Native TCP2（Source/Native随机独立）：正池和满栏均经真实认证、C4及付费入口取得原生 N38 键；分别验证成功/拒绝、重复零写，再显式46/重复/42，池不变，无关流。
- affected Rust1.88 strict Clippy、`cargo check --tests`、affected rustfmt及专用 `bash -n`；精确终态见开发交接。

私有根目录 `D:/dnf/rust-parity-audit/local-env/private-wisdom-runs`：

| 已验证目标 | source.json 子目录 | SHA256 |
|---|---|---|
|Source2/Native C43 SQL4（原串完整强比）|20261230004148799-bb07b61b|57521b4357216b5cadb11eab7f85b6e2337ea2a5316b8f494bb6d283a789760c|
|Source2/Native清算SQL6|20261230004335245-232b8af0|f63ac0d10a443f8fba8e10eac72fb507f75b8fd6d3db68136130c3eaf1ed3aae|
|Source2/真实TCP2含46及42|20261230004500783-423cb6d1|6d2eee4638a58014bcd8ad415d440f1b8f41cbf6f635a8f6eb13d9a07e4dbd10|

三组 summary 均 `ResourcesCleaned=true`。复跑均用原 `wisdom-source.ps1`、同一fd27c3…原DLL和独立33360实例：

```powershell
./tools/local-parity/wisdom-source.ps1 -Execute -Native -InventoryBoundary @localInputs
./tools/local-parity/wisdom-source.ps1 -Execute -Native -InventoryBoundary -Settlement @localInputs
./tools/local-parity/wisdom-source.ps1 -Execute -Native -InventoryBoundary -Tcp @localInputs
```

本轮独立 target 为 local-env/target-wisdom-inventory。专用工作流 `rust-native-wisdom-inventory-fd72.yml`，分支 `feat/prd-wisdom-inventory-boundaries-fd72-20261230` / `feat/prd-wisdom-inventory-candidate-20261230`，`ci-inventory.sh` 只跑新 Source2、C43SQL4/清算SQL6/TCP2及受影响编译检查，不重跑已冻结d3的五套完整源用例。旧五套全部断言保留。

本修复仍是智慧单人、已验证工厂配置的正池/满材料栏边界；未据此扩展普通3、多人、活动邮件或其它特殊副本。下一项独立死亡/复活/重入链另树开发，不能把本条当该生命周期通过。
