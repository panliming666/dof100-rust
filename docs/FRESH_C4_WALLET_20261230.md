# Fresh-account C4 missing zero-wallet SaveFile parity

The independent production fix is `67ce44738fdb41dfebac6cd2cd463435cc9d199c` (two files only). It does not depend on the new protection edit module or its routes.

Original fd72 creates the account and its starter character through `CreateAccount` and `CreateCharacter`. Physical AccountCera is empty after creation and C8. First ordinary C4 changes it to `{owner:0}` during the original SaveFile sequence. The three world saves and all role/account/document state remain the same; no currency is granted.

Source: GameServer.cs:2276 `NoteAdventureLogin`, CharStore.Adventure.cs:106/160 `SaveAdventureData`, CharStore.cs:165 `PrepareMissingAccountCera`. `SaveAdventureData` applies `WithAccountChallenges` then SaveFile; challenge refresh and Arad initialization have their own later saves. A MEMORY observer records only revision plus wallet/login/challenge/Arad presence, and a send observer records the physical snapshots before N1763 and N707. It never edits business state.

The new world no-Cera-delta primitive rejects a foreign owner, character Cera changes and any input AccountCera map change. It reuses the existing inner transaction with ReconcileMissingWallets. `attempted=false` retains the original early zero-write return. The generic world-save primitive is unchanged. Selection's `world_save` callers are only adventure login, challenge roster, capsule-emotion57 account state, and Arad initialization; none consumes or rewards Cera.

Independent exact: `--test fresh_c4_wallet actual_fd72_fresh_c4_missing_wallet -- --ignored --exact --nocapture --test-threads=1`.

It imports no new protection business code. It uses only the existing native host, SQL/store APIs and observed-Arad entropy helper. Real HTTP plus 585/8/C4/637 verifies all 117 original C4 frames, full role raw strings/accounts/documents/world, and the three world revisions/presence records. The original channel notification's full five-byte live Unix varint is validated within three seconds; other uncompressed fields are exact. Compressed frames validate complete headers and every inflated byte, including input consumption/bounds. This preserves the original source fixture without truncating or rewriting it.

Extra native transaction checks retain one zero-write attempt under a rejecting UPDATE trigger, three rejected owner/Cera/map changes, and a rolled-back injected world failure. These are native primitive invariants, separate from the three original source saves.

`tools/local-parity/fresh-c4-wallet.ps1` defaults to Plan, verifies the full immutable Source file and private login-proof SHA256, and owns one temporary loopback schema/user. It executes the single independent exact test. It does not build or rerun Source.

Frozen original Source755a fixture SHA256: `1d2060c97b3be42add37330a7a2e7d6934ad779c83c521c89459112477356f12`.
Private login proof SHA256: `8a9277958735e841f61905176f51a60342461764814a46fb33b6008699b92324`.
The full original file, including its later protection cases, stays intact. This regression consumes only its initial C4 prefix and the corresponding world-save witnesses. The 15 protection edits are validated separately and are not prerequisites for this independent production fix.
