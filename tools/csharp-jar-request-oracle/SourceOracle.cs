using FreshRoot;
using MySqlConnector;
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

internal static class NativeJarContractSourceOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal static string Stage{get;private set;}="preflight";
    internal static async Task<object> Read(string directory)
    {
        Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
        string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??"";
        var options=new MySqlConnectionStringBuilder(connection);
        if(options.Server!="127.0.0.1"||options.Port!=33360||!Regex.IsMatch(options.UserID,"^cn100_jar_[a-f0-9]{12}$")||
            !Regex.IsMatch(options.Database,"^dnf100_jar_source_[0-9]{23}$"))throw new InvalidDataException("Explicit isolated jar source database");
        var config=new AppConfig();CharStore.InitializeMySql(config);var log=new FileLog(Path.Combine(directory,"source-log"));
        var store=new CharStore(config,log,Path.Combine(directory,"source-world"));
        if(store.Counts()!=(0,0))throw new InvalidDataException("Fresh jar source database");
        using var sql=new MySqlConnection(connection);sql.Open();
        string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
        void Sql(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
        JsonElement[] Rows(string command){using var q=new MySqlCommand(command,sql);using var reader=q.ExecuteReader();var rows=new List<JsonElement>();while(reader.Read())rows.Add(JsonSerializer.Deserialize<JsonElement>(reader.GetString(0)));return rows.ToArray();}
        long Revision()=>long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1"));
        object Snapshot()=>new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value"),
            Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value"),Revision=Revision(),
            Globals=JsonSerializer.Deserialize<JsonElement>(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1")),
            Documents=Rows("SELECT JSON_OBJECT('Key',document_key,'Revision',revision,'Payload',CAST(payload AS JSON)) FROM cn100_documents ORDER BY document_key")};
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
        var apply=typeof(GameServer).GetMethod("ApplyTicketRow",BindingFlags.Static|BindingFlags.NonPublic)!;
        var saveRow=typeof(CharStore).GetMethod("SaveRosterRow",Private)!;
        var dispatch=typeof(GameServer).GetMethod("DispatchTestSerializedAsync",Private)!;
        async Task<byte[][]> Dispatch(GameServer game,GameSession session,MemoryStream stream,ushort opcode,byte[] body)
        {
            stream.SetLength(0);stream.Position=0;var args=new object?[dispatch.GetParameters().Length];
            args[0]=stream;args[1]=session;args[2]="jar-source";args[3]=opcode;args[4]=body;
            await(Task)dispatch.Invoke(game,args)!;
            using var input=new MemoryStream(stream.ToArray(),false);var frames=new List<byte[]>();
            while(input.Position<input.Length)frames.Add(await Wire.ReadServerFrameAsync(input,CancellationToken.None));return frames.ToArray();
        }
        byte[] Body(uint item,ushort slot=65,bool compact=true,uint instance=0x12345678)
        {
            var body=new List<byte>();body.AddRange(BitConverter.GetBytes(slot));if(!compact)body.Add(0);
            body.AddRange(BitConverter.GetBytes(instance));body.AddRange(BitConverter.GetBytes(item));if(!compact)body.AddRange(new byte[4]);return body.ToArray();
        }
        var families=new List<object>();int total=0,saves=0,networkTotal=0,networkSaves=0;
        foreach(long item in new long[]{31,44,2660409,10000388})
        {
            Stage="create-"+families.Count;string owner="jar_owner_"+families.Count;
            if(!store.CreateAccount(owner,"economy-test-only"))throw new InvalidDataException("Jar source account");
            var created=store.CreateCharacter(owner,"Jar"+families.Count,job:0,slot:0)??throw new InvalidDataException("Jar source character");
            var peer=store.CreateCharacter(owner,"JarPeer"+families.Count,job:0,slot:1)??throw new InvalidDataException("Jar source peer");
            var state=JsonNode.Parse(store.FindCharacter(created.Id)!.StateJson)!.AsObject();
            state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();
            state["inventory"]=new JsonArray(new JsonArray(65,item,2));state.Remove("skill_switch_cn");
            if(commit.Invoke(store,[store.FindCharacter(created.Id)!,state.ToJsonString()])==null)throw new InvalidDataException("Jar source setup");
            GameSession Session(Stream stream)=>new(){Authed=true,Account=owner,Roster=store.ListCharacters(owner),Phase="CharacterList",Town=38,Area=1,
                Stream=stream,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
            var warmGame=new GameServer(config,store,log,new AuthPending());using(var warmWire=new MemoryStream())
            {var warm=Session(warmWire);await Dispatch(warmGame,warm,warmWire,4,[0,0]);await Dispatch(warmGame,warm,warmWire,7,[]);}
            var initial=Snapshot();var game=new GameServer(config,store,log,new AuthPending());using var wire=new MemoryStream();var actor=Session(wire);
            var entry=await Dispatch(game,actor,wire,4,[0,0]);if(actor.Selected?.Id!=created.Id)throw new InvalidDataException("Jar source actual C4");
            var selected=Snapshot();var cases=new List<object>();bool networkMode=false;
            void Seed(Action<JsonObject>? mutate=null,int slot=65,int count=2)
            {
                var current=store.FindCharacter(created.Id)!;var next=JsonNode.Parse(current.StateJson)!.AsObject();
                foreach(string key in new[]{"equipment_lock","sort_lock","inventory_locks","unsealed","durability","equipment_craft","change_ability","skill_switch_cn"})next.Remove(key);
                next["inventory"]=new JsonArray(new JsonArray(slot,item,count));mutate?.Invoke(next);
                var saved=commit.Invoke(store,[current,next.ToJsonString()]) as CharRow??throw new InvalidDataException("Jar source case seed");apply.Invoke(null,[actor,saved]);
            }
            async Task Step(string name,byte[] body,bool saved=false,bool feedback=false,bool reset=true,Action<JsonObject>? mutate=null,
                int slot=65,bool sqlFault=false,bool stale=false,string? exception=null,int? prefix=null)
            {
                Stage="jar-case-"+total;if(reset)Seed(mutate,slot);
                if(stale)
                {
                    var current=store.FindCharacter(created.Id)!;var file=typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;
                    var all=(System.Collections.IList)file.GetType().GetProperty("Characters")!.GetValue(file)!;
                    int index=Enumerable.Range(0,all.Count).First(i=>((CharRow)all[i]!).Id==created.Id);
                    saveRow.Invoke(store,[index,current with{StateJson=JsonSerializer.Serialize(JsonSerializer.Deserialize<JsonElement>(current.StateJson),new JsonSerializerOptions{WriteIndented=true})}]);
                    if(store.FindCharacter(created.Id)!.StateJson==actor.Selected!.StateJson)throw new InvalidDataException("Jar source stale raw witness");
                }
                var before=Snapshot();var row=actor.Selected!;long revision=Revision();
                if(sqlFault)Sql("CREATE TRIGGER jar_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated jar failure'");
                while(DateTimeOffset.UtcNow.Millisecond>100)await Task.Delay(2);
                long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();byte[][] frames;string? error=null;
                try{frames=await Dispatch(game,actor,wire,44,body);}catch(Exception failure){error=failure.GetType().Name;
                    using var input=new MemoryStream(wire.ToArray(),false);var captured=new List<byte[]>();while(input.Position<input.Length)captured.Add(await Wire.ReadServerFrameAsync(input,CancellationToken.None));frames=captured.ToArray();}
                finally{if(sqlFault)Sql("DROP TRIGGER jar_fault");}
                long after=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
                if(saved&&now!=after)throw new InvalidDataException("Jar source trusted second boundary");
                if(Revision()!=revision+(saved?1:0)||error!=exception||frames.Length==0||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=44||frames[0][16]!=(saved?1:0))
                    throw new InvalidDataException("Jar source save/ACK/error witness");
                if(prefix!=null&&frames.Length!=prefix)throw new InvalidDataException("Jar source getter prefix");
                if(!saved&&frames.Length!=(feedback?3:1))throw new InvalidDataException("Jar source feedback prefix");
                cases.Add(new{Name=name,Body=body,Now=now,ClockAfter=after,Before=before,After=Snapshot(),Row=row,SelectedAfter=actor.Selected,
                    FixedRevision=row.FixedMaterialRevision,Saved=saved,Feedback=feedback,SqlFault=sqlFault,Stale=stale,Frames=frames,Error=error});
                if(networkMode){networkTotal++;if(saved)networkSaves++;}else{total++;if(saved)saves++;}
            }
            await Step("compact",Body((uint)item),saved:true);
            await Step("repeat",Body((uint)item),saved:true,reset:false);
            await Step("spent",Body((uint)item),reset:false);
            await Step("long-no-code",Body(0,compact:false),saved:true);
            await Step("long-zero-instance",Body((uint)item,compact:false,instance:0),saved:true);
            await Step("compact-zero-code",Body(0));
            await Step("compact-locked",Body((uint)item),mutate:s=>s["sort_lock"]=new JsonObject{["65"]=false});
            await Step("long-locked",Body((uint)item,compact:false),feedback:true,mutate:s=>s["sort_lock"]=new JsonObject{["65"]=false});
            await Step("wrong-slot",Body((uint)item,9),feedback:true,slot:9);
            await Step("mismatch-code",Body((uint)(item==31?44:31)));
            await Step("short-long",Body((uint)item,compact:false)[..14]);
            await Step("duplicate-slot",Body((uint)item),mutate:s=>s["inventory"]!.AsArray().Add(new JsonArray(65,8474,1)));
            await Step("world-fault",Body((uint)item),feedback:true,sqlFault:true);
            await Step("stale",Body((uint)item),feedback:true,stale:true);
            await Step("legacy-duplicate-elsewhere",Body((uint)item),saved:true,mutate:s=>{s["inventory"]!.AsArray().Add(new JsonArray(66,8474,1));s["inventory"]!.AsArray().Add(new JsonArray(66,8474,2));},exception:"InvalidOperationException",prefix:2);
            await Step("bad-before-craft",Body((uint)item),saved:true,mutate:s=>s["equipment_craft"]=new JsonObject{["65"]=new JsonObject{["Item"]=item,["Type"]="old-invalid"}},exception:"JsonException",prefix:1);
            var coreCases=cases.ToArray();cases=new List<object>();networkMode=true;
            await Dispatch(game,actor,wire,7,[]);
            Seed(families.Count==3?s=>s["inventory"]!.AsArray().Add(new JsonArray(363,3033,23)):null,count:4);
            var networkInitial=Snapshot();game=new GameServer(config,store,log,new AuthPending());actor=Session(wire);
            var networkEntry=await Dispatch(game,actor,wire,4,[0,0]);var networkSelected=Snapshot();
            long entryNow=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            await Step("network-compact",Body((uint)item),saved:true,reset:false);
            await Step("network-long-no-code",Body(0,compact:false),saved:true,reset:false);
            await Step("network-long-zero-instance",Body((uint)item,compact:false,instance:0),saved:true,reset:false);
            await Step("network-remove",Body((uint)item),saved:true,reset:false);
            await Step("network-spent",Body((uint)item),reset:false);
            await Step("network-zero-code",Body(0),reset:false);
            await Step("network-mismatch",Body((uint)(item==31?44:31)),reset:false);
            await Step("network-short-long",Body((uint)item,compact:false)[..14],reset:false);
            families.Add(new{Owner=owner,Item=item,Peer=peer.Id,Initial=initial,Selected=selected,Entry=entry,Cases=coreCases,
                Network=new{Initial=networkInitial,Selected=networkSelected,Entry=networkEntry,Now=entryNow,Cases=cases}});
        }
        if(total!=64||saves!=24||networkTotal!=32||networkSaves!=16)throw new InvalidDataException("Jar source accounting");
        Console.WriteLine("CSHARP_FD72_JAR_CONTRACT_SOURCE_PASS families=4 cases=64 commits=24");
        Console.WriteLine("CSHARP_FD72_JAR_CONTRACT_NETWORK_PASS families=4 cases=32 commits=16");
        return new{Families=families,Cases=total,Commits=saves,NetworkCases=networkTotal,NetworkCommits=networkSaves};
    }
}
