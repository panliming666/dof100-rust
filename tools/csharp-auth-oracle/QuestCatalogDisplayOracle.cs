using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

// Read-only ordinary quest display, no quest operation, reward, or activity is invoked.
internal static class NativeQuestCatalogDisplayOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private const string SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
    private static JsonElement Json(string connection,string sql)
    {
        using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand(sql,db);
        return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);
    }
    private static CharRow Physical(string connection,int id)=>Json(connection,$"SELECT snapshot_json FROM cn100_characters WHERE character_id={id}").Deserialize<CharRow>()!;
    private static long Revision(string connection)
    {
        using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",db);
        return Convert.ToInt64(cmd.ExecuteScalar());
    }
    private static JsonElement World(string connection)=>Json(connection,"SELECT globals_json FROM cn100_world WHERE singleton=1");
    private static object[] Documents(string connection)
    {
        using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",db);
        using var rd=cmd.ExecuteReader();var docs=new List<object>();while(rd.Read())docs.Add(new{Key=rd.GetString(0),Revision=rd.GetInt64(1),Raw=rd.GetString(2)});
        return docs.ToArray();
    }
    private static async Task<byte[][]> Frames(MemoryStream wire)
    {
        wire.Position=0;var frames=new List<byte[]>();while(wire.Position<wire.Length)frames.Add(await Wire.ReadServerFrameAsync(wire,CancellationToken.None));
        return frames.ToArray();
    }
    private static CharRow Profile(CharRow row,int level)
    {
        // Detached ordinary historical view, not an experience/skill command.
        var root=JsonNode.Parse(row.StateJson)!.AsObject();
        int grow=CharStore.GetGrowType(row);
        root["job"]=row.Job;root["level"]=level;root["grow_type"]=grow;
        root["exp"]=CharStore.TotalExpForLevel(level);root["skills"]=JsonSerializer.SerializeToNode(SkillBranches.Initial(checked((byte)grow),level,row.Job));
        root["tutorial_finished"]=true;
        root["accepted_quests"]=new JsonArray();
        root["completed_quests"]=new JsonArray(3145);
        return row with{Level=level,StateJson=root.ToJsonString()};
    }
    private static void RequireTaskLedger(CharRow before,CharRow after)
    {
        var a=JsonNode.Parse(before.StateJson)!.AsObject();var b=JsonNode.Parse(after.StateJson)!.AsObject();
        foreach(string key in new[]{"accepted_quests","completed_quests"})
            if(!JsonNode.DeepEquals(a[key],b[key]))throw new InvalidDataException("Read-only ordinary N21 task ledger changed "+key);
    }
    internal static async Task Run(string output)
    {
        var options=new MySqlConnectionStringBuilder(Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION"));
        if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||!Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$")||string.IsNullOrEmpty(options.Password))throw new InvalidOperationException("Dedicated ordinary quest display fixture");
        var rust=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
        if(Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=SourceCommit||!Regex.IsMatch(rust,"^[0-9a-f]{40}$"))throw new InvalidOperationException("Revision pin");
        output=Path.GetFullPath(output);var directory=Path.GetDirectoryName(output)!;Directory.CreateDirectory(directory);
        var config=new AppConfig();CharStore.InitializeMySql(config);var log=new FileLog(Path.Combine(directory,"quest-display-source-log"));
        var initial=new CharStore(config,log,Path.Combine(directory,"quest-display-source"));
        if(initial.Counts()!=(0,0)||!initial.CreateAccount("questview_account",FixtureCredentials.LoginSecret))throw new InvalidOperationException("Isolated current role fixture");
        var metadata=JsonSerializer.SerializeToElement(NativeQuestMetadata.Read());
        if(metadata.GetProperty("Rows").GetArrayLength()!=2941)throw new InvalidDataException("Original merged directory cardinality");
        var activity=new ActivityControl(Path.Combine(directory,"quest-display-activity-off"));
        ushort[] permanent=[414,462,482,2449];
        if(activity.Read().MasterEnabled||!activity.VisibleEventIds().SequenceEqual(permanent))throw new InvalidOperationException("Original master-off permanent raid display only");
        var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
        var daily=typeof(GameServer).GetMethod("RefreshDailyFatigueAsync",Private)!;
        var reconcile=typeof(GameServer).GetMethod("ReconcileTicketProjectionAsync",Private)!;
        var appearance=typeof(GameServer).GetMethod("CompleteInitialTownAppearanceAsync",Private)!;
        var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        var profiles=new List<object>();var displays=new List<object>();
        for(int job=0;job<16;job++)
        {
            // Each isolated fixture has one account and one ordinary test role.
            var fixture=NativeGameOracle.PreviewStore(options.ConnectionString,log,Path.Combine(directory,"quest-display-preview"));
            var store=fixture.Store;string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var row=store.CreateCharacter("questview_account","Offer"+job,job,0,CharStore.NormalizeCareer(job,0))??throw new InvalidDataException("Ordinary source character "+job);
            var physical=Physical(sql,row.Id);long rev=Revision(sql);var glob=World(sql);
            for(int level=2;level<=100;level++)
            {
                var view=Profile(row,level);var available=QuestCatalog.Available(view,activity);
                if(available.Contains(uint.MaxValue)||QuestCatalog.CanAccept(view,uint.MaxValue,activity))throw new InvalidDataException("Unknown task view must remain absent");
                var completed=QuestCatalog.EffectiveCompleted(view);
                profiles.Add(new{Job=job,Level=level,Row=view,Available=available,Body21=Packets.QuestList(level,available),Completed=completed});
            }
            if(Revision(sql)!=rev||Physical(sql,row.Id)!=physical||World(sql).GetRawText()!=glob.GetRawText())throw new InvalidDataException("Original detached catalog unexpectedly wrote state");
            // Use a valid ordinary role below max level and warm the existing
            // C4 once before observing its ordinary repeated task display.
            int displayLevel=Math.Min(95,20+job*5);
            var seed=Profile(row,displayLevel);
            row=(CharRow)(commit.Invoke(store,[row,seed.StateJson,displayLevel])??throw new InvalidDataException("Ordinary historical fixture setup"));
            async Task<byte[][]> Select()
            {
                var game=new GameServer(fixture.Config,store,log,new AuthPending());using var wire=new MemoryStream();
                if(game.Activities.Read().MasterEnabled||!game.Activities.VisibleEventIds().SequenceEqual(permanent))throw new InvalidOperationException("Original ordinary selection master-off only");
                var session=new GameSession{Authed=true,Account=row.AccountId,Roster=store.ListCharacters(row.AccountId),Phase="Roster",Stream=wire,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
                byte[] body=BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(r=>r.Id==row.Id)));
                try{
                    await (Task)daily.Invoke(game,[wire,session])!;await (Task)reconcile.Invoke(game,[wire,session,(ushort)4])!;
                    await (Task)dispatch.Invoke(game,[wire,session,"quest-display-own-c4",(ushort)4,body])!;await (Task)appearance.Invoke(game,[wire,session,(ushort)4,body])!;
                    var frames=await Frames(wire);if(session.Phase!="Town"||!frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1)||!frames.Any(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==21))throw new InvalidDataException("Original ordinary self N21 C4 "+job);
                    var last=frames.Last(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==21);
                    var exact=Packets.QuestList(session.Selected!.Level,QuestCatalog.Available(session.Selected,game.Activities));
                    if(!last.AsSpan(16).SequenceEqual(exact))throw new InvalidDataException("Original N21 display payload "+job);
                    return frames;
                }finally{session.Stream=null;unregister.Invoke(game,[session]);}
            }
            _=await Select();
            var before=Physical(sql,row.Id);var beforeWorld=World(sql);long beforeRev=Revision(sql);var docs=Documents(sql);
            var account=Json(sql,"SELECT snapshot_json FROM cn100_accounts WHERE account_id='questview_account'");
            long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            var second=await Select();var after=Physical(sql,row.Id);RequireTaskLedger(before,after);
            var expected=second.Last(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==21);
            var availableAfter=QuestCatalog.Available(after,activity);
            if(!expected.AsSpan(16).SequenceEqual(Packets.QuestList(after.Level,availableAfter)))throw new InvalidDataException("Original durable N21");
            displays.Add(new{Job=job,Level=displayLevel,Now=now,Account=account,BeforeRole=before,BeforeWorld=beforeWorld,BeforeRevision=beforeRev,BeforeDocuments=docs,AfterRole=after,Available=availableAfter,Frame21=expected});
        }
        if(profiles.Count!=1584||displays.Count!=16)throw new InvalidDataException("Incomplete ordinary display matrix");
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit,RustCommit=rust,Metadata=metadata,VisibleEvents=permanent,Profiles=profiles,Displays=displays}));
        Console.WriteLine("CSHARP_QUEST_CATALOG_DISPLAY_PASS rows=2941 profiles=1584 careers=16 actual-C4=16 no-task-write=true activity=off");
    }
}
