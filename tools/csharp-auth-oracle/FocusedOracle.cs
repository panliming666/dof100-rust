using System.Security.Cryptography;
using System.Text.Json;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

// A focused run changes only fixture setup and which original oracle families
// execute. Each family retains its complete dispatcher, SQL and packet trace.
// It never calls the TCP/archive town-history runner or reads an old artifact.
internal static class NativeFocusedOracle
{
    private const string SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";

    internal static async Task Run(string profile,string outputPath)
    {
        if(profile=="resume"){await NativeTownResumeFocusedOracle.Run(outputPath);return;}
        if(profile is not("selection" or "combat" or "cards" or "ordinary-loot" or "gate19" or "gate19-extended" or "gate32" or "district-power"))
            throw new ArgumentException("Focused profile must be selection, combat, cards, ordinary-loot, gate19, gate19-extended, gate32 or district-power.");
        string? rustCommit=Environment.GetEnvironmentVariable("FOCUSED_RUST_COMMIT");
        if(rustCommit!=null&&!Regex.IsMatch(rustCommit,"^[0-9a-f]{40}$"))
            throw new InvalidOperationException("Focused Rust commit must be an exact lowercase Git SHA.");
        string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")
            ??throw new InvalidOperationException("Isolated source database required.");
        var options=new MySqlConnectionStringBuilder(connection);
        if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||
            string.IsNullOrEmpty(options.Password)||
            !Regex.IsMatch(options.Database,"^dnf100_(auth|game)_source_[0-9]+$"))
            throw new InvalidOperationException("Expected dedicated local focused source fixture.");
        options.Database=options.Database.Replace("dnf100_auth_source_","dnf100_game_source_",StringComparison.Ordinal);
        string preview=Environment.GetEnvironmentVariable("CSHARP_GAME_PREVIEW_DATABASE")??"";
        if(!Regex.IsMatch(preview,"^dnf100_game_preview_[0-9]+$")||preview==options.Database)
            throw new InvalidOperationException("Independent focused source/preview fixtures required.");
        connection=options.ConnectionString;
        Environment.SetEnvironmentVariable("CN100_MYSQL_CONNECTION",connection);

