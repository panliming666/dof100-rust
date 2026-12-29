# 智慧显式结算的公会独立保存

固定源为 `fd72e69992bcdf9cf46257469944832420df8a28`。本候选继承已冻结的 Wisdom 付费入口、工厂活动配置及携宠结算链，在新独立树合并业务 dev `9e762db06b23cacb7b00325a48313b2b7b48faa0` 后开发；不把先前 host=false 组件记为宿主验收。

源入口为 `GameServer.Guild.cs:72 GuildClearAsync` 和 `CharStore.Guild.cs:194 GuildAction.Clear`。真实 C4、C16 付费、C37/C45、击杀普通敌人及一次携奖柱报告后，显式 C46 依次保留碎片保存/N1140、冒险记录保存、任务和宠物一次保存/通知、同一无奖励卡轮，再独立执行公会保存及 N488，之后才发布 N34/37/35/561/36 和原公共后置。直接 C42 仍只回城，不补该奖励。

新增 `guild::clear` 子模块复用唯一的公会默认值、周/月滚动、晋阶及扩展统计规则。它保留完整角色记录前置、未来日期拒绝、同一次入场 LastClear、防重复目标、推荐等级、10/15 贡献、经验上限、胜场 checked 加法和原晶体加法。原元数据已由实际 DLL 导出，Lv96 公会经验基数为958934，智慧 Lv96..100 推荐资格来自原函数，未使用任务 ready 标志替代副本资格。

公会 SaveFile 与已完成的前三次存储分离。世界 SQL BEFORE/AFTER UPDATE 两个真实故障均只回滚该公会阶段，反馈原“存档写入失败”后继续结算；已发布的结算重试保持零重复记账。N488 写失败则公会已提交，连接关闭，不再次向已释放的流发请求。没有合成 ACK，也没有把公会阶段并入任务/宠物事务。原保存比较中未变化的角色保持零角色 UPDATE。

验证记录：

- 正常 Source3：原 `GuildDo(Create)`；其中两组再原 `GuildDo(Goal)`，一组同时携自动成长宠物。所有资格、扣费和地图均经真实原派发。每组首次显式结算世界 revision 增4；贡献分别10、15、15；重复零保存。
- Native SQL9：三组 C46、重复 C46、C42，逐包完整原正文、每包 Selected/Runtime/SQL 及最终完整物理存档比较。证据 `20261229231743283-7e525fe2/source.json` SHA256 `747ba2a0ecb1c51e2144c3882e2d628d82c2dacdb1a247f227b5e8a9542f304f`。
- 真实 Host TCP3：同 socket C4→1715→城镇移动/78门→付费 C16→37/45→全部敌人→柱→46/重复→42。完整 N488、原公会所有字段和携宠通知比较。Source 原 LastClear 严格等于其原入场 ticks；Native LastClear 严格等于独立可信测试 clock 的入场 ticks，两者不混用。随机掉落仍使用各自真实随机，不宣称随机序列相同。证据 `20261229232117644-ffe4329e/source.json` SHA256 `51d00f118a7d39b916703175d49ff7627567a5436a0bcc4510c5b83eb3e82c9c`。
- 故障 Source3 / Native5：世界 BEFORE/AFTER 两种实际触发器及 N488 实际写失败；前两组再真实重复结算，逐包前缀与存档完整比较。证据 `20261229232424610-f4bbd251/source.json` SHA256 `c72ef19edc7af2438cdc1580d076e8db3661d7da0c65fc35fe28739f197d7d82`。
- 两个普通单元测试覆盖无公会零 roster 读取、旧名字完整记录拒绝、未来成员日期及旧入场凭据零保存。Rust1.88 affected lib/两个SQL/TCP测试 strict Clippy 实际通过，`ci-guild.sh` 已 `bash -n`。

本地命令使用 `tools/local-parity/wisdom-source.ps1 -Execute -Native -GuildFlow`，TCP 加 `-Tcp`，故障使用 `-GuildFaults`。默认仍为 Plan；必须显式传独立33360实例 defaults 路径、MySQL bin、固定原 DLL 和独立 target。Runner 只在私有目录记录原输入/日志，核固定源及 DLL SHA，使用共享 Source 锁，清理本轮随机双库及用户；上述全部 summary 的 `ResourcesCleaned=true`。

独立 Actions 为 `.github/workflows/rust-native-wisdom-guild-fd72.yml`，分支 `feat/prd-wisdom-rewards-fd72-20261230` / `feat/prd-wisdom-guild-candidate-20261230`，脚本 `tools/csharp-wisdom-pillar-oracle/ci-guild.sh`。固定 fd72、Rust1.88、.NET10、固定 MySQL镜像，fresh Source 元数据逐字节比较、Source3/3、Native9/TCP3/故障5及两条普通测试，原始日志私有，仅输出固定 PASS/错误类别；尚未由开发子 Agent 推送或运行该 Actions。

未完成范围仍为 C43 的全部真实拾取（包含35种神话装备原始随机词条）及其它未接活动/服务配置。该独立阶段不扩大 C16 资格、不排除已有合法公会或宠物，也不把三家族等同整个智慧副本全部完成。
