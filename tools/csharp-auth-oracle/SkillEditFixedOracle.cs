using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class NativeSkillEditFixedOracle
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
    private static byte[] Slot(byte from,byte to)=>[0,from,to,255,255,255,255,0];
    private static byte[] Command(ushort id,params byte[] keys)=>[1,(byte)id,(byte)(id>>8),(byte)keys.Length,..keys];
    internal static async Task Run(string outputFile){
        var options=new MySqlConnectionStringBuilder(Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION"));
        if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||
            !Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$")||string.IsNullOrEmpty(options.Password))
            throw new InvalidOperationException("Dedicated skill fixed fixture");
        if(Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=SourceCommit)throw new InvalidOperationException("Source commit mismatch");
        string rustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
        if(!Regex.IsMatch(rustCommit,"^[0-9a-f]{40}$"))throw new InvalidOperationException("Rust commit mismatch");
        string output=Path.GetFullPath(outputFile);Directory.CreateDirectory(Path.GetDirectoryName(output)!);
        var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"skill-fixed-source-log"));
        var config=new AppConfig();CharStore.InitializeMySql(config);
        var initial=new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"skill-fixed-source"));
        if(initial.Counts()!=(0,0)||!initial.CreateAccount("skill_fixed",FixtureCredentials.LoginSecret))throw new InvalidOperationException("Source seed");
        _=initial.CreateCharacter("skill_fixed","SkillA",0,0,0)??throw new InvalidOperationException("Source A");
        _=initial.CreateCharacter("skill_fixed","SkillB",0,1,0)??throw new InvalidOperationException("Source B");
        var account=ReadJson(options.ConnectionString,"SELECT snapshot_json FROM cn100_accounts WHERE account_id='skill_fixed'");
        var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;
        var register=typeof(GameServer).GetMethod("RegisterOnline",Private)!;
        var render=typeof(GameServer).GetMethod("SkillPacketFor",Private)!;
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        var specs=new (string Name,ushort Op,byte[] Body,long Cube,int Variant,bool Success,bool Write)[]{
            ("tcp-first",28,Slot(0,1),60,0,true,true),
            ("positive-same-slot",28,Slot(0,0),60,0,true,true),
            ("positive-empty-slots",28,Slot(98,99),60,0,true,false),
            ("positive-map",331,Command(5,1,4),60,0,true,true),
            ("positive-repeat-map",331,Command(5,1,4),60,4,true,false),
            ("positive-clear-map",331,[0],60,4,true,true),
            ("positive-clear-absent",331,[0],60,0,true,false),
            ("changed-balance-slot",28,Slot(0,1),60,1,false,false),
            ("changed-balance-map",331,Command(5,1,4),60,1,false,false),
            ("same-balance-slot",28,Slot(0,1),60,2,false,false),
            ("same-balance-map",331,Command(5,1,4),60,2,false,false),
            ("same-balance-same-slot",28,Slot(0,0),60,2,false,false),
            ("same-balance-empty-slots",28,Slot(98,99),60,2,true,false),
            ("same-balance-clear-absent",331,[0],60,2,true,false),
            ("same-balance-repeat-map",331,Command(5,1,4),60,5,true,false),
            ("zero-balance-stale-slot",28,Slot(0,1),0,2,false,false),
            ("zero-balance-stale-map",331,Command(5,1,4),0,2,false,false),
            ("zero-balance-stale-empty",28,Slot(98,99),0,2,true,false),
            ("zero-balance-stale-absent",331,[0],0,2,true,false),
            ("positive-slot-fault",28,Slot(0,1),60,3,false,false),
            ("positive-map-fault",331,Command(5,1,4),60,3,false,false),
        };
        var cases=new List<object>();
        foreach(var spec in specs){
            var fixture=NativeGameOracle.PreviewStore(options.ConnectionString,log,Path.Combine(Path.GetDirectoryName(output)!,"skill-fixed-preview"));
            string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var roles=fixture.Store.ListCharacters("skill_fixed");
            int actorId=roles.Single(r=>r.Slot==0).Id,siblingId=roles.Single(r=>r.Slot==1).Id;
            CharRow Save(CharRow row,JsonObject state)=>(CharRow)(commit.Invoke(fixture.Store,[row,state.ToJsonString(),row.Level])??throw new InvalidDataException("Fixture save failed "+spec.Name));
            CharRow SetCube(int id,long amount){
                var row=fixture.Store.FindCharacter(id)!;var state=JsonNode.Parse(row.StateJson)!.AsObject();
                var bag=CharStore.GetInventory(row).Where(x=>x.ItemId!=3037).Select(x=>new long[]{x.Slot,x.ItemId,x.Count}).ToList();
                if(amount>0)bag.Add([367,3037,amount]);
                state["inventory"]=JsonSerializer.SerializeToNode(bag.OrderBy(x=>x[0]));return Save(row,state);
            }
            _=SetCube(actorId,spec.Cube);
            if(spec.Variant is 4 or 5){
                var row=fixture.Store.FindCharacter(actorId)!;var state=JsonNode.Parse(row.StateJson)!.AsObject();
                state["skill_commands"]=JsonSerializer.SerializeToNode(new Dictionary<int,byte[]>{{5,[1,4]}});
                _=Save(row,state);
            }
            var selected=fixture.Store.FindCharacter(actorId)!;
            var selectedRows=Rows(sql);var selectedGlobals=ReadJson(sql,"SELECT globals_json FROM cn100_world");long selectedRevision=Revision(sql);
            using var stream=new MemoryStream();
            var session=new GameSession{Authed=true,Account=selected.AccountId,Selected=selected,Roster=fixture.Store.ListCharacters(selected.AccountId),Phase="Town",Perks=SoloPerks.Legacy,GamePort=10019,Stream=stream};
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());register.Invoke(game,[session]);
            if(spec.Variant is 1 or 2 or 5){_=SetCube(siblingId,spec.Cube+30);if(spec.Variant is 2 or 5)_=SetCube(siblingId,spec.Cube);}
            var before=Rows(sql);var globals=ReadJson(sql,"SELECT globals_json FROM cn100_world");long rev=Revision(sql);
            if(spec.Variant==3)Sql(sql,"CREATE TRIGGER skill_fixed_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='skill fixed save failed'");
            try{
                var args=new object?[core.GetParameters().Length];args[0]=stream;args[1]=session;args[2]="skill-fixed-fixture";args[3]=spec.Op;args[4]=spec.Body;await (Task)core.Invoke(game,args)!;
            }finally{if(spec.Variant==3)Sql(sql,"DROP TRIGGER skill_fixed_fault");}
            stream.Position=0;var ack=await Wire.ReadServerFrameAsync(stream,CancellationToken.None);
            if(stream.Position!=stream.Length||ack[0]!=1||BitConverter.ToUInt16(ack,1)!=spec.Op||(ack[16]==1)!=spec.Success)
                throw new InvalidDataException($"Source {spec.Name} expected {spec.Success}, got {ack[16]}");
            var after=Rows(sql);var afterGlobals=ReadJson(sql,"SELECT globals_json FROM cn100_world");long afterRev=Revision(sql);
            if(afterRev!=rev+(spec.Write?1:0))throw new InvalidDataException("Source save boundary "+spec.Name);
            var pool=globals.GetProperty("AccountFixedMaterials").GetProperty("skill_fixed");
            var afterPool=afterGlobals.GetProperty("AccountFixedMaterials").GetProperty("skill_fixed");
            if(!JsonNode.DeepEquals(JsonNode.Parse(pool.GetRawText()),JsonNode.Parse(afterPool.GetRawText())))
                throw new InvalidDataException("Skill edit changed fixed pool "+spec.Name);
            if(!spec.Write&&JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after))throw new InvalidDataException("Source no-write changed physical rows "+spec.Name);
            foreach(var role in after){
                var root=JsonNode.Parse(role.GetProperty("StateJson").GetString()!)!.AsObject();
                if(root["inventory"] is JsonArray bag&&bag.Any(r=>r![0]!.GetValue<int>() is >=363 and <=374))
                    throw new InvalidDataException("Physical fixed row leaked "+spec.Name);
            }
            var logicalAfter=fixture.Store.ListCharacters("skill_fixed");
            cases.Add(new{spec.Name,Opcode=spec.Op,spec.Body,spec.Success,spec.Write,Fault=spec.Variant==3,SelectedBefore=selected,SelectedBeforeToken=selected.FixedMaterialRevision,
                SelectedSnapshotRows=selectedRows,SelectedSnapshotGlobals=selectedGlobals,SelectedSnapshotRevision=selectedRevision,BeforeRows=before,AfterRows=after,
                BeforeGlobals=globals,AfterGlobals=afterGlobals,BeforeRevision=rev,AfterRevision=afterRev,SelectedAfter=session.Selected,LogicalAfterRows=logicalAfter,
                AfterToken=session.Selected!.FixedMaterialRevision,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Frame=ack,Panel19=(byte[])render.Invoke(game,[session])!});
        }
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit,RustCommit=rustCommit,Account=account,Cases=cases}));
        Console.WriteLine($"CSHARP_SKILL_EDIT_FIXED_PASS cases={cases.Count} saves={specs.Count(x=>x.Write)} no-write={specs.Count(x=>!x.Write)}");
    }
}
