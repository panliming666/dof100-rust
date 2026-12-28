# O009：现有 C# MySQL 本地备份只读检查

原始 C# 冻结参考 `68d38fbd5e2a26e6cbef6a500325a27299ddac1f` 的
`FreshRoot/MySqlNativeBackup.cs` 定义实际生成的 ZIP：
唯一 `mysql/native100.json`，可附带 `state/solo-profile.dat`，
Format=1、Schema=1，包含 CreatedUtc/Revision/Globals/Accounts/Characters/Documents。
源 ZIP 有成员 CRC，但没有独立可信的 SHA 清单。

本工具只检查调用者明确指定的已有本地文件，不涉及 Rust 或 C# 当前运行数据：

```sh
python3 tools/inspect-backup.py /explicit/local/backup.zip
```

要求 Python 3.11+（标准库）及支持 O_NOFOLLOW/目录文件描述符的 POSIX 系统。
不改变 Rust Cargo/MSRV，不是 native-host 子命令。
逐层拒绝符号链接、父目录逃逸和非普通文件，不扫描目录、不访问网络、不解压到磁盘；
仅支持已知两个精确条目，拒绝重复、未知、损坏、未知版本、异常压缩；
检查 ZIP CRC、源记录索引/唯一性/归属、内嵌 JSON 结构与下一个角色编号。
使用保守本地检查限额：主条目64 MiB、附加档案1 MiB、ZIP总计66 MiB、解压倍率1000；
这些比源恢复允许的512 MiB更严格，大档案拒绝而非声称损坏，未来可单独设计流式检查。
不读取生产记录作测试。

成功仅返回 backend/format/schema、UTC创建时间、备份代次、账号/角色/业务文档数量、
附加档案存在性、ZIP CRC检查结果和整个被检查文件的 SHA256 指纹。
SHA256是本次观察到的指纹，不是原备份内的可信摘要；`integrityAuthenticated=false`，
不能证明来源、恶意篡改或可恢复性。附加档案只校验ZIP成员，不解码其私有内容。
错误使用固定原因码，不返回文件路径、记录、账号、密钥、密码或解析细节。
不恢复、不覆盖、不写数据库，不启动服务，未知格式不自动尝试其他解释。
专项测试：
```sh
python3 -m unittest discover -s tools -p test_inspect_backup.py -v
```
测试只生成临时合成源格式 ZIP（无真实账号、数据库或凭据），覆盖正常、空备份、
重复/不一致索引、损坏/截断/CRC、版本、未知成员/压缩、限额、路径及零写。
