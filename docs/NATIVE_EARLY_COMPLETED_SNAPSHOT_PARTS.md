# 原版早期C34后的任务快照数据准备

C# actual run51766762222/job160034460412 共158 PASS，原始字段：
- 3145完成：ACK34 01490C0084060000000000；前面7×N14、N37、N19；随后N561空4、
  N342 compression1/60B，解压30004、flag3145=1、SHA256
  F2B1ACD5536E2E3C988ED755B9005D83152C4B8ACB270EA7CD1148F26CAD1F79；N21 Lv6完整[4873]原字节09000000081510061806208926；再N1337。
- 4873完成：ACK34 010913006A020000000000，前面N14wallet/N37；N561空4，
  N342 compression1/65B，解压30004、flags3145及4873=1、SHA256
  28FD2943A299F19D3640EBC794361FDFB838FE5D6EB3187DBF182E68E8C1B435；N21 Lv6完整[3146]原字节0900000008151006180620CA18；再N1337。

实际 raw zlib 两份仅在既有 Hope raw projection 对完整有效列表和scope核验后、全30004
字节逐一相等才使用；计算对应raw Adler32 6c9e00a7/cec500a8 与真实 zlib尾一致。
原 C# QuestCatalog.Available 还依赖完整活动、派系、目录、书籍及角色条件；不能从角色等级/
raw任务列表单独推出，因此必须显式独立完整有效Available观察，严格只匹配这两个实际源例。
完整快照必须同一scope Lv6 job9/grow0/教程完成、raw/effective接受空，
raw/effective完成精确匹配，两组预期有效列表之一。未知/额外/跨scope不默认。

仅独立准备有序 N561,N342,N21（原compression flag），不生成ACK34，不宣称真实C34事务
或其余N14/N37/N19/N1337已经实现，不实际请求、网络、角色权限、存档、奖励或通用压缩。
后续必须由真实已提交普通hand-in和独立目录权威调用。
