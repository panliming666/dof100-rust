# 原版普通职业9教程 C42 退出：实际空请求 / ACK 准备体

仅对已捕获普通教程10001返回的实际 request/ACK 形状做准备。无实际完成标记、EXP/物品/疲劳、城镇/在线/角色修改、权限、发送。不凭请求或 public facts 证明已提交，可信 host 实际权威另验。

- current C# full56 commit345f269c `GameServer.cs` blob6b604b0d86baf13cfe3c87acf36f9ae4d06bd096 L6177–6341 主case42不读取body，先CurrentPlayer和场景检查、各特殊副本结算/保存条件、真实返回路径与刷新，然后class1/op42 body [1]。失败20形状源已知但本切片没有真实捕获，**不实现失败encoder**。原handler可能接收非空未解释body，wire decoder只bounded保留；本次已证的准备成功仅实际空请求。
- 实际独立合成 MySQL [51716557836](https://github.com/panliming666/dof100/actions/runs/51716557836) job159872911429 NativeJob9TutorialOracle，完整gzip CRC/ISIZE验证，2596B SHA dc13ff3db7bbbeb3504a3d7809ca657d67a91621ee23edaf5ca9eaef6634dc57，74 real assertions。唯一 command42 原始request空、beforePhase Dungeon/current map61013、job9 dungeon10001 role1，实际已完成教程，返回 Town38/0/1677/222/5；EXP1248/Lv2/fatigue156、gold0及背包任务在该次保持；class1/op42原始完整body `01`。两项 N23/N24只记录13/16B长度，body=null，不复制/推测或在本切片新增。
- Rust closed preparation 只接受同一明确有效 roleID、job9/dungeon10001、实际前后教程已完成/成功返回观察、已证位置及方向、空request；未知/其他路径/非空/未实际确认拒。源端通用 C42 的特殊副本/提前退出/选择和整个返回序列仍不支持。
