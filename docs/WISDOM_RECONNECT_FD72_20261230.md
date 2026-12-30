# 智慧死亡实例的真实断线、重新登录与付费重入

本增量基于正池组合 `91b3e4eca86b79c5d6734a907d015829329907e7`。固定 Source fd72，原 DLL SHA256 `fd27c3c166af4068ee899009ab6e31ba0c367eacc70bfc1cdc70fa79e881e806`。没有修改生产入场、复活、奖励或支付规则。

## 真实原网络入口

`WisdomReconnect.cs` 启动原 `AuthHttpHost` 与 `GameServer.RunAsync(TcpListener,ct)`，所有命令通过实际 TCP 原帧进入 `HandleAsync`，包含原前置 hooks、派发、后置及 finally。没有反射调用 UnregisterOnline，没有替旧连接补 C7/C3，也没有手设死亡、房间或付费运行标志。反射只用于夹具的原 SaveRosterRow/CommitCharacterState 和只读观察原 `_online` 会话。

原创建/存档接口准备已完成真实门任务的96级旧档：54石、2复活币，并由真实 CommitCharacterState 放入固定池3033×23。三次连接每次均实际 HTTP 登录、585/8/1、C4/1715、过门、支付18石、加载37。

1. 首连接支付、死亡，直接 Dispose TCP。等原 `IsOnline` 真实解除该 ID 后重新登录；死亡期间断线不退石、不花币。
2. 第二连接 C4 是新的普通城镇会话：死亡与 PaidRevivalEntry 均默认；城镇41拒绝。再次付费入场、死亡、41扣币复活后直接断线，等在线 ID 实际移除。
3. 第三连接重新 HTTP/游戏登录，城镇41再次拒绝且不扣第二枚币；第三次真实支付18石入场，再直接42回城，不补碎片。

原版最终54石全部消费，2币只消费1，固定池23保持；未支付复活的死亡实例与已支付复活的旧实例都不续传到新连接。

## Native 验收和只读观察

`wisdom_reconnect_tcp` 同样启动实际 `AuthHttpServer` 和游戏 TCP，使用原源命令正文，真实 Shutdown(Both)/Drop 两次。新增 `NativeGameServer::is_online` 只读取现有在线字典；通过 Weak<Services> 观察，既不持有新权威，也不延长服务生命周期，不改变登录/选角/拒绝/清理顺序。测试据此等待旧连接实际解除在线，而非固定睡眠或允许双登录。

逐条40/41比较原 Source实际网络返回的全部 class/opcode/压缩位/正文及完整物理角色原串；保存次数按原SQL revision delta比较。每次请求均验证物理不含3033、固定池23；每次断线验证角色与world revision不变。3次入场、2次真实断线、1次复活扣币全部通过。没有将初次 Arad随机完整UI或整个不同随机实例的World声明为逐字节相同；之前 life SQL强比仍由独立27/15/19及正池18专项保留。

本增量没有证明进程崩溃恢复旧副本、多人救援、C7代替断线、所有副本/活动通用复活或发送失败的实际TCP注入。

## 精确命令与 CI

`tools/local-parity/wisdom-source.ps1 -Execute -ReconnectFlow -Native`，沿原隔离33360/MySQL defaults/固定DLL参数；独立 target `local-env/target-wisdom-reconnect`。原Source绑定固定本地认证5052，游戏端口由 Loopback:0 分配；遇到已有服务占用时保留原端口错误，不替换或结束已有进程。

Source marker：`CSHARP_FD72_WISDOM_RECONNECT_PASS connections=3 actual-http=true actual-socket=true disconnects=2 paid-entries=3 coin-saves=1`。

Native exact：`cargo test --manifest-path apps/native-host/Cargo.toml --test wisdom_reconnect_tcp --locked --offline actual_fd72_wisdom_abrupt_disconnect_relogin_and_reentry -- --ignored --exact --nocapture`。环境沿已有 `RUST_WISDOM_DATABASE/RUST_WISDOM_SQL_USER/RUST_AUTH_TEST_PASSWORD/CSHARP_WISDOM_FLOW_JSON`，仅本轮随机双库/用户，日志和fixture维持private ACL。

专用 `.github/workflows/rust-native-wisdom-reconnect-fd72.yml` / `ci-reconnect.sh`，分支 `feat/prd-wisdom-reconnect-candidate-20261230`，固定 fd72/Rust1.88，受影响 fmt/全tests编译/strictClippy/真实Source及Native Socket测试；bash语法已检查。

## 已落盘证据

实跑业务 head `591471e635`，Source/Native均通过；完整 source.json：

`D:/dnf/rust-parity-audit/local-env/private-wisdom-runs/20261230012859070-a9a7a39f/source.json`

SHA256 `93fb98974951c6f09da052a829386365d3180d47a20beb69b263dcdbba7b7753`。summary passed、ResourcesCleaned=true。首次runner末尾沿用旧入口总标记属展示标签，已修为专属 WISDOM_RECONNECT_LOCAL_PASS；实际Source/Native静态marker均为本断线模式，原测试断言不变。

随后合并官方449/dev `38c3256d69eb8a4ea6a6a1b147d100dbb133290f` 成业务 head `3241e7d490b59a650f6b04cf09d32dcb92f0db69`，重新实际执行 Source原HTTP/三连接及Native同链，均通过；新固定证据 `20261230013351537-93ce81d1/source.json`，SHA256 `f66ddb93432b6cdd432442729c5c9120628944847dc0bf1cb4da7000ac9ec116`，passed/ResourcesCleaned=true。受影响 strictClippy 和全tests编译均另检查；日志保持私有。精确workflow通过的声明仍由主控实际Actions结果补齐。
