# 实际首次 C31 完整五消息准备

原 C# actual run51766762222/job160034460412，158 PASS：
ACK31 01490C0100000000 (class1,未压缩)、N345 20零、N561 01000000490C01000000、
N342 class0 compression=1 body55（原捕获字节）、N21 class0 未压缩
0900000008151002180220C918，Lv2完整 AvailableIds=[3145]。
活跃3145重放仅ACK31；提前4873、已完成重接等分支不等同，不在此扩张。

N342实际解压30004B/flags[]/SHA256
916C214DDBAA48F23D3C0708133B8DBB33E8869D3A2F72FDD0D9B2ABA6D8D25F。
真实 zlib原字节尾03B700A6，与完整空表header30000+0 flags计算的Adler32一致。
只在完整独立 effective-empty/faction-empty scope 经已存在
prepare_raw_completion342 而且 raw30004全字节严格相等时返回这一原实际55B。
不是通用压缩器，不处理任意其它完成表或未知条件。

初次实际 SQL C31 后原 typed outcome 与 preparation 独立。
新增 repo-bound continuation，不可凭任意请求/旧receipt构造；
再次锁读真实 current role+world+account+doc+entry+stage，任何变化拒绝。
独立 host 必须实际观察完整 original Available list、完成表、角色等级2、同一 scope
（包含宿主选择代数；该代数不由SQL虚构，不是认证），缺失拒绝。角色等级或 raw
accepted ledger 本身不证明有效列表，也不把此固定列表当其它角色/活动配置的默认。
schema13/14 fixture tests 的 availability 来自上述明确原 C# 场景，使用合成 host
scope，不代表真实用户或全局任务目录已实现。保留旧部分准备 API、活跃 replay ACK-only，
不发布任何消息，不新增登录/权限/DB schema 或依赖锁。
