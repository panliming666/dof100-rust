using System.Reflection;
using System.Buffers.Binary;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeEliteLoadingOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private static object File(CharStore store)=>typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;
    private static object Property(CharStore store,string name)=>File(store).GetType().GetProperty(name)!.GetValue(File(store))!;
    private static JsonElement World(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",db);return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);}
    private static async Task<byte[][]> Frames(MemoryStream stream){stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();}
    private static CharRow Career(CharRow prototype,int job){var row=NativeAppearanceOracle.Row(prototype with{Job=job,Level=100},0);var state=JsonNode.Parse(row.StateJson)!.AsObject();state["job"]=job;state["level"]=100;state["exp"]=CharStore.TotalExpForLevel(100);state["grow_type"]=0x21;state["completed_quests"]=new JsonArray(12217);state["skills"]=new JsonArray(new JsonArray(174,1,0),new JsonArray(101,999,254),new JsonArray(202,3,255),new JsonArray(512,8,1));return row with{StateJson=state.ToJsonString()};}
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();var commandCases=new List<object>();var refreshCases=new List<object>();var referenceCases=new List<object>();var refresh=typeof(GameServer).GetMethod("SendElitePartiesAsync",Private)!;var save=typeof(GameServer).GetMethod("SaveElitePartyAsync",Private)!;var invoke=typeof(GameServer).GetMethod("LoadElitePartyAsync",Private)!;var register=typeof(GameServer).GetMethod("RegisterOnline",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;var dark=typeof(GameServer).GetMethod("DarkShip",Private)!;
        for(int variant=0;variant<48;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"elite-loading-preview"));var store=fixture.Store;var preview=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var rows=((List<CharRow>)Property(store,"Characters")).ToList();var owner=Career(rows.Single(row=>row.Id==prototype.Id),0);var friends=new List<CharRow>();
            for(int index=1;index<=3;index++){int slot=Enumerable.Range(0,16).First(slot=>!rows.Any(row=>row.AccountId==owner.AccountId&&row.Slot==slot));var added=store.CreateCharacter(owner.AccountId,$"精锐载入{index}",index,slot,1)??throw new InvalidOperationException("Source elite loading actor creation");rows=((List<CharRow>)Property(store,"Characters")).ToList();friends.Add(Career(added,index));}
            var first=friends[0];if(variant==1)first=NativeAppearanceOracle.Row(first,7);if(variant>=32)first=NativeCraftOracle.Row(first,variant-30);
            var state=JsonNode.Parse(first.StateJson)!.AsObject();long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            if(variant==2)state.Remove("skills");if(variant==3)state["skills"]=new JsonArray();if(variant==4)state["skills"]=new JsonArray(new JsonArray(101,1,1),new JsonArray(101,500,300),new JsonArray(174,0,0));
            if(variant==5)first=first with{Name=""};if(variant==6)first=first with{Name=new string('x',31)};if(variant==18)first=first with{Name=new string('y',31)};
            if(variant==7)state["equipment"]=JsonSerializer.SerializeToNode(Enumerable.Range(0,256).Select(_=>new long[]{11,101011020}).ToArray());
            if(variant==8)state["skills"]=JsonSerializer.SerializeToNode(Enumerable.Range(1,256).Select(id=>new int[]{id,1,1}).ToArray());
            if(variant==9)state["equipment_craft"]=new JsonObject{["999"]=null};if(variant==9)state["equipment"]=new JsonArray(new JsonArray(11,101011020),new JsonArray(11,101011020));
            if(variant==10)state["equipment_craft"]=JsonNode.Parse("{\"999\":{\"Item\":1,\"Myth\":null,\"Gems\":null,\"Fusion\":{\"Item\":10316033,\"Options\":null,\"Source\":{\"Item\":10316033,\"Myth\":null,\"Gems\":null}}}}");if(variant==10)state["equipment"]=new JsonArray(new JsonArray(11,"ignored",101011020),new JsonArray(12,4294967297L),new JsonArray(99,1));
            if(variant==11){state["equipment"]=new JsonArray();state["equipment_craft"]=new JsonObject{["65547"]=null};}
            if(variant==12){state["equipment"]!.AsArray().Add(new JsonArray(32,MedalDaphne.Data.Value.Flags.Keys.Where(id=>!ModCatalog.HiddenFlag(id)).Order().First()));state["unsealed"]=JsonNode.Parse("{\"32\":{\"count\":1,\"ids\":[1],\"w1\":[2],\"w2\":[3]},\"65568\":{\"count\":1,\"ids\":[4],\"w1\":[5],\"w2\":[6]}}");state["ex_equip_slot_stat"]=int.MaxValue;state["durability"]=JsonNode.Parse("{\" +65547 \":1}");}if(variant==13){state["medal_inventory"]="legacy-unrelated";state["ex_equip_slot_stat"]="broken";state["durability"]=JsonNode.Parse("{\"65547\":1,\"65548\":1.5,\"65551\":0}");}
            if(variant==14){state["skills"]=new JsonArray(new JsonArray(174,5,0));var awakening=FixedSkillLevels.Awakening(first.Job,CharStore.GetGrowType(first));if(awakening>0)state["skills"]!.AsArray().Add(new JsonArray(awakening,1,2));}
            if(variant==15){state["grow_type"]=0x11;state["skills"]=null;}
            first=first with{StateJson=state.ToJsonString()};friends[0]=first;
            if(variant==17)friends[1]=friends[1] with{Job=1};if(variant==18)friends[2]=friends[2] with{Level=99};
            rows=rows.Select(row=>row.Id==owner.Id?owner:friends.FirstOrDefault(friend=>friend.Id==row.Id)??row).ToList();
            var members=friends.Select(row=>(EliteMember?)new EliteMember(row.Id,[101,202])).ToArray();if(variant==16)members[0]=new(owner.Id,[]);if(variant==19)members[0]=null;
            var selections=new{Groups=new Dictionary<int,EliteParty>{{1,new(1,members)},{2,new(2,members)}},Day=CharStore.AdventureServiceDay(),Deployed=new Dictionary<int,int>()};
            var old=File(store);var next=old.GetType().GetMethod("StageRoster")!.Invoke(old,null)!;next.GetType().GetProperty("Characters")!.SetValue(next,rows);
            var accounts=JsonSerializer.SerializeToNode(Property(store,"AdventureAccounts"))!.AsObject();accounts[owner.AccountId]=new JsonObject{["EliteState"]=JsonSerializer.Serialize(selections)};var property=next.GetType().GetProperty("AdventureAccounts")!;property.SetValue(next,JsonSerializer.Deserialize(accounts.ToJsonString(),property.PropertyType));
            var premium=JsonSerializer.SerializeToNode(Property(store,"PremiumExpirations"))!.AsObject();premium[owner.AccountId]=new JsonObject{["27"]=variant==14?now+3600:now-3600};property=next.GetType().GetProperty("PremiumExpirations")!;property.SetValue(next,JsonSerializer.Deserialize(premium.ToJsonString(),property.PropertyType));typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);
            int type=variant==16?68:variant==17?73:variant==18?78:variant==19?71:variant==20?22:74;
            string script=$"[server]\n104\n1 `精锐测试` {type} `none` 0 0 0 0 0 0 0 0 0 0 0 `Lv.1~100`\n[/server]\n";var table=new ChannelTable(script);int port=table.Endpoints.First(endpoint=>endpoint.Def.Type==type).Port;
            var game=new GameServer(fixture.Config,store,log,new AuthPending(),table);using var stream=new MemoryStream();var session=new GameSession{Authed=true,Selected=owner,Account=owner.AccountId,Stream=stream,GamePort=port,Phase=variant==30?"Dungeon":variant==31?"Roster":"Town",EliteOwner=12345,LoadedEliteParty=new(2,new EliteMember?[3])};
            register.Invoke(game,[session]);
            try{
                if(variant==25)session.Authed=false;if(variant==26)session.Selected=null;if(variant==27)session.Account="wrong-elite-owner";if(variant==29)unregister.Invoke(game,[session]);
                byte[] body=variant==21?[]:variant==22?[1,0,0]:variant==23?[0,0]:variant==28?[3,0]:variant==24||type is 68 or 73 or 78?[2,0]:[1,0];
                if(variant==0){
                    var sourceActor=store.EliteActors(owner,store.EliteParties(owner.AccountId)[0])[0];
                    uint weapon=CharStore.GetEquipment(sourceActor.Role).First(row=>row.EquipSlot==11).ItemId;
                    string[] references=["null","{\"999\":null}","{\"65547\":null}","{\"65547\":{\"Item\":$W,\"Myth\":null}}","{\"65547\":{\"Item\":$X,\"Myth\":null,\"Gems\":null}}","{\"65547\":{\"Item\":$W,\"Gems\":null}}","{\"999\":{\"Myth\":null,\"Gems\":null}}",
                        "{\"65547\":{\"Item\":$W,\"Fusion\":{\"Item\":10316033,\"Options\":null}}}","{\"65547\":{\"Item\":$W,\"Fusion\":{\"Item\":100100843,\"Options\":\"0000000000\",\"Source\":{\"Item\":100100843,\"Myth\":null,\"Gems\":null,\"PurifiedSoul\":true}}}}",
                        "{\"x\":null}","{\" +65547 \":null}","{\"+65547\":null}","{\" +999 \":null}","{\"+999\":null}","{\"-999\":null}","{\"000999\":null}","{\"999\":{\"Upgrade\":true}}","[]","{\"999\":{\"Myth\":5}}","{\"2147483648\":null}",
                        "{\"065547\":null,\"65547\":{\"Item\":$W,\"Upgrade\":3}}","{\"065547\":{\"Item\":$W,\"Upgrade\":3},\"65547\":null}","{\"065547\":{\"Item\":$W,\"Myth\":null},\"65547\":{\"Item\":$W,\"Upgrade\":3}}","{\"065547\":{\"Item\":$W,\"Upgrade\":true},\"65547\":{\"Item\":$W,\"Upgrade\":3}}"];
                    for(int index=0;index<references.Length;index++){
                        var record=JsonNode.Parse(sourceActor.Role.StateJson)!.AsObject();record["equipment_craft"]=JsonNode.Parse(references[index].Replace("$W",weapon.ToString()).Replace("$X",((long)weapon+1).ToString()));
                        var actor=sourceActor with{Role=sourceActor.Role with{StateJson=record.ToJsonString()}};
                        byte[]? details=null;bool rejected=false;try{details=Packets.EliteCharacters((ushort)owner.Id,[actor]);}catch(Exception error)when(error is JsonException or NullReferenceException or ArgumentException or InvalidOperationException){rejected=true;}
                        referenceCases.Add(new{Name=$"elite-craft-reference-{index}",Now=now,Owner=owner.Id,Actor=new{actor.Slot,actor.Role,Skills=actor.Skills.Select(pair=>new int[]{pair.Key,pair.Value.Level,pair.Value.Slot}).ToArray()},Details=details,Rejected=rejected});
                    }
                }
                var inputOwner=session.Selected;var inputWorld=World(preview);var account=JsonSerializer.SerializeToElement(Property(store,"Accounts")).EnumerateArray().Single(row=>row.GetProperty("Id").GetString()==owner.AccountId);bool owns=(bool)current.Invoke(game,[session])!;bool ship=(bool)dark.Invoke(game,[session])!;int beforeOwner=session.EliteOwner;
                await (Task)invoke.Invoke(game,[stream,session,body])!;
                cases.Add(new{Name=$"elite-loading-{variant}",Now=now,Owner=inputOwner,Account=account,Characters=rows.Where(row=>row.AccountId==owner.AccountId).ToArray(),Globals=inputWorld,AfterGlobals=World(preview),Context=new{session.Account,CurrentPlayer=owns,LoginChannelType=type,DarkShip=ship,EliteOwner=beforeOwner},Body=body,EliteOwner=session.EliteOwner,Loaded=session.LoadedEliteParty,Frames=await Frames(stream)});
                stream.SetLength(0);stream.Position=0;
                if(variant is 16 or 18)store.SaveEliteParty(owner,new EliteParty(1,new EliteMember?[3]));
                using var peerStream=new MemoryStream();using var dungeonPeerStream=new MemoryStream();
                var peer=new GameSession{Authed=true,Selected=friends[0],Account=owner.AccountId,AdventureOwner=friends[0].Id,Stream=peerStream,Phase="Town",GamePort=port};
                var dungeonPeer=new GameSession{Authed=true,Selected=friends[1],Account=owner.AccountId,AdventureOwner=friends[1].Id,Stream=dungeonPeerStream,Phase="Dungeon",GamePort=port};
                register.Invoke(game,[peer]);register.Invoke(game,[dungeonPeer]);
                try{
                    var selectedMembers=friends.Select(row=>(EliteMember?)new EliteMember(row.Id,[101,202,511])).ToArray();
                    if(variant==5||variant==17)selectedMembers=new EliteMember?[3];if(variant==18)selectedMembers[2]=null;
                    if(variant==6)selectedMembers[1]=selectedMembers[0];if(variant==7)selectedMembers[0]=new(int.MaxValue,[]);if(variant==9)selectedMembers=[new(owner.Id,[101]),null,null];
                    int editGroup=variant==2||type is 68 or 73 or 78?2:1;
                    var editBody=EliteParty.Notification([new EliteParty(editGroup,selectedMembers)]).AsSpan(1).ToArray();
                    if(variant==3)editBody=[];if(variant==4)BinaryPrimitives.WriteInt32LittleEndian(editBody.AsSpan(171),512);if(variant==8)BinaryPrimitives.WriteUInt16LittleEndian(editBody.AsSpan(13),3);
                    var commandWorld=World(preview);var commandOwner=session.Selected;var commandLoaded=session.LoadedEliteParty;int commandEliteOwner=session.EliteOwner;bool commandCurrent=(bool)current.Invoke(game,[session])!;
                    await (Task)save.Invoke(game,[stream,session,editBody])!;
                    var sharedFrames=await Frames(peerStream);var afterCommand=World(preview);
                    commandCases.Add(new{Name=$"elite-save-command-{variant}",Now=now,Owner=commandOwner,Account=account,Characters=rows.Where(row=>row.AccountId==owner.AccountId).ToArray(),Globals=commandWorld,AfterGlobals=afterCommand,Context=new{session.Account,CurrentPlayer=commandCurrent,LoginChannelType=type,DarkShip=ship,EliteOwner=commandEliteOwner,Loaded=commandLoaded,session.Phase},Body=editBody,EliteOwner=session.EliteOwner,Loaded=session.LoadedEliteParty,Frames=await Frames(stream),SharedFrames=sharedFrames,DungeonPeerFrames=await Frames(dungeonPeerStream),Saved=sharedFrames.Length>0,Changed=commandWorld.GetRawText()!=afterCommand.GetRawText()});
                    stream.SetLength(0);stream.Position=0;var refreshWorld=World(preview);var refreshOwner=session.Selected;var oldLoaded=session.LoadedEliteParty;int oldEliteOwner=session.EliteOwner;
                    await (Task)refresh.Invoke(game,[stream,session])!;
                    refreshCases.Add(new{Name=$"elite-refresh-{variant}",Now=now,Owner=refreshOwner,Account=account,Characters=rows.Where(row=>row.AccountId==owner.AccountId).ToArray(),Globals=refreshWorld,AfterGlobals=World(preview),Context=new{session.Account,EliteOwner=oldEliteOwner,Loaded=oldLoaded,session.Phase,CurrentPlayer=(bool)current.Invoke(game,[session])!},EliteOwner=session.EliteOwner,Loaded=session.LoadedEliteParty,Frames=await Frames(stream)});
                }finally{peer.Stream=null;dungeonPeer.Stream=null;unregister.Invoke(game,[peer]);unregister.Invoke(game,[dungeonPeer]);}
            }finally{session.Stream=null;unregister.Invoke(game,[session]);}
        }
        Console.WriteLine($"CSHARP_ELITE_LOADING_SOURCE_PASS cases={cases.Count} handler=LoadElitePartyAsync actors=actual details=actual nonempty=actual");
        return new{SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Cases=cases,CommandCases=commandCases,RefreshCases=refreshCases,ReferenceCases=referenceCases};
    }
}