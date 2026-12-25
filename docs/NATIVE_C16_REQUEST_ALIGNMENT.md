# 原版 C16 入场付费请求布局对齐

真实 C# GameServer.cs C16 分支以 offset0 的 little-endian U32 读取副本ID，
offset4 读取难度；真实 job9 3145 oracle run51739917156/job159948199035
158 PASS 使用原 `[03 00 00 00, 21 zeros]` 25B，Town38/2 后实际入场副本3、
疲劳156→155、首图76121。现已有 wire `NativeStoryEntry16Request` 实现原 U32
布局，但历史 Rust NPQ2 synthetic 测试使用 `[16,0,3,0,0]` 并错误取offset2 U16。
这在原客户端会解释为196624。此前真 SQL 事务回归仅证明保存原子性，不证明匹配该输入。

修复只限定已验证的普通任务3145、难度0、原25B及20全零尾部；其它未知格式不扩张。
storage层闭合完整body谓词并非另写一般 wire parser，避免引入依赖和第二个可变语法。
跨层app测试使用既有 wire parser 后将同一原body交给持久化候选。NPQ2 持久payload、
版本、owner/role/day/gate、疲劳、CAS、房间authority原有契约不变。

保留 schema14/15 真实测试和restart，加入旧5B与25B padded、截断、错误U32/难度、
未知尾等拒绝以及实际 current role/material 未写断言，使用真正原版body完成已有事务。
不提供真实网络/认证/玩家权限。
