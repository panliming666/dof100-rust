# 智慧复活币、正固定池与死亡期间请求组合

这是 `4c44ca11fcf1c46eed4c71eeb288e47624cdd39a` 后的独立测试增量，已合并官方 `c80850e3bcc3f520313b9453d3947e84123dd8f2`；没有修改生产 reader、writer、资格、CAS 或游戏路由。固定 fd72 原 DLL 与既有 life runner/隔离 SQL 合同相同。

原版 Source 经真实 CommitCharacterState 放入 canonical363/3033×23，并分别保留规范格币2与规范格2加旧格65币1。随后真实 C4/门/付费 C16/C37、死亡、复活、回城、再次付费入场，再 C7/C8/C4/1715。所有副本前置和消费沿原入口建立。

补充死亡期间原请求：重复 C37 不复活且末尾保留 N32 死亡通知；C45 同格请求仍 ACK，跨格请求 Fail20、不移动。没有擅自给所有死亡请求统一拒绝。

已实际通过：

- Source 两家族；Native SQL18 命令，原逻辑 Selected 完整原串、物理所有角色、world/文档与每个 life 包全比较。两例复活都只有一次保存；每例都会断言 Source raw fence 真实匹配、投影视图与原串一致、物理背包无3033、固定账余额23。
- 实际 TCP 两家族、4次付费入场、18条 life 请求；life包与原 Source 全比，Source/Natively重复加载的死亡 N32、死亡期间同格/异格 C45 全比。C7不回滚已付币，重选成功且全部 N13 容器正文与原版相同，物理余额/固定池仍保持。
- 受影响库及两个测试 strictClippy、实际测试编译、受影响 rustfmt、`git diff --check`、新 CI `bash -n`。

全部实跑的业务/测试 head `c022835a7d53a8c6fa08044d8493f772d69cbc85`。私有文件根 `D:/dnf/rust-parity-audit/local-env/private-wisdom-runs/`：

| 原 Source JSON / 对照 | 目录 | source.json SHA256 |
|---|---|---|
| Source2 / Native SQL18 | `20261230011613765-a39406c0` | `de31a1bf0db1a87182c01f3263a03153af1e81ffefb58dd55b526181d2418b76` |
| Source2 / Native TCP2 | `20261230011807386-9fcfbc79` | `3560cabf8a7b037a706fb7eb13dc30e5e6ac8d056968e49388317cbb984ae1cf` |

两目录 summary 均 passed、ResourcesCleaned=true；Source锁与独立 `target-wisdom-life-boundaries` 已空闲。复跑为 `wisdom-source.ps1 -Execute -LifeFlow -LifePositive -Native <原本地工具参数>`，TCP另加 `-Tcp`。原 `wisdom_life_sql`、`wisdom_life_tcp` exact名称不变，各模式具有独立固定 PASS marker。

专用 Actions `.github/workflows/rust-native-wisdom-life-positive-fd72.yml` / `ci-life-positive.sh`，分支 `feat/prd-wisdom-life-positive-candidate-20261230`，固定 fd72/Rust1.88，私有 Source与日志，只运行受影响检查与上述 Source2/SQL18/TCP2。原 life3/故障3/IO5 四模式保持独立，不因本测试增量移除或放宽旧断言。

这是同一连接的 C7/重选证明；实际 TCP 断开后的新连接及新服务器重启恢复仍另行开发，未将 C7 视为 TCP 断线。Source随机和 Native随机保持独立，未把整条 Source 输出作为后续 Native 输入回放。
