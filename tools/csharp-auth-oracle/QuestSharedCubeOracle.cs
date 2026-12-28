using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class NativeQuestSharedCubeOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private const string SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
    private static long Revision(string connection){
        using var db=new MySqlConnection(connection);db.Open();
        using var cmd=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",db);return Convert.ToInt64(cmd.ExecuteScalar());
    }
    private static JsonElement ReadJson(string connection,string query){
        using var db=new MySqlConnection(connection);db.Open();
        using var cmd=new MySqlCommand(query,db);return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);
    }
    private static JsonElement[] Rows(string connection){
        using var db=new MySqlConnection(connection);db.Open();
        using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters ORDER BY slot_value,character_id",db);
        using var reader=cmd.ExecuteReader();var rows=new List<JsonElement>();
        while(reader.Read())rows.Add(JsonSerializer.Deserialize<JsonElement>(reader.GetString(0)));
        return rows.ToArray();
    }
    private static void Sql(string connection,string query){
        using var db=new MySqlConnection(connection);db.Open();
        using var cmd=new MySqlCommand(query,db);cmd.ExecuteNonQuery();
    }
    private static JsonElement Pool(JsonElement globals)=>globals.GetProperty("AccountFixedMaterials").GetProperty("quest_account");
    private static long Cube(JsonElement globals)=>Pool(globals).GetProperty("Counts")[4].GetInt64();
    private static long PoolRevision(JsonElement globals)=>Pool(globals).GetProperty("Revision").GetInt64();
    internal static async Task Run(string outputFile){
        var options=new MySqlConnectionStringBuilder(Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION"));
        if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||
            !Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$")||string.IsNullOrEmpty(options.Password))
            throw new InvalidOperationException("Dedicated shared cube C34 fixture required");
        if(Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=SourceCommit)throw new InvalidOperationException("Source commit mismatch");
        string rustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
        if(!Regex.IsMatch(rustCommit,"^[0-9a-f]{40}$"))throw new InvalidOperationException("Rust commit mismatch");
        if(CharStore.FixedCubeSlot(3037)!=367 || CharStore.CategoryRange(3037)!=(367,367))
            throw new InvalidDataException("Original fixed colorless cube placement");
        string output=Path.GetFullPath(outputFile);Directory.CreateDirectory(Path.GetDirectoryName(output)!);
        var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"quest-shared-source-log"));
        var config=new AppConfig();CharStore.InitializeMySql(config);
        var initial=new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"quest-shared-source"));
        if(initial.Counts()!=(0,0)||!initial.CreateAccount("quest_account",FixtureCredentials.LoginSecret))throw new InvalidOperationException("Source seed");
        _=initial.CreateCharacter("quest_account","QuestA",9,0,0)??throw new InvalidOperationException("Source A");
        _=initial.CreateCharacter("quest_account","QuestB",9,1,0)??throw new InvalidOperationException("Source B");
        var account=ReadJson(options.ConnectionString,"SELECT snapshot_json FROM cn100_accounts WHERE account_id='quest_account'");
        var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;
        var register=typeof(GameServer).GetMethod("RegisterOnline",Private)!;
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        var specs=new (string Name,ushort Quest,long Cube,int Variant,bool Success)[]{
            ("tcp-initial",3181,30,0,true),
            ("grant-empty",3181,0,0,true),
            ("grant-stack",3181,24,0,true),
            ("grant-limit",3181,int.MaxValue-30L,0,true),
            ("grant-overflow",3181,int.MaxValue-29L,0,false),
            ("grant-unready",3181,30,1,false),
            ("grant-wrong-phase",3181,30,2,false),
            ("grant-repeat",3181,30,3,false),
            ("spend-exact",3182,30,0,true),
            ("spend-surplus",3182,60,0,true),
            ("spend-missing-cube",3182,29,0,false),
            ("spend-zero",3182,0,0,false),
            ("spend-missing-token",3182,30,4,false),
            ("spend-locked-token",3182,30,5,false),
            ("spend-both-missing",3182,0,4,false),
            ("spend-taskbag-full",3182,30,6,false),
            ("spend-reward-stack",3182,30,7,true),
            ("spend-100-exact",3209,100,0,true),
            ("spend-100-surplus",3209,200,0,true),
            ("spend-100-short",3209,99,0,false),
            ("spend-100-full-gear",3209,100,8,false),
            ("spend-repeat",3209,100,3,false),
            ("world-fault-grant",3181,30,9,false),
            ("world-fault-spend",3182,30,9,false),
            ("stale-sibling-changed",3182,60,10,false),
            ("stale-same-balance-version",3182,60,11,false),
        };
        var cases=new List<object>();
        foreach(var spec in specs){
            var fixture=NativeGameOracle.PreviewStore(options.ConnectionString,log,Path.Combine(Path.GetDirectoryName(output)!,"quest-shared-preview"));
            string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var roles=fixture.Store.ListCharacters("quest_account");
            int actorId=roles.Single(r=>r.Slot==0).Id,siblingId=roles.Single(r=>r.Slot==1).Id;
            CharRow Save(CharRow row,JsonObject state,int level)=>(CharRow)(commit.Invoke(fixture.Store,[row,state.ToJsonString(),level])??throw new InvalidDataException("Fixture save failed "+spec.Name));
            CharRow SetCube(int id,long amount,bool other=false){
                var row=fixture.Store.FindCharacter(id)!;var state=JsonNode.Parse(row.StateJson)!.AsObject();
                var bag=CharStore.GetInventory(row).Where(x=>x.ItemId!=3037&&(!other||x.ItemId is not (3033 or 10100115))).Select(x=>new long[]{x.Slot,x.ItemId,x.Count}).ToList();
                if(amount>0)bag.Add([367,3037,amount]);
                if(other){bag.Add([363,3033,7]);bag.Add([369,10100115,3]);}
                state["inventory"]=JsonSerializer.SerializeToNode(bag.OrderBy(x=>x[0]));return Save(row,state,row.Level);
            }
            _=SetCube(actorId,spec.Cube,true);
            CharRow SeedRole(int id,ushort quest,int variant){
                var row=fixture.Store.FindCharacter(id)!;var root=JsonNode.Parse(row.StateJson)!.AsObject();
                int level=quest==3209?29:21;
                root["level"]=level;root["exp"]=CharStore.TotalExpForLevel(level);root["skills"]=JsonSerializer.SerializeToNode(SkillBranches.Initial(0,level,9));
                root["tutorial_finished"]=true;
                uint previous=quest switch{3181=>3180u,3182=>3181u,_=>3208u};
                root["accepted_quests"]=JsonSerializer.SerializeToNode(variant==3?Array.Empty<uint>():new uint[]{quest});
                root["completed_quests"]=JsonSerializer.SerializeToNode(variant==3?new uint[]{previous,quest}:new uint[]{previous});
                if(variant!=1)root["npc_quest_ready"]=JsonSerializer.SerializeToNode(new Dictionary<uint,bool>{{quest,true}});
                var bag=CharStore.GetInventory(row).Where(x=>x.Slot is >=363 and <=374).Select(x=>new long[]{x.Slot,x.ItemId,x.Count}).ToList();
                if(quest==3182&&variant!=4)bag.Add([177,10165043,variant==6?2:1]);
                if(variant==5)root["inventory_locks"]=JsonNode.Parse("{\"177\":true}");
                if(variant==6)foreach(int slot in Enumerable.Range(178,31))bag.Add([slot,10165043,2]);
                // Full bag must not merge into the target reward.
                if(variant==7)bag.Add([178,10165054,5]);
                if(variant==8)foreach(int slot in Enumerable.Range(9,32))bag.Add([slot,20002,1]);
                root["inventory"]=JsonSerializer.SerializeToNode(bag.OrderBy(x=>x[0]));
                return Save(row,root,level);
            }
            _=SeedRole(actorId,spec.Quest,spec.Variant);
            _=SeedRole(siblingId,3182,0);
            var selected=fixture.Store.FindCharacter(actorId)!;
            var selectedRows=Rows(sql);
            var selectedGlobals=ReadJson(sql,"SELECT globals_json FROM cn100_world");
            long selectedRevision=Revision(sql);
            long? selectedToken=selected.FixedMaterialRevision;
            using var stream=new MemoryStream();
            var s=new GameSession{Authed=true,Account=selected.AccountId,Selected=selected,Roster=fixture.Store.ListCharacters(selected.AccountId),Phase=spec.Variant==2?"Dungeon":"Town",Perks=SoloPerks.Legacy,GamePort=10019,Stream=stream};
            s.AcceptedQuests.AddRange(CharStore.GetAcceptedQuests(selected));
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());register.Invoke(game,[s]);
            if(spec.Variant is 10 or 11){_=SetCube(siblingId,spec.Cube+30);if(spec.Variant==11)_=SetCube(siblingId,spec.Cube);}
            var before=Rows(sql);var globals=ReadJson(sql,"SELECT globals_json FROM cn100_world");long rev=Revision(sql);
            if(spec.Variant==9)Sql(sql,"CREATE TRIGGER quest_shared_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='shared quest world save failed'");
            byte[] body=[34,0,(byte)spec.Quest,(byte)(spec.Quest>>8)];
            try{
                var args=new object?[core.GetParameters().Length];args[0]=stream;args[1]=s;args[2]="quest-shared-fixture";args[3]=(ushort)34;args[4]=body;await (Task)core.Invoke(game,args)!;
            }finally{if(spec.Variant==9)Sql(sql,"DROP TRIGGER quest_shared_fault");}
            stream.Position=0;var frames=new List<byte[]>();
            while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
            var ack=frames.SingleOrDefault(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==34)??throw new InvalidDataException("Source C34 missing "+spec.Name);
            if((ack[16]==1)!=spec.Success)throw new InvalidDataException($"Expected {spec.Success} but got {ack[16]}: {spec.Name}");
            var after=Rows(sql);var afterGlobals=ReadJson(sql,"SELECT globals_json FROM cn100_world");long afterRev=Revision(sql);
            long change=spec.Success?(spec.Quest switch{3181=>30L,3182=>-30L,_=>-100L}):0;
            if(Cube(afterGlobals)!=Cube(globals)+change||PoolRevision(afterGlobals)!=PoolRevision(globals)+(spec.Success?1:0)||afterRev!=rev+(spec.Success?1:0))
                throw new InvalidDataException("Source fixed/world atomicity "+spec.Name);
            foreach(var role in after){
                var root=JsonNode.Parse(role.GetProperty("StateJson").GetString()!)!.AsObject();
                if(root["inventory"] is JsonArray bag&&bag.Any(r=>r![0]!.GetValue<int>() is >=363 and <=374))
                    throw new InvalidDataException("Physical fixed row leaked "+spec.Name);
            }
            var logicalAfter=fixture.Store.ListCharacters("quest_account");
            foreach(var member in logicalAfter){
                if(CharStore.GetInventory(member).Where(x=>x.ItemId==3037).Sum(x=>x.Count)!=Cube(afterGlobals)||member.FixedMaterialRevision!=PoolRevision(afterGlobals))
                    throw new InvalidDataException("Sibling logical authority "+spec.Name);
            }
            cases.Add(new{spec.Name,spec.Quest,spec.Success,Fault=spec.Variant==9,Phase=s.Phase,Body=body,SelectedBefore=selected,SelectedBeforeToken=selectedToken,
                SelectedSnapshotRows=selectedRows,SelectedSnapshotGlobals=selectedGlobals,SelectedSnapshotRevision=selectedRevision,
                BeforeRows=before,AfterRows=after,BeforeRevision=rev,AfterRevision=afterRev,BeforeGlobals=globals,AfterGlobals=afterGlobals,
                SelectedAfter=s.Selected,LogicalAfterRows=logicalAfter,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Frames=frames});
        }
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit,RustCommit=rustCommit,Account=account,Cases=cases}));
        Console.WriteLine($"CSHARP_QUEST_SHARED_SOURCE_PASS cases={cases.Count} saves={specs.Count(s=>s.Success)} ids=3 sibling-view=true");
    }
}
