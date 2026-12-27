# R-225 / F-081: C1499 source dispatch correction

Pinned source: `68d38fbd5e2a26e6cbef6a500325a27299ddac1f`.

The PRD R-225 references the old empty-ranking switch arm in
`GameServer.cs:6766`. The actual dispatch does not reach that arm:
`DispatchCoreAsync` calls `TryGuildAsync` first; that calls
`TryExtendedGuildAsync` (`GameServer.GuildExtension.cs:71–146`).
All C1499 requests are intercepted there.

* Legitimate current Town owners, including non-members, accept four bytes,
  query and category each 0 or 1. Page zero is clamped to page one.
* The source returns current rankings for category 0 and settled previous
  scores for category 1. The latter is empty only when no prior scores exist.
* Rankings use descending score, then ascending guild ID; 20 entries per
  page; the previous category excludes zero scores. Historical scores come
  from stored LastRank (or the source month-roll of stored MonthScores),
  never from current live contributions.
* Malformed / non-current/non-Town requests reach Fail(34), except that a
  selected retired socket is denied by the earlier outer Fail(20) guard.
* Ranking queries are read-only, including the source month rollover
  projection. A failed transport does not save any rank or send a fallback.

The C1499 source candidate uses this actual entry. Do not count the stale
R-225 unreachable switch-arm wording as completed. The separate C1498
detail implementation uses the same read model and the source GuildFor
membership gate; F-081 can be accepted only after both entry points pass
their respective source and real TCP gates.
