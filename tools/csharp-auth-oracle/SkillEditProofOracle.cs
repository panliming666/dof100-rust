using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class NativeSkillEditProofOracle
{
    private sealed class FailingAckStream:MemoryStream
    {
        internal Action<byte[]>? BeforeWrite;
        internal int Attempts;
        public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default)
        {
            Attempts++;BeforeWrite!(buffer.ToArray());
            return ValueTask.FromException(new IOException("fixture ACK write failure"));
        }
        public override Task WriteAsync(byte[] buffer,int offset,int count,CancellationToken token)
        {
            Attempts++;BeforeWrite!(buffer.AsSpan(offset,count).ToArray());
            return Task.FromException(new IOException("fixture ACK write failure"));
        }
    }
    private const BindingFlags Private = BindingFlags.Instance | BindingFlags.NonPublic;
    private const string SourceCommit = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
    private static long Revision(string connection)
    {
        using var db = new MySqlConnection(connection); db.Open();
        using var cmd = new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1", db);
        return Convert.ToInt64(cmd.ExecuteScalar());
    }
    private static JsonElement ReadJson(string connection, string query)
    {
        using var db = new MySqlConnection(connection); db.Open();
        using var cmd = new MySqlCommand(query, db);
        return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);
    }
    private static void Sql(string connection, string query)
    {
        using var db = new MySqlConnection(connection); db.Open();
        using var cmd = new MySqlCommand(query, db); cmd.ExecuteNonQuery();
    }
    private static byte[] Slot(byte from, byte to, byte tree=0) => [tree, from, to,255,255,255,255,0];
    private static byte[] Command(ushort id, params byte[] keys) => [(byte)1,(byte)id,(byte)(id>>8),(byte)keys.Length,..keys];

    internal static async Task Run(string outputFile)
    {
        var options = new MySqlConnectionStringBuilder(Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION"));
        if (options.Server!="127.0.0.1" || options.Port!=33360 || options.UserID!="cn100_audit" ||
            !Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$") || string.IsNullOrEmpty(options.Password))
            throw new InvalidOperationException("Dedicated skill edit source fixture required");
        if (Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=SourceCommit)
            throw new InvalidOperationException("Wrong CSharp revision");
        var rustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
        if(!Regex.IsMatch(rustCommit,"^[0-9a-f]{40}$"))throw new InvalidOperationException("Wrong Rust revision");
        var output=Path.GetFullPath(outputFile);
        Directory.CreateDirectory(Path.GetDirectoryName(output)!);
        var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"skill-edit-proof-source-log"));
        var config=new AppConfig(); CharStore.InitializeMySql(config);
        var initial = new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"skill-edit-proof-source"));
        if(initial.Counts()!=(0,0)||!initial.CreateAccount("skill_account",FixtureCredentials.LoginSecret))throw new InvalidOperationException("Source fixture seed");
        var seed=initial.CreateCharacter("skill_account","SkillEdit",0,0,0)!;
        var account=ReadJson(options.ConnectionString,"SELECT snapshot_json FROM cn100_accounts WHERE account_id='skill_account'");
        var cases=new List<object>();
        var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;
        var register=typeof(GameServer).GetMethod("RegisterOnline",Private)!;
        var render=typeof(GameServer).GetMethod("SkillPacketFor",Private)!;
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
        var definitions = new (string Name,ushort Op,byte[] Body,string Phase,int Variant,bool Fault)[] {
            ("swap",28,Slot(0,1),"Town",0,false),
            ("move-to-empty",28,Slot(0,99),"Town",0,false),
            ("reverse-empty",28,Slot(99,0),"Town",0,false),
            ("remove-shortcut",28,Slot(0,255),"Town",0,false),
            ("remove-list-same",28,Slot(102,255,255),"Town",0,false),
            ("same-slot",28,Slot(0,0,1),"Dungeon",0,false),
            ("empty-slots",28,Slot(98,99),"Town",0,false),
            ("extended",28,[..Slot(0,1),1,2,3,4],"Town",0,false),
            ("invalid-short",28,[0,1],"Town",0,false),
            ("invalid-tail",28,[0,0,1,0,255,255,255,0],"Town",0,false),
            ("invalid-tree",28,Slot(0,1,3),"Town",0,false),
            ("invalid-src",28,Slot(255,1),"Town",0,false),
            ("full-list",28,Slot(0,255),"Town",1,false),
            ("duplicate-legacy-slots",28,Slot(0,1),"Town",2,false),
            ("legacy-no-skills",28,Slot(0,1),"Town",3,false),
            ("slot-no-selection",28,Slot(0,1),"Town",4,false),
            ("slot-fault",28,Slot(0,1),"Town",0,true),
            ("save-map",331,[2,5,0,2,1,4,174,0,1,8],"Town",0,false),
            ("replace-map",331,Command(46,1,4),"Town",5,false),
            ("repeat-map",331,Command(5,1,4),"Town",5,false),
            ("clear-map",331,[0],"Town",5,false),
            ("clear-absent",331,[0],"Town",0,false),
            ("unknown-zero-length",331,[1,255,255,0],"Town",0,false),
            ("refunded-known",331,Command(86,12,6),"Dungeon",0,false),
            ("unknown",331,Command(65535,1,4),"Town",0,false),
            ("duplicate",331,[2,5,0,0,5,0,2,1,4],"Town",0,false),
            ("bad-final",331,Command(5,1,3),"Town",0,false),
            ("bad-middle",331,Command(5,7,4),"Town",0,false),
            ("bad-single",331,Command(5,5),"Town",0,false),
            ("trailing",331,[..Command(5,1,4),0],"Town",0,false),
            ("truncated",331,[1,5,0,2,1],"Town",0,false),
            ("empty",331,[],"Town",0,false),
            ("wrong-phase",331,Command(5,1,4),"DungeonSelect",0,false),
            ("command-no-selection",331,[0],"Town",4,false),
            ("command-fault",331,Command(5,1,4),"Town",0,true),
            ("slot-nine",28,[..Slot(0,1),9],"DungeonSelect",0,false),
            ("slot-ten",28,[..Slot(0,1),9,10],"Town",0,false),
            ("slot-eleven",28,[..Slot(0,1),9,10,11],"Town",0,false),
            ("slot-thirteen",28,[..Slot(0,1),9,10,11,12,13],"Town",0,false),
            ("slot-255-tree",28,Slot(0,1,255),"Town",0,false),
            ("id-zero",331,Command(0),"Town",0,false),
            ("too-many-keys",331,Command(5,1,2,3,4,5,8),"Town",0,false),
            ("max-keys",331,Command(5,1,2,3,12,8),"Town",0,false),
            ("save-map-after-swap",331,[2,5,0,2,1,4,174,0,1,8],"Town",6,false),
        };
        string? swapState=null;
        foreach(bool sendFault in new[]{false,true})
        foreach (var spec in definitions)
        {
            var fixture=NativeGameOracle.PreviewStore(options.ConnectionString,log,Path.Combine(Path.GetDirectoryName(output)!,"skill-edit-proof-preview"));
            string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var row=fixture.Store.FindCharacter(seed.Id)!;
            var state=JsonNode.Parse(row.StateJson)!.AsObject();
            switch(spec.Variant)
            {
                case 1:
                    var full=new JsonArray(new JsonArray(5,1,0));
                    for(int slot=102;slot<=254;slot++)full.Add(new JsonArray(1000+slot,1,slot));
                    state["skills"]=full; break;
                case 2:
                    state["skills"]=new JsonArray(new JsonArray(5,1,0),new JsonArray(46,1,0),new JsonArray(169,1,1));
                    break;
                case 3:state.Remove("skills");break;
                case 5:state["skill_commands"]=JsonSerializer.SerializeToNode(new Dictionary<int,byte[]>{{5,[1,4]}});break;
            }
            if(spec.Variant==6) state=JsonNode.Parse(swapState!)!.AsObject();
            if(spec.Variant is 1 or 2 or 3 or 5 or 6)
                row=(CharRow)commit.Invoke(fixture.Store,[row,state.ToJsonString()])!;
            using MemoryStream stream=sendFault?new FailingAckStream():new MemoryStream();
            var s=new GameSession{Authed=true,Account=row.AccountId,Selected=spec.Variant==4?null:row,Roster=fixture.Store.ListCharacters(row.AccountId),Phase=spec.Phase,Perks=SoloPerks.Legacy,GamePort=10019,Stream=stream};
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());
            if(s.Selected!=null)register.Invoke(game,[s]);
            var before=ReadJson(sql,"SELECT snapshot_json FROM cn100_characters");
            var globalsBefore=ReadJson(sql,"SELECT globals_json FROM cn100_world");
            long rev=Revision(sql);
            if(spec.Fault)Sql(sql,"CREATE TRIGGER skill_edit_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='skill edit failed'");
            byte[]? attempted=null;JsonElement? atWrite=null,globalsAtWrite=null;long? atRevision=null;CharRow? selectedAtWrite=null;
            if(stream is FailingAckStream faultStream)faultStream.BeforeWrite=packet=>{
                attempted=packet;atWrite=ReadJson(sql,"SELECT snapshot_json FROM cn100_characters");globalsAtWrite=ReadJson(sql,"SELECT globals_json FROM cn100_world");atRevision=Revision(sql);selectedAtWrite=s.Selected;
            };
            bool writeFailed=false;
            try {
                var args=new object?[core.GetParameters().Length];args[0]=stream;args[1]=s;args[2]="skill-edit-proof-fixture";args[3]=spec.Op;args[4]=spec.Body;
                await (Task)core.Invoke(game,args)!;
            } catch(IOException) when(sendFault) {writeFailed=true;} finally { if(spec.Fault)Sql(sql,"DROP TRIGGER skill_edit_fault"); }
            var frames=new List<byte[]>();
            if(sendFault){
                if(!writeFailed||!s.TransportFailed||((FailingAckStream)stream).Attempts!=1||attempted==null||attempted[0]!=1||BitConverter.ToUInt16(attempted,1)!=spec.Op)
                    throw new InvalidDataException("Source ACK failure did not close transport "+spec.Name);
            }else{
                stream.Position=0;
                while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
                if(frames.Count!=1||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=spec.Op)throw new InvalidDataException("Expected exactly one edit ACK: "+spec.Name);
            }
            if(spec.Name=="swap"&&!sendFault)swapState=s.Selected!.StateJson;
            // The equipment/skill panel must see saved slots and commands, but an
            // edit itself must not emit a mid-editor N19 refresh.
            var panel=s.Selected==null?null:(byte[])render.Invoke(game,[s])!;
            cases.Add(new{spec.Name,Opcode=spec.Op,spec.Body,spec.Phase,spec.Fault,SendFault=sendFault,Attempted=attempted,AtWrite=atWrite,GlobalsAtWrite=globalsAtWrite,AtRevision=atRevision,SelectedAtWrite=selectedAtWrite,TransportFailed=s.TransportFailed,SelectedBefore=spec.Variant==4?null:row,SelectedAfter=s.Selected,
                PhysicalBefore=before,PhysicalAfter=ReadJson(sql,"SELECT snapshot_json FROM cn100_characters"),
                BeforeRevision=rev,AfterRevision=Revision(sql),BeforeGlobals=globalsBefore,AfterGlobals=ReadJson(sql,"SELECT globals_json FROM cn100_world"),
                Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Frames=frames,Panel19=panel});
        }
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit,RustCommit=rustCommit,Account=account,Cases=cases}));
        Console.WriteLine($"CSHARP_SKILL_EDIT_PROOF_SOURCE_PASS cases={cases.Count} handlers=C28,C331 actual=dispatch-core mysql=true send-faults=44");
    }
}
