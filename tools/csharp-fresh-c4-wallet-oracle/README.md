# Original fd72 fresh C4 prefix oracle

Fixed source: fd72e69992bcdf9cf46257469944832420df8a28, .NET 10.

This standalone project executes only original CreateAccount/CreateCharacter, HTTP Login, 585/8/C4/637. It exports all 117 C4 frames and the three world saves, with a read-only MEMORY observer for the first missing-wallet marker. It executes no protection edit or C19 command and needs no new Rust protection module. The synthetic archive/account/name and prerequisite calls are the same prefix as the immutable Source755a fixture; the original full file is retained.

CI command:

```text
dotnet run --project tools/csharp-fresh-c4-wallet-oracle/Oracle.csproj -p:CSharpSourceRoot=<fixed FreshRoot> -- <private source.json>
```

Required environment: SOURCE_COMMIT=fd72e69992bcdf9cf46257469944832420df8a28, CN100_MYSQL_CONNECTION (loopback127.0.0.1:33360; dedicated schema dnf100_fresh_c4_wallet_source_<digits>; user cn100_audit_<12hex>), CN100_SYNTHETIC_LOGIN_SECRET (fresh32hex), CN100_BAG_PROTECTION_MAC (fresh12hex). The historical MAC variable name preserves the existing prefix input contract. All secrets/fixtures/logs remain private; print only the fixed PASS/FAIL and bounded stage markers.

The source writes login-proof.json beside source.json. Native exact is --test fresh_c4_wallet actual_fd72_fresh_c4_missing_wallet, with its documented RUST_FRESH_C4_WALLET_* variables and CSHARP_FRESH_C4_WALLET_JSON. Original source schema and Rust schema are separate. A frozen already-built original assembly can be supplied with -p:CSharpReferenceAssembly=<FreshRoot.dll> to avoid rebuilding FreshRoot; the caller must verify its fixed producer pin and SHA256.
