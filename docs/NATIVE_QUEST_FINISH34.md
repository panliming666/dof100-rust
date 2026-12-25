# 原版普通 C34 任务交付请求及准备回执

不执行资格判断、接受/完成任务、奖励、角色/背包/技能修改、真实网络发包。现有 C31/C32 `QuestCommandRequest/Reply` 及 C33独立协议不重复。

- C# `GameServer.cs` case34: body≥4，任务号U16@2；仅len≥6读取U16 choice@4，否则 u16::MAX（len5尾字节未使用）；其他prefix/tail不解释。Rust frame-bound strict decode与原样转回，不猜统一任务号语法或语义权限。
- C# actual `GameServer.QuestRewards.cs` blob1da3cff4755d1e1ee5e2d3bffed0614d966e4b7d: `FinishRegularQuestAsync` 业务真正 `FinishQuestWithCapacity` 后，非expert-start、无pet evolution、growType未变化普通ACK body11 = 1 + quest U16 + 0 + result.Experience U32 + 三零。实际失败7 body3；未知commit不能变成失败/成功。Rust仅准备可信host已观察的明确已提交原receipt字段、匹配实际请求ID与effective choice，拒未知/未提交或特殊分支，public facts不证明真实commit。EXP字段不重新计算或发放。
- 实际 C# isolated MySQL full56 [51731867659](https://github.com/panliming666/dof100/actions/runs/51731867659) job159922549806，NativeFactionQuestionMySqlRegression actual C34 3868×3/3869×2 均记录 `quest-finish34 body=11`、实际 `exp=2841668`（fixture choice0，body首字节成功、已完成/掉接受并持久化），NativeLostLandDoctorMySqlRegression 13609 同样 body11、exp123365、choice0，实际重放失败7。**完整 raw ACK 未打印**：专项 golden 是依据同blob原builder和实际日志EXP字段独立组装，不宣称真实完整字节捕获；后续低级任务oracle可补原始完整body。日志另有16B settle-play34，与此普通C34不同，绝不合并猜字段。