        string output=Path.GetFullPath(outputPath);
        string directory=Path.GetDirectoryName(output)!;
        Directory.CreateDirectory(directory);
        string metadataPath=Path.Combine(directory,Path.GetFileNameWithoutExtension(output)+"-metadata.json");
        var cfg=new AppConfig();
        CharStore.InitializeMySql(cfg);
        var log=new FileLog(Path.Combine(directory,"focused-"+profile+"-log"));
        var store=new CharStore(cfg,log,Path.Combine(directory,"focused-"+profile+"-world"));
        if(store.Counts()!=(0,0)||!store.CreateAccount("tcp_account",FixtureCredentials.LoginSecret))
            throw new InvalidOperationException("Focused source schema must be empty and accept original account creation.");
        JsonElement initial;
        using(var db=new MySqlConnection(connection)){
            db.Open();
            using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_accounts WHERE account_id='tcp_account'",db);
            initial=JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);
        }
        // The original CharStore supplies the entire baseline row. Individual
        // source oracles then construct their own isolated legacy variants.
        var prototype=store.CreateCharacter("tcp_account","联网角色",9,0,CharStore.NormalizeCareer(9,1))
            ??throw new InvalidOperationException("Original focused prototype creation rejected.");
        var game=new Dictionary<string,object>{["InitialAccount"]=initial};
        var metadata=new Dictionary<string,object>();
        var components=new List<string>();
        void Add(string key,object value){game.Add(key,value);components.Add(key);}

        switch(profile){
            case "selection":
                metadata.Add("StoryHunt",NativeStoryHuntMetadata.Read());
                Add("SelectionSwitch",NativeSelectionSwitchOracle.Read(connection,log,directory,prototype));
                Add("SelectionMutations",await NativeSelectionMutationsOracle.Read(connection,log,directory,prototype));
                Add("SelectionFragments",NativeSelectionFragmentsOracle.Read(connection,log,directory,prototype));
                Add("SelectionPackets",await NativeSelectionPacketsOracle.Read(connection,log,directory,prototype));
                Add("SelectionWarm",await NativeSelectionWarmOracle.Read(connection,log,directory,prototype));
                Add("DailySession",await NativeDailySessionOracle.Read(connection,log,directory,prototype));
                Add("SelectionTransport",await NativeSelectionTransportOracle.Read(connection,log,directory,prototype));
                Add("SelectionFailures",await NativeSelectionFailuresOracle.Read(connection,log,directory,prototype));
                Add("SelectionFixedShape",NativeSelectionFixedShapeOracle.Read(connection,log,directory,prototype));
                Add("SelectionStoryHunt",NativeSelectionStoryHuntOracle.Read(connection,log,directory,prototype));
                Add("SelectionAccepted",NativeSelectionAcceptedOracle.Read(connection,log,directory,prototype));
                Add("SelectionSync",NativeSelectionSyncOracle.Read(connection,log,directory,prototype));
                Add("SelectionAllowance",NativeSelectionAllowanceOracle.Read(connection,log,directory,prototype));
                break;
            case "combat":
                var combat=NativeOrdinaryThreeCombatOracle.Metadata();
                Add("OrdinaryThreeCombat",combat);
                Add("OrdinaryThreeCombatFlow",await NativeOrdinaryThreeCombatOracle.Read(connection,log,directory,prototype));
                Add("OrdinaryThreePickup",await NativeOrdinaryThreePickupOracle.Read(connection,log,directory,prototype));
                Add("OrdinaryThreeNetwork",await NativeOrdinaryThreeNetworkOracle.Read(connection,log,directory,prototype));
                Add("OrdinaryThreeSelectedBoundaries",await NativeOrdinaryThreeNetworkOracle.ReadSelectedBoundaries(connection,log,directory,prototype));
                Add("OrdinaryThreePickupSelectedBoundaries",await NativeOrdinaryThreeNetworkOracle.ReadPickupSelectedBoundaries(connection,log,directory,prototype));
                Add("OrdinaryThreePublishFailures",await NativeOrdinaryThreeNetworkOracle.ReadPublishFailures(connection,log,directory,prototype));
                Add("OrdinaryThreeReceipt",await NativeOrdinaryThreeReceiptOracle.Read(connection,log,directory,prototype));
                Add("OrdinaryThreeNetworkFailures",await NativeOrdinaryThreeNetworkOracle.ReadFailures(connection,log,directory,prototype));
                Add("OrdinaryThreePickupNetworkFailures",await NativeOrdinaryThreeNetworkOracle.ReadPickupFailures(connection,log,directory,prototype));
                Add("OrdinaryThreePickupLoadFailures",await NativeOrdinaryThreeNetworkOracle.ReadPickupLoadFailures(connection,log,directory,prototype));
                Add("OrdinaryThreeNetworkGuards",await NativeOrdinaryThreeNetworkOracle.ReadGuards(connection,log,directory,prototype));
                break;
            case "gate19":
                Add("OrdinaryThreeCardNetwork",await NativeOrdinaryThreeCardNetworkOracle.ReadGate19Bases(connection,log,directory,prototype));
                break;
            case "gate19-extended":
                Add("OrdinaryThreeCardNetwork",await NativeOrdinaryThreeCardNetworkOracle.ReadGate19ExtendedBases(connection,log,directory,prototype));
                break;
            case "gate32":
                Add("OrdinaryThreeCardNetwork",await NativeOrdinaryThreeCardNetworkOracle.ReadGate32Bases(connection,log,directory,prototype));
                break;
            case "district-power":
                Add("OrdinaryThreeCardNetwork",await NativeOrdinaryThreeCardNetworkOracle.ReadDistrictPowerBases(connection,log,directory,prototype));
                break;
            case "ordinary-loot":
                // Only the source oracle families needed by the dungeon-owned
                // loot catalog and registered base-route host verification.
                Add("OrdinaryThreeCombat",NativeOrdinaryThreeCombatOracle.Metadata());
                Add("OrdinaryThreeCombatFlow",await NativeOrdinaryThreeCombatOracle.Read(connection,log,directory,prototype));
                Add("OrdinaryThreeNetworkFailures",await NativeOrdinaryThreeNetworkOracle.ReadFailures(connection,log,directory,prototype));
                Add("OrdinaryThreeCardNetwork",await NativeOrdinaryThreeCardNetworkOracle.ReadRegisteredDungeonBases(connection,log,directory,prototype));
                break;
            case "cards":
                var settlement=await NativeOrdinaryThreeSettlementOracle.Read(connection,log,directory,prototype);
                Add("OrdinaryThreeSettlementFlow",settlement);
                Add("OrdinaryThreeCardUi",await NativeOrdinaryThreeSettlementOracle.ReadUi(connection,log,directory,prototype));
                Add("OrdinaryThreeCardClaim",await NativeOrdinaryThreeCardClaimOracle.Read(connection,log,directory,prototype));
                Add("OrdinaryThreeCardFlow",await NativeOrdinaryThreeCardFlowOracle.Read(connection,log,directory,prototype));
                Add("OrdinaryThreeCardCycle",await NativeOrdinaryThreeCardCycleOracle.Read(connection,log,directory,prototype));
                Add("OrdinaryThreeCardSelection",await NativeOrdinaryThreeCardSelectionOracle.Read(connection,log,directory,prototype));
                Add("OrdinaryThreeCardNetwork",await NativeOrdinaryThreeCardNetworkOracle.Read(connection,log,directory,prototype));
                Add("OrdinaryThreeSettlementPublishFailures",await NativeOrdinaryThreeSettlementPublishOracle.Read(connection,log,directory,prototype));
                Add("JourneyCardHandoff",await NativeJourneyCardHandoffOracle.Read(connection,log,directory,prototype));
                break;
        }

        // Only a successfully finished set of original reads is labelled
        // complete. Bind the exact sidecar bytes without repeating its payload
        // in every per-target parse of source.json. Only the selected tests'
        // required sidecar fields are emitted; component evidence stays whole.
        byte[] metadataBytes=JsonSerializer.SerializeToUtf8Bytes(metadata);
        string metadataSha256=Convert.ToHexString(SHA256.HashData(metadataBytes)).ToLowerInvariant();
        var focused=new{Schema=1,Profile=profile,SourceCommit,RustCommit=rustCommit,Complete=true,Components=components,MetadataKeys=metadata.Keys.ToArray(),MetadataFile=Path.GetFileName(metadataPath),MetadataSha256=metadataSha256};
        File.WriteAllBytes(metadataPath,metadataBytes);
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Focused=focused,Game=game}));
        Console.WriteLine($"CSHARP_FOCUSED_{profile.ToUpperInvariant()}_SOURCE_PASS components={components.Count} source={SourceCommit} complete=true");
        Console.WriteLine($"CSHARP_FOCUSED_SOURCE_COMPLETE profile={profile} source={SourceCommit} components={components.Count} metadata={metadata.Count} original-oracles=true archive-history=false");
    }
}
