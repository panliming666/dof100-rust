# 四件全职业光环 c1 专项

默认 Plan：`pwsh -NoProfile -File tools/local-parity/aurora-rules.ps1`。

使用显式 `-Execute -MysqlBin <MySQL8 bin> -AdminDefaultsFile <本机管理员defaults>` 才执行。固定 c1 源、Rust1.88离线依赖、并行2、自有 `target-aurora-rules`。Source 源码编译经过共享 `freshroot-c1-build.lock`；Source352与 Native SQL/TCP 由主控统一运行。

固定两个 exact 和 PASS 标记、384 条资格、16职业352请求160保存均写在脚本中。编译成功及两个普通纯测试通过分别记录，不替代实际请求验收。

继承 runner 的显式端口33360/实例UUID、仅本次实际创建 schema/user 清理、私有日志ACL与不输出夹具/凭据边界，详情见 [handoff](../../docs/AURORA_C1_HANDOFF.md)。
