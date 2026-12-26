# 独立有限域文本检索

依据已接受 C# `997f24698a39d48e2255490689b611549309528e` 中纯文本排名辅助函数（源链接回归 21/21，Linux .NET 10.0.405），本工具仅输入合成字符串和正 i32 数字。没有目录、界面、业务、权限、网络或其他调用方。它不替代任何共享索引或界面代码。

排名 0/1：编号精确/前缀；2/3/4：名称精确/前缀/全词包含；5/6：至少两个 ASCII 字母的首字母前缀/内含。保留名称原宽度，不执行名称 NFKC。查询在明确子域内 trim + NFKC 对应转换，长度按 UTF-16 1–60。支持 ASCII、全角 ASCII、统一汉字 U+4E00–U+9FFF、该回归使用的 U+1F600 及明确 White_Space 字符。另支持17个已证标点：U+00B7、U+2014、U+2026、U+3001、U+3002、U+3008–U+3011、U+3014、U+3015。此处没有通用 Unicode 规范化或 .NET OrdinalIgnoreCase 的跨平台承诺；任何其余字符明确返回 UnsupportedQuery/UnsupportedName。非正 ID 返回 InvalidId。标点和空白可略过，数字、未收录汉字、该表情及非标点符号为首拼断点；英文仅首字母及 lower-to-upper 分段。

## 生成 GB2312 一级字数值事实

从 crate 目录运行 `python3 tools/generate_gb2312_initials.py > data/gb2312_initials.txt`。开发时 Python 标准库 gb2312 / gbk 对 B0A1–D7F9 逐码严格解码一致，3755 个唯一统一汉字、23 组。生成器仅使用标准字码范围与首码边界，不使用游戏资源。数据文件 SHA-256 2a1991ba28e30a780edfdd072fa967aef5ee51f4d7c52b34a5f3693208e87c2d；规范串为源编码顺序 u16LE 字符编号 + u8 ASCII 首字母，SHA-256 b05cbbc027c05f3f775254b455c56e96fd6e7bee92afa2018daf0ebb5ca7d6ae，FNV-1a64 d9e4ad26c4268292。Rust 测试复核数量、每组数量、唯一性及 FNV。没有直接执行完整 .NET CP936 映射逐字对照；因此只断言标准库双解码一致和上述 21 个既有合成例，非全 Unicode/Windows/真实界面保证。

有限标点的独立实测：原公开 C# helper `5bb84ac3a17036cd396391989b2e1f053150fb27` 在 Linux .NET SDK 10.0.404 的[合成对照](https://github.com/panliming666/dof100-rust/actions/runs/51935304420/job/160573368179)中，13个码点的 FormKC 恒等、标点分类、OrdinalIgnoreCase、首拼/名称排名及3个符号负控共120项通过。该轮仅扩展上述13个字符，不承诺其他 Unicode 或跨平台等价。

后续[四字符合成对照](https://github.com/panliming666/dof100-rust/actions/runs/51943305619/job/160598576288)使用同一公开原 helper 及 Linux .NET SDK 10.0.404，44项断言全部通过：U+2014、U+3014、U+3015 的 FormKC 保持原值，U+2026 仅在查询规范化时展开为三个 ASCII 点。候选名称的原始省略号保留，不与三个点等同；20/21个查询省略号的规范化长度分别为60/63 UTF-16 单元。仍仅支持明确已证域。
