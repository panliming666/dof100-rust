using FreshRoot;
using MySqlConnector;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

internal static class NativeUniqueAvatarNetworkOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal static string Stage{get;private set;}="network-preflight";
    internal static async Task<object> Read(string directory)
    {
        string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??"";
        var options=new MySqlConnectionStringBuilder(connection);
        if(options.Server!="127.0.0.1"||options.Port!=33360||!Regex.IsMatch(options.UserID,"^cn100_unique_[a-f0-9]{12}$")||
            !Regex.IsMatch(options.Database,"^dnf100_unique_source_[0-9]{23}$"))throw new InvalidDataException("Explicit unique network database");
        var config=new AppConfig();var log=new FileLog(Path.Combine(directory,"network-log"));
        var store=new CharStore(config,log,Path.Combine(directory,"network-world"));
        using var sql=new MySqlConnection(connection);sql.Open();
        string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
        JsonElement[] Rows(string command){using var q=new MySqlCommand(command,sql);using var reader=q.ExecuteReader();var rows=new List<JsonElement>();while(reader.Read())rows.Add(JsonSerializer.Deserialize<JsonElement>(reader.GetString(0)));return rows.ToArray();}
        object Snapshot()=>new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value"),
            Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value"),Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),
            Globals=JsonSerializer.Deserialize<JsonElement>(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1")),
            Documents=Rows("SELECT JSON_OBJECT('Key',document_key,'Revision',revision,'Payload',CAST(payload AS JSON)) FROM cn100_documents ORDER BY document_key")};
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
        var dispatch=typeof(GameServer).GetMethod("DispatchTestSerializedAsync",Private)!;
        async Task<byte[][]> Dispatch(GameServer game,GameSession session,MemoryStream stream,ushort op,byte[] body)
        {
            stream.SetLength(0);stream.Position=0;var args=new object?[dispatch.GetParameters().Length];
            args[0]=stream;args[1]=session;args[2]="unique-source";args[3]=op;args[4]=body;
            await (Task)dispatch.Invoke(game,args)!;
            using var capture=new MemoryStream(stream.ToArray(),false);var frames=new List<byte[]>();
            while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));
            return frames.ToArray();
        }
        var lazy=typeof(AvatarCraftCatalog).GetField("Data",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;
        var table=lazy.GetType().GetProperty("Value")!.GetValue(lazy)!;
        var entries=(System.Collections.IDictionary)table.GetType().GetProperty("Entries")!.GetValue(table)!;
        var families=new List<object>();int total=0;
        foreach(int job in new[]{0,9,10,15})
        {
            Stage="network-create-"+job;string owner="unique_network_"+job;
            if(!store.CreateAccount(owner,"economy-test-only"))throw new InvalidDataException("Unique network account");
            var created=store.CreateCharacter(owner,"UniqueNet"+job,job:job,slot:0)??throw new InvalidDataException("Unique network character");
            var peer=store.CreateCharacter(owner,"UniquePeer"+job,job:job,slot:1)??throw new InvalidDataException("Unique network peer");
            long rare=entries.Keys.Cast<object>().Select(Convert.ToInt64).Order().First(item=>item>=400000000 &&
                AvatarCraftCatalog.Find(job,item) is{Grade:3,Part:>=0 and <=7} && !MayRewardsCN.PandaOutfit(item));
            var entry=AvatarCraftCatalog.Find(job,rare)!;long product=UniqueAvatarRules.Product(1,job,entry.Part,entry.CloneItem==0);
            int oldAbility=Enumerable.Range(0,255).First(option=>AvatarOptionRules.CanWear(created,rare,option));
            int ability=Enumerable.Range(0,255).First(option=>AvatarOptionRules.CanPurchase(created,product,option)&&
                (AvatarOptionRules.TryDefinition(product,out _)||AvatarCraftCatalog.For(job,entry.Part)?.Abilities.Contains(option)==true));
            var state=JsonNode.Parse(created.StateJson)!.AsObject();state["tutorial_finished"]=true;
            state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();state["worn_avatars"]=new JsonArray();
            state["avatar_inventory"]=new JsonArray(new JsonArray(0,rare,3,123,1,oldAbility),new JsonArray(1,rare,3,124,1,oldAbility));
            state["inventory"]=new JsonArray(new JsonArray(121,490706388L,12));
            if(job==15)state["inventory"]!.AsArray().Add(new JsonArray(363,3033,23));
            state["avatar_dyes"]=new JsonObject{["0"]=new JsonObject{["Item"]=rare,["Period"]=3,["Started"]=123,["Color"]=24}};
            if(commit.Invoke(store,[store.FindCharacter(created.Id)!,state.ToJsonString()])==null)throw new InvalidDataException("Unique network seed");
            GameSession Session(Stream stream)=>new(){Authed=true,Account=owner,Roster=store.ListCharacters(owner),Phase="CharacterList",
                Town=38,Area=1,Stream=stream,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
            var warmGame=new GameServer(config,store,log,new AuthPending());using(var warmWire=new MemoryStream())
            {
                var warm=Session(warmWire);var frames=await Dispatch(warmGame,warm,warmWire,4,[0,0]);
                if(!frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1))throw new InvalidDataException("Unique network warm C4");
                await Dispatch(warmGame,warm,warmWire,7,[]);
            }
            var initial=Snapshot();var game=new GameServer(config,store,log,new AuthPending());using var wire=new MemoryStream();var actor=Session(wire);
            var entryFrames=await Dispatch(game,actor,wire,4,[0,0]);
            if(!entryFrames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1))throw new InvalidDataException("Unique network C4");
            var selected=Snapshot();var steps=new List<object>();
            var request=Enumerable.Repeat((byte)0x66,13).Concat(new[]{2,121,0,1,479,(int)product,ability,1}.SelectMany(BitConverter.GetBytes)).ToArray();
            async Task Step(string name,ushort opcode,byte[] body,bool saved=false)
            {
                Stage="network-command-"+job+"-"+name;var before=Snapshot();var selectedBefore=actor.Selected;
                while(DateTimeOffset.UtcNow.Millisecond>100)await Task.Delay(2);
                long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var frames=await Dispatch(game,actor,wire,opcode,body);
                long after=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
                if(saved&&opcode==1787&&now!=after)throw new InvalidDataException("Unique network trusted clock crossed second");
                if(opcode==1787)
                {
                    if(frames.Length==0||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=1787||frames[0][16]!=(saved?1:0))
                        throw new InvalidDataException("Original unique network ACK");
                    if(saved && (frames.Length<5||frames[0][17]!=1||BitConverter.ToUInt32(frames[0],18)!=(uint)product))
                        throw new InvalidDataException("Original unique guaranteed packet prefix");
                }
                steps.Add(new{Name=name,Opcode=opcode,Body=body,Now=now,ClockAfter=after,Saved=saved,Before=before,After=Snapshot(),
                    SelectedBefore=selectedBefore,SelectedAfter=actor.Selected,Frames=frames});total++;
            }
            await Step("guaranteed",1787,request,true);
            await Step("repeat",1787,request);
            await Step("same-character-select",4,[0,0]);
            var move=new byte[28];move[0]=1;BitConverter.GetBytes((uint)product).CopyTo(move,3);BitConverter.GetBytes(1u).CopyTo(move,7);
            move[11]=3;BitConverter.GetBytes((ushort)CharStore.AvatarWornSlot(product)).CopyTo(move,12);
            await Step("wear-produced-avatar",19,move,true);
            await Step("repeat-wear",19,move);
            await Step("back-roster",7,[]);await Step("reselect",4,[0,0]);
            await Step("malformed",1787,request[..44]);await Step("repeat-after-reselect",1787,request);
            await Step("gauge-not-command",1929,[]);
            if(CharStore.GetWornAvatars(actor.Selected!).All(a=>a.ItemId!=product))throw new InvalidDataException("Produced avatar worn across reselect");
            await Dispatch(game,actor,wire,7,[]);
            families.Add(new{Job=job,Owner=owner,Initial=initial,Selected=selected,Entry=entryFrames,Steps=steps,Peer=peer.Id});
        }
        if(families.Count!=4||total!=40)throw new InvalidDataException("Unique network accounting");
        Console.WriteLine("CSHARP_FD72_UNIQUE_AVATAR_NETWORK_PASS families=4 steps=40");
        return new{Families=families,Steps=total};
    }
}
