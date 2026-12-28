using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class NativeJourneyGraveInteropOracle
{
    private const string SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private static JsonElement Json(string connection,string query)
    {
        using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand(query,db);
        return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);
    }
    private static long Revision(string connection)
    {
        using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",db);
        return Convert.ToInt64(cmd.ExecuteScalar());
    }
    private static (long Revision,string Raw) Auction(string connection)
    {
        using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT revision,payload FROM cn100_documents WHERE document_key='auction-mailbox'",db);
        using var reader=cmd.ExecuteReader();if(!reader.Read())throw new InvalidDataException("Source actual auction/Journey document");
        return (reader.GetInt64(0),reader.GetString(1));
    }
    private static void SeedExistingDebt(string connection,int id,string owner)
    {
        // Test-only retained debt, matching the original GraveDue shape.
        // No active Grave dungeon or Journey reward action is performed.
        var old=Auction(connection);var doc=JsonNode.Parse(old.Raw)!.AsObject();
        var festival=doc["Festivals"]![owner]!.AsObject();var book=festival["Grave"]!.AsObject();
        int week=(int)typeof(GameServer).GetMethod("GraveWeek",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,null)!;
        book["Week"]=week;
        book["Due"]!.AsObject()[id.ToString()]=new JsonObject{["Amount"]=25,["Jar"]=490020889};
        using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("UPDATE cn100_documents SET revision=revision+1,payload=@payload WHERE document_key='auction-mailbox' AND revision=@rev",db);
        cmd.Parameters.AddWithValue("@payload",doc.ToJsonString());cmd.Parameters.AddWithValue("@rev",old.Revision);
        if(cmd.ExecuteNonQuery()!=1)throw new InvalidDataException("Source retained debt fixture CAS");
    }
    private static JsonElement Document(string raw)=>JsonSerializer.Deserialize<JsonElement>(raw);
    private static async Task<byte[][]> Frames(MemoryStream stream)
    {
        stream.Position=0;var frames=new List<byte[]>();
        while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
        return frames.ToArray();
    }
    internal static async Task Run(string outputFile)
    {
        var options=new MySqlConnectionStringBuilder(Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION"));
        if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||!Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$")||string.IsNullOrEmpty(options.Password))throw new InvalidOperationException("Dedicated source fixture required");
        if(Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=SourceCommit)throw new InvalidOperationException("Wrong CSharp revision");
        var rustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";if(!Regex.IsMatch(rustCommit,"^[0-9a-f]{40}$"))throw new InvalidOperationException("Wrong Rust revision");
        var output=Path.GetFullPath(outputFile);Directory.CreateDirectory(Path.GetDirectoryName(output)!);
        var directory=Path.Combine(Path.GetDirectoryName(output)!,"journey-grave-source");
        var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"journey-grave-source-log"));
        var config=new AppConfig();CharStore.InitializeMySql(config);
        string sql=options.ConnectionString;
        var store=new CharStore(config,log,directory);
        if(store.Counts()!=(0,0)||!store.CreateAccount("preview_account",FixtureCredentials.LoginSecret))throw new InvalidOperationException("Source fixture seed");
        var role=store.CreateCharacter("preview_account","MailJourney",0,0,0)!;
        var root=JsonNode.Parse(role.StateJson)!.AsObject();
        root["level"]=100;root["grow_type"]=0x11;root["tutorial_finished"]=true;
        root["exp"]=CharStore.TotalExpForLevel(100);root["skills"]=JsonSerializer.SerializeToNode(SkillBranches.Initial(0x11,100,0));
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        role=(CharRow)(commit.Invoke(store,[role,root.ToJsonString(),100])??throw new InvalidDataException("Source legal role"));
        var game=new GameServer(config,store,log,new AuthPending());
        var configuration=game.Activities.Read();
        var settings=game.Activities.Update(configuration.Revision,true,configuration.Events.Select(entry=>entry with{Enabled=entry.Id==389}).ToArray());
        if(!ActivityControl.VisibleEventIds(settings).Contains((ushort)389))throw new InvalidDataException("Original master-open configuration");
        var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
        async Task<byte[][]> Select(GameServer host,CharStore rows)
        {
            using var wire=new MemoryStream();
            var session=new GameSession{Authed=true,Account=role.AccountId,Roster=rows.ListCharacters(role.AccountId),Phase="Roster",Stream=wire,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            try{
                await (Task)dispatch.Invoke(host,[wire,session,"journey-grave-c4",(ushort)4,BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(r=>r.Id==role.Id)))])!;
                if(session.Phase!="Town"||session.Selected?.Id!=role.Id||session.JourneyShown==null)throw new InvalidDataException("Original active C4 actual selection");
                return await Frames(wire);
            }finally{session.Stream=null;unregister.Invoke(host,[session]);}
        }
        await Select(game,store);
        var active=Auction(sql);var originalJourney=Document(active.Raw).GetProperty("Festivals").GetProperty(role.AccountId).GetProperty("Journey");
        if(originalJourney.GetProperty("Version").GetInt64()<=0)throw new InvalidDataException("Original existing Journey book");
        SeedExistingDebt(sql,role.Id,role.AccountId);
        var before=Auction(sql);var beforeWorld=Json(sql,"SELECT globals_json FROM cn100_world WHERE singleton=1");var beforeRevision=Revision(sql);
        var beforeRow=Json(sql,$"SELECT snapshot_json FROM cn100_characters WHERE character_id={role.Id}");
        var account=Json(sql,"SELECT snapshot_json FROM cn100_accounts WHERE account_id='preview_account'");
        // Reopen the real persisted store; the source C4 Grave recovery must
        // now deliver independently without resetting the existing Journey.
        var reopened=new CharStore(config,log,directory);var restarted=new GameServer(config,reopened,log,new AuthPending());
        if(!ActivityControl.VisibleEventIds(restarted.Activities.Read()).Contains((ushort)389))throw new InvalidDataException("Original active settings persisted");
        var frames=await Select(restarted,reopened);var after=Auction(sql);var payload=Document(after.Raw);var festival=payload.GetProperty("Festivals").GetProperty(role.AccountId);
        if(after.Revision!=before.Revision+1||festival.GetProperty("Journey").GetRawText()!=originalJourney.GetRawText()||
           festival.GetProperty("Grave").GetProperty("Due").TryGetProperty(role.Id.ToString(),out _))throw new InvalidDataException("Source independent Grave delivery and Journey preservation");
        var mail=payload.GetProperty("Mails").EnumerateArray().Single(m=>m.GetProperty("Sender").GetString()=="希莫娜"&&m.GetProperty("Title").GetString()=="冥灵之塔");
        if(mail.GetProperty("ToCharId").GetInt32()!=role.Id||mail.GetProperty("Items").GetArrayLength()!=2)throw new InvalidDataException("Source exact retained debt mail");
        var now=mail.GetProperty("CreatedAt").GetInt64();
        var afterRow=Json(sql,$"SELECT snapshot_json FROM cn100_characters WHERE character_id={role.Id}");
        File.WriteAllText(output,JsonSerializer.Serialize(new{SourceCommit,RustCommit=rustCommit,Account=account,Settings=settings,Now=now,BeforeRole=beforeRow,AfterRole=afterRow,BeforeGlobals=beforeWorld,AfterGlobals=Json(sql,"SELECT globals_json FROM cn100_world WHERE singleton=1"),BeforeRevision=beforeRevision,AfterRevision=Revision(sql),BeforeDocuments=new[]{new{Key="auction-mailbox",before.Revision,before.Raw,Payload=Document(before.Raw)}},AfterDocuments=new[]{new{Key="auction-mailbox",after.Revision,after.Raw,Payload=payload}},Frames=frames}));
        Console.WriteLine("CSHARP_JOURNEY_GRAVE_INTEROP_PASS source-active-c4=actual restarted-c4=actual due-mail=actual unchanged-Journey=actual");
    }
}
