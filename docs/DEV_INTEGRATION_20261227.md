# dev 候选整合与登录接入进度

基线：Rust dev `132d7cb064bcedb78cf3c7a057e96d6ca4f5e643`；C# dev `997f24698a39d48e2255490689b611549309528e`。本次不引入两个仓库 main 的独有行为。

## 已整合并验证

Rust dev 已正常快进到 `d0a94aa0a1af5ffcf04c0632ee91ca7c8e424796`，包含：

- v18 原版赛丽亚共享材料兑换候选。
- v19 六房28怪、经验、独立耐久及终局 ready 事务候选。
- v20 同场 C46 清图、经验与待领免费牌事务候选。
- 冒险团熟练度及 C# dev 已观察经验数值候选。
- 原战斗回滚补充分支的测试文件已经逐字包含，保留了对应合并历史；未引入其临时旧工作流。

格式清理后修正了 Windows 条件编译引用，以及 v20 投影参数的聚合；作用域、账号、角色和版本校验保留。

[Actions 51977224501](https://github.com/panliming666/dof100-rust/actions/runs/51977224501) 在同一提交上8个任务全部成功：

| 任务 | 真实执行证据 |
|---|---|
| Linux 核心 | 1,787 passed；fmt、严格Clippy通过 |
| Windows 核心 | 1,760 passed；fmt、严格Clippy通过 |
| schema15 房间会话 | 指定 contract + 同datadir真实重启后restart各1项通过 |
| schema16 初始装备分解 | 指定 contract + 真实restart各1项通过 |
| schema17 首怪经验/耐久 | 指定 contract + 真实restart各1项通过 |
| schema18 共享材料兑换 | 指定 contract + 真实restart各1项通过 |
| schema19 六房完整战斗 | 指定 contract + 真实restart各1项通过 |
| schema20 C46清图 | 指定 contract + 真实restart各1项通过 |

每个 MySQL 任务还执行了独立适配器的普通测试、格式和严格Clippy。普通测试中其余需要独立数据库的项目仍为 ignored；本表只把脚本明确选择并核实执行数及PASS标记的12次真库执行计为本轮通过。脚本要求停机后的状态为 stopped，再启动同一容器和数据卷，并核对启动时间已改变。

测试采用固定digest的MySQL8.4、每次独立库/凭据/marker、无对外端口的Unix socket；不连接现有游戏或玩家数据库。测试证据日志和同数据卷重启记录由Actions artifact保存。

## 分支清理

`MERGED_BRANCH_CLEANUP_20261227.json` 保存了247个已是验证提交祖先的旧分支名称和精确SHA。main、dev、当前整合分支和有活动Actions的分支不在删除范围。

批量远端删除被自动审批拦截，已请求用户对这一具体规模和清单确认；本记录建立时尚未删除。确认后将以每个原SHA的lease执行删除，避免删除在审查后新推进的分支。所有被选中的提交仍可经dev访问。

## 正在推进的登录链路

在独立工作区新增了 `native_transport`：支持与C# dev相同的登录/频道帧、压缩通知头、有界流式读取、普通序号回绕和失败后停止写入。原有受限离线API保持原合同。

新的对照工作流直接检出固定C# dev并编译其实际 `Wire.cs`，生成16组原始帧，再由Rust逐字节比较。[首次源对照51978052773](https://github.com/panliming666/dof100-rust/actions/runs/51978052773) 已通过；`39a2e87` 的完整回归也已通过并已合入 dev。

后续基线已更新为 C# dev `68d38fbd5e2a26e6cbef6a500325a27299ddac1f`，并于本轮再次核对远端 dev 未变化。Rust dev 已推进到 `54ee155a36d85f5efc46123dde7871c28ba36046`，包括真实账号、原生角色存储、TCP 名单/建角、角色外观及冒险团资料投影，以及下表的进城通知和存档事务。

`apps/native-host` 是独立构建的实际宿主库，使用 C# 的 `cn100_*` 表和 JSON 记录；登录失败不会自动建账号或回退内存。HTTP 与游戏连接共用一次性凭据表，MAC 重放、同设备多账号歧义和账号不符会拒绝绑定。密码使用既有 PBKDF2 库，格式及验证行为与实际 C# 账号记录互通。

[账号源对照51981702650](https://github.com/panliming666/dof100-rust/actions/runs/51981702650) 已通过16个原始 HTTP 响应、真实 SQL 回滚和并发注册验证。[角色源对照51982589064](https://github.com/panliming666/dof100-rust/actions/runs/51982589064) 已通过87个创建/拒绝步骤、3个觉醒/收藏/改名投影，以及全局名称占用、事务回滚、并发占名和防 ID 重用验证。

[实际 TCP 源对照51983483322](https://github.com/panliming666/dof100-rust/actions/runs/51983483322) 同时运行真实 C# HTTP/GameServer 和 Rust HTTP/GameServer，使用五个独立临时 schema，逐字节核对31帧：连接欢迎、先 C8 后 C585、C1 账号确认、C684、C5、完整名单、C637、退出和已消费凭据重放。Rust 端按3字节分片发送请求，走实际流读取器。[对应整合回归51983483277](https://github.com/panliming666/dof100-rust/actions/runs/51983483277) 8项全成功。以上验证提交已正常快进 dev。

仍待完成：可启动的宿主入口、最终在线选角及完整进城初始化、C143/C1715 就绪后补发、已有复杂角色状态和账号资料的完整投影。当前 TCP 测试没有发送成功 C4，不把名单/建角通过记录为进城通过。角色外观投影正在独立核对；原始模板来自固定 C# 源码常量，有导出脚本和 SHA256 清单，运行时身份与角色数据从实际 SQL 记录生成，不回放整个测试响应。实际客户端图形回归本轮尚未执行。

[完整宿主源对照51986245376](https://github.com/panliming666/dof100-rust/actions/runs/51986245376) 进一步通过87组角色的三种外观、6组真实冒险团资料及37帧TCP通知。资料用例包含收藏职业选择、熟练度、累计经验、已兑换点数、每月及每周归零、团名和购买计数。角色显示按实际 C# `GetExp` 保留等级经验下限，存储中的旧值不被只读投影覆盖。此提交已合入dev，成功C4仍由后续完整入口负责。

后续按用户明确要求，测试统一在GitHub Actions执行；本地只编辑和提交代码。

## 后续进城组件验证

以下工作均执行真实固定 C# dev 代码，与 Rust 对照；通过后正常快进 dev。

| Actions | 已验证的行为 |
|---|---|
| [51987131586](https://github.com/panliming666/dof100-rust/actions/runs/51987131586) | 完整装备耐久目录；原版 C143 与有效 16 字节 C1715 的进城证据 |
| [51988085052](https://github.com/panliming666/dof100-rust/actions/runs/51988085052) | 四组原生主背包，包含共享材料投影、扩展、钱包、封印、零耐久及负耐久原版行为 |
| [51988898946](https://github.com/panliming666/dof100-rust/actions/runs/51988898946) | 冒险队默认值及真实首次进城随机存档恢复；原版数值目录导出 |
| [51989840659](https://github.com/panliming666/dof100-rust/actions/runs/51989840659) | 29433 组装备战力区间及 51 组外观目录与当前原版一致 |
| [51992219879](https://github.com/panliming666/dof100-rust/actions/runs/51992219879) | 九组冒险队视图逐字节九条通知；十组在线/离线、跨日/跨周推进；六组队员同步，保留经验与领取记录 |
| [51992991808](https://github.com/panliming666/dof100-rust/actions/runs/51992991808) | 八组原版真实登录存档、账号周期与挑战记账；四组公共材料容器，保留独立来源和实际显示槽 |
| [51993350663](https://github.com/panliming666/dof100-rust/actions/runs/51993350663) | 原生 MySQL 冒险队初始化事务及九条通知；真实 SQL 回滚、重新打开、旧快照/错归属拒绝、损坏记录不被重置 |
| [51994058300](https://github.com/panliming666/dof100-rust/actions/runs/51994058300) | 十三个原版城镇固定片段、动态 N1 频道时间、N86 角色字段；2941 条原版合并任务目录导出 |
| [51994648853](https://github.com/panliming666/dof100-rust/actions/runs/51994648853) | 87 组角色的任务可接列表、N21、有效完成列表；固定目录与原版完整一致 |
| [51995577331](https://github.com/panliming666/dof100-rust/actions/runs/51995577331) | 成功 C4 回执、N36、N23/N24 生产器与实际原版一致；93 组任务视图及压缩 N342 的完整解压内容，包含场景开关、分支收尾和阵营答案 |

随机属性和阵型独立生成后保存；已存在存档的显示逐字节对照，跨周期独立随机值按原版目录和范围验证，其余进度、领取记录和钱包字段逐项比较。读取概览不结算远征或自动发奖。压缩任务通知比较完整原版内容及 Rust 压缩后的解压内容。

上述 C4 仅验证回执、疲劳和落点生产器。Rust 实际 TCP 仍未发送成功 C4 的完整初始化序列，也未建立最终 Town 会话和 C143/C1715 补发；不将组件通过记录为整条进城通过。宿主可执行入口、完整初始化顺序、在线归属及复杂历史角色状态继续实现。客户端实机回归按本轮要求未在本地执行。
