# 免费城镇恢复日界：原已用次数纯观察

根据 C# fc0bf97 的 `CharStore.DevilService.cs` blob
`847b950b4e502b2fecb22d3e03b934f5ffd7ea57` L29–31，原 `Today` 比较已经规范的日标识，旧日将返回的 `StaminaUsed` 设为 0，同日或未来日保留原记录。
既有 `NativeFreeTownRestDayBoundaryRegression` 的已核对只读断言为旧日 9 次、新日显示 0 且世界状态不变；本切片不执行该原回归中的其他路径。

Rust `observe_stamina_day_display` 只接收明确观察的同一原服务已记录日、当前日和原已用次数。复用既有 `FatigueDay` 的日界值与顺序，无新时钟或日期解析；只有已记录日较旧时返回展示 0，原记录不变。对未知日或次数、负数等未证输入严格拒绝，不主张对原异常记录行为完全等价。其余全部服务字段、资格与实际是否可使用均不在本范围。

独立测试 `cargo test -p dof100-domain --test native_devil_stamina_day_display --locked --offline`：
现有 UTC22 日界两侧、旧日 9 / 同日 9 / 未来日 9、已知零与最大非负次数、未知与负数拒绝。只验证纯数值，不含真实角色、权益、恢复、消费、写入、网络或消息。
