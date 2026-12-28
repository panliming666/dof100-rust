# O028 增量：静态普通目录现有 manifest 离线校验

此工具只校验现有 `apps/native-host/resources/native-entry/manifest.json` 里八个明确的普通静态目录，
源固定为用户仓库 `panliming666/dof100` / `dev` /
`68d38fbd5e2a26e6cbef6a500325a27299ddac1f`，不生成目录、资源或新 manifest。
它不是发行包生成器，不对完整发行版、资源来源真实性、运行兼容或部署给出通过结论。

```sh
python3 tools/check-catalog-manifest.py apps/native-host/resources/native-entry
```

要求 Python 3.11+ 标准库及支持 O_NOFOLLOW 和目录描述符的 POSIX 平台。
只允许调用者明确选定的本地目录，逐层拒绝符号链接、父目录逃逸，
只打开固定 manifest 和八个固定普通文件（不使用 manifest 提供的路径进行文件查找），
拒绝缺失、重复键、未知格式/字段、源版本不一致、异常大小、变化中的文件。
仅按块计算文件 SHA256，不解码或输出资源内容，不读取其余资产、网络协议捕获、数据库或凭据；
不扫描、联网、写文件或改变运行配置。manifest 最多1 MiB，单资源最多32 MiB。

范围：tp_catalog、challenge_catalog、numeric_catalog、quest_catalog、quest_progress_catalog、
journey_catalog、craft_display、medal_rune_catalog。结果仅返回已核范围与摘要匹配分类；
任何一项不一致返回非零（其余损坏/不支持也非零）。摘要是与现有声明的校验，
manifest 本身没有外部签名，因此 `integrityAuthenticated=false`。
范围未覆盖完整 manifest，`completeManifestVerified=false`。

**现有基准存在实际差异**：基于 dev `3768e238893e6c5ab9ad69f0c75f5943d8a9276f` 的八项声明，
六项摘要一致，craft_display 与 medal_rune_catalog 不一致。保留原声明和文件，未进行替换或“修正”摘要，
需独立追溯这两个目录的来源和变更，不计 O028 完整验收。
本专项运行合成正常/损坏小文件测试，并验证真实现有基准检查确实以非零拒绝该漂移，
不把已知漂移当作功能或发行数据通过。

专项测试：`python3 -m unittest discover -s tools -p test_check_catalog_manifest.py -v`。
