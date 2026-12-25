# 原版3145普通 C46 数据准备

真实 C# run51772274579/job160052237480 158 PASS，直接捕获：
- N34 00630200000000010101006302000000（rank0 elapsed611 role1）；
- N35 len293 SHA256 47194E29DE5435FAD5B9809E22D55DD1868A632028D1FFBFD6E2CD4787BD8830，receipt clearXP1368，
  group0 free item27800×1/gold1038；group4 item400150177×1、gold placeholder0、paidCost4000；
- N37 Lv5 XP7972/SP120，N36 01009C00000000000000。
实际 C46 重放零帧；真实顺序 N34,N37,N35,N561,N36,N1337，无ACK46。
因此这里仅准备N34/N35/N36，不是完整可发送响应，也不实现N37重复编码。

C# Packets.cs95d9ca89 L12713–12798，GameServer.cs L5854/L5955–6035：
ClearReward ordinary solo 首组2 tuple(gold,free item1)，group4 两tuple(0,0及paid item1)，
其余空；原 source 293B 固定布局（only this branch）。XP来自已保存clear receipt，
rank/duration来自同一run，free/paid/金币来自真实同一冻结live round，非按样例抽取或生成，
source preLv5 gold850..1150；paid未知/特殊/缺乏真实候选资格拒绝。
N36用真实limit减剩余疲劳，不在清图重复扣除。输入仅描述性明确真实观察，不能当作
权限/实际提交凭据或角色状态；prepared bytes 不会被发送。测试包含真实完整N35 raw对照、
N34/N36真实字节、既有N37 decoder 实测SP及明确标注的合成变化测试。无任何发奖/登录/
网络行为，不修改存储或阶段玩法。
