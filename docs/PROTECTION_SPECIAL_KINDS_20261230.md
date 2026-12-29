# fd72 六类 Kinds 目录保护分类

本切片只扩展 `bag_protection` 已知物品类别 provider。固定 Source 为 `fd72e69992bcdf9cf46257469944832420df8a28`；原定义目录、三目录、31历史边界与四保护业务原测试保持。未取得物品、开盒、穿戴、宠物奖励或护石获得业务证据，不将类别覆盖计为资产功能完成或新增613叶。

原 `GiftCatalog.Kinds` 六个完整类型：`[talisman]`1071、`[creature]`938、`[artifact red]`59、`[artifact blue]`44、`[artifact green]`42、`[odd]`9，共2163个唯一ID。生产资源为原源逐ID `CategoryRange` 的排序三元组，32个为9..64，其余2131个为65..120。未知ID仍Unmapped；未修改容量、交易、锁、角色当前本人、raw或隐藏固定池令牌规则。

## 原源与边界实证

`tools/csharp-protection-catalog-oracle` 新增 `--kinds`，只读取原程序集实际六种目录，不按数值段推断。对每个ID实际调用 CategoryRange、BagRange、AllowedBagPosition，以及705/267的PlanProtection；展开阶段0..3与每个类别/开格边界。原 --batch/--gifts/default 导出保留。

实际本地.NET10（原DLL SHA256 `05146a9e9e767a53fef809ceb43fafd24a27571b5d8a7da7b7d789a6decf98df`）：

- Source 2163，`private/protection-kind-catalog/source.json` SHA256 `e6d70776055ff5611c1c8d7e3da0e543857fc2211294691114614ec6fda2f186`。
- Native exact `actual_fd72_protection_kind_catalog_all_source_boundaries`：类别及有限资源ID精确一致，Allowed142502、Plan285004；含512个原装备锁接受边界，未知仍未分类。
- 本纯边界构造仅已有行读取模型，不是物品发放或整条客户端验收。

## 真实保存及TCP代表路径

`tools/csharp-protection-kind-cases-oracle` 经原 CreateAccount/CreateCharacter/CommitCharacterState 存入既有物品，再用真实HTTP、585、C8、C4、C637进入；验证旧主包护石100400002、特殊装备400410000、宠物装备2747155仍在原格。705首次3保存、重复3无操作、267非装备3拒绝、706首次3保存及重复3无操作、关闭容量97格与错类别233格各拒绝，总17、保存6、拒绝5、noop6。未修改会话资格/等级/特权。

Source17（producer09b586e54）：

- `private-host-runs/20261229204809653-2e4eaac9/source.json` SHA256 `7b6fac8adc7f515038cf4bb4bc027698e62d5227e38acedc929a87181569f1b2`。
- 同目录 `login-proof.json` SHA256 `cfb4e086aba35277ccef2793ca2351d74fc6ba55b6fbbd4a8c269b62d1cb6c3c`，仅私有读取。

Native producer1624fde5b：`private-host-runs/20261229204847799-abcf70b1/summary.json` passed、ResourcesCleaned=true。原完整SQL与物理/raw/缓存对照不削弱；真实TCP逐请求全部源帧和物理状态精确比较。

- `actual_fd72_protection_kind_cases_sql` PASS17/保存6/拒绝5/noop6。
- `actual_fd72_protection_kind_cases_tcp` PASS17。

本地入口 `protection-kind-source.ps1`、`protection-kind-native.ps1` 默认Plan、显式Execute，复用既有隔离资源/离线包/私有日志规则。Native参数 SourceFixture/Sha256、IncludeTcp、LoginProof/Sha256；fixture严格hash校验。元数据另设 `CSHARP_PROTECTION_KIND_CATALOG_JSON`。

## 精准CI

`.github/workflows/rust-native-protection-kind-catalog.yml` 仅匹配 `integration/prd-protection-kind-catalog-20261230`；固定fd72/.NET10.0.100/Rust1.88、六目录Source、23559旧目录保持、不上传原数据。只执行受影响strictClippy/纯边界/SQL17/TCP17；临时MySQL隔离，summary只含静态marker与摘要。两个bash块已bash-n通过。