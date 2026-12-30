# Wisdom entered-run host candidate — fd72

Fixed C# dev: fd72e69992bcdf9cf46257469944832420df8a28.
The already merged #413/#419 component/entry base stays unchanged.
New actual game calls cover C16/C37/C45/C39/C46/C42. Ordinary-channel
C36 now reaches 78/0 without adding it to resumable public towns. C16
keeps original level, quest, solo, difficulty, fatigue and material checks.

Evidence:

- Actual original room IO9 proves Initialized after successful1774,
  PendingRoom before29, and RoomLoad clearing after the required room write.
- Normal level96 Source fixtures retain matching header/state level/EXP.
  Per-packet observers read actual SQL, Selected, runtime and HUD caches.
- C39 Source metadata exhaustively checks103 non-pillar actors/four boss
  maps, both difficulties: no matching collection/hunt objectives,
  StoryDropRoom=false, compiled ModCoins=null. Actual SQL separates N38,
  direct XP, FindCharacter/N37, confirmed death, independent wear and clear.
  A second exact compares the original full common dispatch suffix.
- C46 has three saves: pieces+receipt, account clear record, role quest.
  Source N1140 failure leaves revision+1, Published=false. Later IO6
  leaves revision+3, Published=true. Original SQL triggers prove caught
  piece failure/retry, throwing account record save, caught quest save
  continuing to results, and each repeated C46 outcome.
- Direct42 never substitutes46. Its original nine packets are
  23/24/2086/1734/561/342/21/2/ACK42; old tutorial N345 is absent.
  All source packet bodies, per-packet/final physical rows/raw StateJson,
  world revision and documents are compared. N342 compares the complete
  inflated bitmap across encoders. N34's two elapsed fields are checked
  against the actual original wall-clock input interval; other bytes exact.
- Actual TCP2 follows auth/C4/1715/35/36/paid16/37/45/37/all source room
  enemies39/early pillar rejection/one carrying38+clear31/silent repeat.
  Family0 explicitly settles46 (+1 fragment), repeats with zero writes,
  then42; family1 directly42 has no fragments or revision change.
  Entry consumes18 stones/8 fatigue. Entire boss29 bodies match original
  raw templates. Production trusted RNG remains independent: this is not
  a full C4 frame or bit-identical random reward/Arad/room-selection proof.

Follow-up evidence on this integration candidate:

- Equipped-pet settlement growth and the independent guild-clear save have
  since been implemented and verified. Their exact Source, SQL, TCP and
  failure coverage is recorded in
  [pet clear](WISDOM_PET_CLEAR_FD72_20261230.md) and
  [guild clear](WISDOM_GUILD_CLEAR_FD72_20261230.md). The original factory
  cases above remain evidence for their original no-pet/no-guild inputs.
- The C43 paid-ground receipt, mythology-copy metadata, literal-CAS,
  retry and publication-prefix stages now have their own Source/SQL/TCP
  evidence in [pickup](WISDOM_PICKUP_FD72_20261230.md). System randomness
  stays independent; the pool, assets and packet/archive agreement are
  verified without claiming identical random sequences.

Remaining production work and validation boundaries:

- Nonfactory activity/service hooks and additional combinations retain
  their own validation requirements; the pet/guild suites do not establish
  arbitrary combinations of every activity and service.
- Death/revival, retry UI/cards, early returns, cross-owner retirement,
  disconnect/reentry, positive fixed pools and pet/guild/activity combinations
  need their own actual source/network cases. No full-Wisdom-play claim.

Reproduction: tools/local-parity/wisdom-source.ps1 defaults Plan. Use Execute,
normal isolated33360 MysqlBin/AdminDefaultsFile/CSharpReferenceAssembly,
and own TargetDirectory. Modes with Native:

- HostFlow FullDispatch: full C39 SQL.
- RoomPublication: original IO9.
- Settlement: source2 and C46/C42 SQL4.
- SettlementPublication: original C46 IO7.
- SettlementFaults: original SQL faults3 / Native retry6.
- Tcp: actual host2 with independent RNG.

Immutable local original DLL:
local-env/private-unique-runs/20261229155714293-f9ac32e2/dotnet-artifacts/bin/FreshRoot/debug/FreshRoot.dll
SHA256 fd27c3c166af4068ee899009ab6e31ba0c367eacc70bfc1cdc70fa79e881e806.
No source Random.Shared override, manufactured eligibility, or manually set run.

Successful private fixtures under local-env/private-wisdom-runs:

| Suite | Directory | Source JSON SHA256 |
| --- | --- | --- |
| host TCP2 | 20261229222449175-00d6a46e | 3ea425cf6f44072b967c7b8113bb8b0cccd5d8af2f2bd5f41c8498dc3f09c0fe |
| clear/exit SQL4 | 20261229221842666-afbfea74 | f6feb899a8343511bfe6774f43027b08c0c560126e3a65bdc1648ef957c426ce |
| clear IO7 | 20261229220949152-9877b131 | af3a4a2e7251d55c6e61ffe0a01158b16ff303dc329e7516bdb22692177ee6d9 |
| SQL fault/retry6 | 20261229220927810-379f8ddc | eb0b6f36990bff172f6ec3c4081137f84cdc7732e032409c0061fb5caf9f1485 |
| full C39 SQL | 20261229212557384-f2975e64 | a86f2b24223254e42595623241357767d00d75326afebfae673dd6d5acfca297 |

Every listed summary: passed/resources-cleaned=true. Affected strict Clippy
passed locally after host wiring; new RoomRuntime field all-test compilation
already passed. Source lock and target-wisdom-host are currently free.

Dedicated Actions: .github/workflows/rust-native-wisdom-host-fd72.yml,
script tools/csharp-wisdom-pillar-oracle/ci-host.sh (bash -n passed).
Fixed fd72/.NET10/Rust1.88/MySQL digest, actual metadata bytecmp, all-test
compile, affected strict lint, fresh original source evidence, independent
native schema per exact. Public output is static PASS/error category;
private fixture/logs and owned container are cleaned on exit.
