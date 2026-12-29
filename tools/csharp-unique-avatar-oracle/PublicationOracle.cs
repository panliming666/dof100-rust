using FreshRoot;
using MySqlConnector;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

internal static class NativeUniqueAvatarPublicationOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal static string Stage{get;private set;}="publication-preflight";
    private sealed class FaultStream:MemoryStream
    {
        internal int? Stop;internal bool Armed;internal int Written;
        private void Frame(ReadOnlySpan<byte> bytes)
        {
            if(Armed&&Stop==Written)throw new IOException("isolated unique publication");
            base.Write(bytes);if(Armed)Written++;
        }
        public override ValueTask WriteAsync(ReadOnlyMemory<byte> bytes,CancellationToken token=default){Frame(bytes.Span);return ValueTask.CompletedTask;}
        public override Task WriteAsync(byte[] bytes,int offset,int count,CancellationToken token){Frame(bytes.AsSpan(offset,count));return Task.CompletedTask;}
    }
    internal static async Task<object> Read(string directory)
    {
        string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??"";
        var options=new MySqlConnectionStringBuilder(connection);
        if(options.Server!="127.0.0.1"||options.Port!=33360||!Regex.IsMatch(options.UserID,"^cn100_unique_[a-f0-9]{12}$")||
            !Regex.IsMatch(options.Database,"^dnf100_unique_source_[0-9]{23}$"))throw new InvalidDataException("Explicit unique publication database");
        var config=new AppConfig();var log=new FileLog(Path.Combine(directory,"publication-log"));
        var store=new CharStore(config,log,Path.Combine(directory,"publication-world"));
        using var sql=new MySqlConnection(connection);sql.Open();
        string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
        JsonElement[] Rows(string command){using var q=new MySqlCommand(command,sql);using var reader=q.ExecuteReader();var rows=new List<JsonElement>();while(reader.Read())rows.Add(JsonSerializer.Deserialize<JsonElement>(reader.GetString(0)));return rows.ToArray();}
        long Revision()=>long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1"));
        object Snapshot()=>new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value"),
            Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value"),Revision=Revision(),
            Globals=JsonSerializer.Deserialize<JsonElement>(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1")),
            Documents=Rows("SELECT JSON_OBJECT('Key',document_key,'Revision',revision,'Payload',CAST(payload AS JSON)) FROM cn100_documents ORDER BY document_key")};
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
        var apply=typeof(GameServer).GetMethod("ApplyTicketRow",BindingFlags.Static|BindingFlags.NonPublic)!;
        var dispatch=typeof(GameServer).GetMethod("DispatchTestSerializedAsync",Private)!;
        async Task Dispatch(GameServer game,GameSession session,MemoryStream stream,ushort op,byte[] body)
        {
            var args=new object?[dispatch.GetParameters().Length];args[0]=stream;args[1]=session;args[2]="unique-publication";args[3]=op;args[4]=body;
            await (Task)dispatch.Invoke(game,args)!;
        }
        async Task<byte[][]> Frames(byte[] bytes)
        {using var capture=new MemoryStream(bytes,false);var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();}
        var lazy=typeof(AvatarCraftCatalog).GetField("Data",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;
        var table=lazy.GetType().GetProperty("Value")!.GetValue(lazy)!;
        var entries=(System.Collections.IDictionary)table.GetType().GetProperty("Entries")!.GetValue(table)!;
        long rare=entries.Keys.Cast<object>().Select(Convert.ToInt64).Order().First(item=>item>=400000000&&
            AvatarCraftCatalog.Find(0,item) is{Grade:3,Part:>=0 and <=7}&&!MayRewardsCN.PandaOutfit(item));
        var entry=AvatarCraftCatalog.Find(0,rare)!;long product=UniqueAvatarRules.Product(1,0,entry.Part,entry.CloneItem==0);
        var parser=new[]{"73\0","74\0\0","75\0 ","+076"," 77\t","78\0x","\u00a079","-0","65535","65536"}
            .Select(key=>new{Key=key,Accepted=ushort.TryParse(key,out _),Slot=ushort.TryParse(key,out var value)?(int?)value:null}).ToArray();
        var cases=new List<object>();
        for(int variant=0;variant<7;variant++)
        {
            Stage="publication-case-"+variant;string owner="unique_publication_"+variant;
            if(!store.CreateAccount(owner,"economy-test-only"))throw new InvalidDataException("Unique publication account");
            var created=store.CreateCharacter(owner,"UniqueIO"+variant,job:0,slot:0)??throw new InvalidDataException("Unique publication character");
            int oldAbility=Enumerable.Range(0,255).First(option=>AvatarOptionRules.CanWear(created,rare,option));
            int ability=Enumerable.Range(0,255).First(option=>AvatarOptionRules.CanPurchase(created,product,option)&&
                (AvatarOptionRules.TryDefinition(product,out _)||AvatarCraftCatalog.For(0,entry.Part)?.Abilities.Contains(option)==true));
            var state=JsonNode.Parse(created.StateJson)!.AsObject();state["tutorial_finished"]=true;
            state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();state["worn_avatars"]=new JsonArray();
            state.Remove("skill_switch_cn");state["avatar_inventory"]=new JsonArray(new JsonArray(0,rare,3,123,1,oldAbility),new JsonArray(1,rare,3,124,1,oldAbility));
            state["inventory"]=new JsonArray(new JsonArray(121,490706388L,12));
            if(commit.Invoke(store,[store.FindCharacter(created.Id)!,state.ToJsonString()])==null)throw new InvalidDataException("Unique publication seed");
            var game=new GameServer(config,store,log,new AuthPending());using var stream=new FaultStream();
            var actor=new GameSession{Authed=true,Account=owner,Roster=store.ListCharacters(owner),Phase="CharacterList",Town=38,Area=1,
                Stream=stream,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
            await Dispatch(game,actor,stream,4,[0,0]);
            if(actor.Selected?.Id!=created.Id||actor.Phase!="Town")throw new InvalidDataException("Unique publication real C4");
            if(variant>=5)
            {
                // Old records are introduced only after real C4 through the
                // original Commit + ApplyTicketRow, not an extra entitlement.
                var current=actor.Selected!;var changed=JsonNode.Parse(current.StateJson)!.AsObject();changed.Remove("skill_switch_cn");
                if(variant==5)
                {
                    changed["inventory"]!.AsArray().Add(new JsonArray(65,8474,1));
                    changed["equipment_craft"]=new JsonObject{["65"]=new JsonObject{["Item"]=8474,["Type"]="old-invalid-type"}};
                }
                else
                {
                    changed["equipment_lock"]=new JsonObject{["9"]=null,["00065"]=false,["+66"]=123,[" 67 "]=null,["2"]=true,["361"]=true,["old"]=false};
                    changed["sort_lock"]=new JsonObject{["069"]=null,["+70"]=false,[" 71 "]=123,["-72"]=false,["73\0"]=null};
                    changed["inventory"]!.AsArray().Add(new JsonArray(363,3033,23));
                }
                var saved=commit.Invoke(store,[current,changed.ToJsonString()]) as CharRow??throw new InvalidDataException("Unique publication persisted old record");
                apply.Invoke(null,[actor,saved]);
            }
            var before=Snapshot();var selectedBefore=actor.Selected;long revision=Revision();
            bool selectedMatchesCurrent=store.FindCharacter(actor.Selected!.Id)!.StateJson==actor.Selected.StateJson;
            if(!selectedMatchesCurrent)throw new InvalidDataException("Unique publication original fresh Selected witness");
            stream.SetLength(0);stream.Position=0;stream.Stop=variant<5?variant:null;stream.Armed=true;stream.Written=0;
            var body=Enumerable.Repeat((byte)0x66,13).Concat(new[]{2,121,0,1,479,(int)product,ability,1}.SelectMany(BitConverter.GetBytes)).ToArray();
            while(DateTimeOffset.UtcNow.Millisecond>100)await Task.Delay(2);
            long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();string? error=null;
            try{await Dispatch(game,actor,stream,1787,body);}catch(Exception failure){error=failure.GetType().Name;}
            long after=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var frames=await Frames(stream.ToArray());
            if(now!=after||Revision()!=revision+1)throw new InvalidDataException("Unique publication committed clock/revision");
            if(variant<5&&(error!="IOException"||frames.Length!=variant))throw new InvalidDataException("Unique real send-fault prefix");
            if(variant==5&&(error!="JsonException"||frames.Length!=2))throw new InvalidDataException("Unique real main getter prefix");
            int restores=12+(ushort.TryParse("73\0",out var parsed)&&parsed==73?1:0);
            if(variant==6&&(error!=null||frames.Length!=restores))throw new InvalidDataException("Unique real protection restore prefix");
            cases.Add(new{Variant=variant,Now=now,Body=body,Before=before,After=Snapshot(),SelectedBefore=selectedBefore,SelectedAfter=actor.Selected,
                Frames=frames,ExceptionType=error,Stop=variant<5?(int?)variant:null,GetterFault=variant==5,
                SelectedMatchesCurrent=selectedMatchesCurrent,FixedRevision=selectedBefore!.FixedMaterialRevision});
        }
        Console.WriteLine("CSHARP_FD72_UNIQUE_AVATAR_PUBLICATION_PASS cases=7 io=5 getter=1 locks=1");
        return new{Cases=cases,Parser=parser};
    }
}
