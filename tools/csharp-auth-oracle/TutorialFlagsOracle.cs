using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeTutorialFlagsOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal const int Count=16;
    private static object File(CharStore store)=>typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;
    private static JsonElement World(string connection){using var db=new MySqlConnection(connection);db.Open();using var command=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",db);return JsonSerializer.Deserialize<JsonElement>((string)command.ExecuteScalar()!);}
    private static JsonElement Physical(string connection,CharRow row){using var db=new MySqlConnection(connection);db.Open();using var command=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id AND account_id=@account",db);command.Parameters.AddWithValue("id",row.Id);command.Parameters.AddWithValue("account",row.AccountId);return JsonSerializer.Deserialize<JsonElement>((string)(command.ExecuteScalar()??throw new InvalidOperationException("Tutorial fixture physical character missing")));}
    private static byte[] Body(byte scope,uint flag,byte last=1){var body=new byte[6];body[0]=scope;BitConverter.GetBytes(flag).CopyTo(body,1);body[5]=last;return body;}
    internal static byte[][] Commands(int variant)=>variant==5?[Body(0,38),Body(0,38),Body(1,5),Body(1,5)]:[Body(1,5),Body(1,5),Body(0,102),Body(0,102),Array.Empty<byte>(),Body(0,103),Body(1,16),Body(2,3)];
    internal static CharRow Row(CharRow prototype,int variant)
    {
        var row=NativeAppearanceOracle.Row(prototype,variant==13?2:0);var state=JsonNode.Parse(row.StateJson)!.AsObject();state.Remove("watched_cutscenes");
        state["inventory"]=new JsonArray(new JsonArray(65,710,4),new JsonArray(177,1065,5));state["inventory_expansion_stage"]=0;state["tutorial_finished"]=variant<8;
        int[][] watched=[[],[102,0,102,255],[],Enumerable.Range(0,103).Concat(new[]{38,102}).ToArray(),[255,128,255],[37,39],[1,1],[38],[],[],[],[],[],[],[],[]];
        if(variant!=0)state["watched_cutscenes"]=JsonSerializer.SerializeToNode(watched[variant]);
        if(variant==8)state["inventory"]!.AsArray().Insert(0,new JsonArray(66,8474,5));
        if(variant==9)state["inventory"]!.AsArray().Insert(0,new JsonArray(3,8474,999));
        if(variant==10)state["inventory"]!.AsArray().Insert(0,new JsonArray(3,8474,1000));
        if(variant is 11 or 12){state["inventory"]=JsonSerializer.SerializeToNode(Enumerable.Range(3,6).Concat(Enumerable.Range(65,32)).Select(slot=>new long[]{slot,710,1}).ToArray());if(variant==12){state["inventory_expansion_stage"]=1;state["inventory_locks"]=new JsonObject{["97"]=false};}}
        if(variant==13){state["unsealed"]=new JsonObject{["3"]=JsonSerializer.SerializeToNode(new{count=1,ids=new[]{1},w1=new[]{2},w2=new[]{3}})};state["durability"]=new JsonObject{["3"]=9};}
        if(variant==14)state["inventory"]=new JsonArray(new JsonArray(65,8474,5),new JsonArray(65,8474,6));
        if(variant==15){state["inventory"]=JsonSerializer.SerializeToNode(Enumerable.Range(3,6).Select(slot=>new long[]{slot,710,1}).Append(new long[]{97,8474,9}).ToArray());}
        return row with{StateJson=state.ToJsonString()};
    }
    internal static CharRow Seed(CharStore store,CharRow prototype,int variant)
    {
        var row=Row(prototype,variant);var old=File(store);var next=old.GetType().GetMethod("StageRoster")!.Invoke(old,null)!;
        var flags=new Dictionary<string,List<byte>>((Dictionary<string,List<byte>>)old.GetType().GetProperty("AccountTutorialFlags")!.GetValue(old)!);
        if(variant==0)flags.Remove(row.AccountId);else flags[row.AccountId]=variant switch{1=>[15,0,15,255,16,1],2=>[],3=>Enumerable.Range(0,16).Select(i=>(byte)i).Concat(new byte[]{1,15,255}).ToList(),4=>[128,255,200],6=>[3,3,1],_=>[2,3]};
        flags["tutorial_other_owner"]=[7,7,255];next.GetType().GetProperty("AccountTutorialFlags")!.SetValue(next,flags);
        foreach(string key in new[]{"PremiumExpirations","PcRoomClaims","SocialAccounts"}){var property=next.GetType().GetProperty(key)!;var data=JsonSerializer.SerializeToNode(property.GetValue(next))!.AsObject();data.Remove(row.AccountId);property.SetValue(next,data.Deserialize(property.PropertyType));}
        var rows=((List<CharRow>)old.GetType().GetProperty("Characters")!.GetValue(old)!).Select(r=>r.Id==row.Id&&r.AccountId==row.AccountId?row:r).ToList();next.GetType().GetProperty("Characters")!.SetValue(next,rows);
        typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);return row;
    }
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype)
    {
        var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"tutorial-flags-preview"));NativeGuildOracle.Seed(fixture.Store,prototype,0);var cfg=fixture.Config;string db=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
        var cases=new List<object>();
        for(int variant=0;variant<Count;variant++)
        {
            var row=Seed(fixture.Store,prototype,variant);var before=World(db);cases.Add(new{Name=$"tutorial-flags-{variant}",Variant=variant,Row=row,Globals=before,Flags=fixture.Store.GetAccountTutorialFlags(row.AccountId),Packet715=CharStore.AccountTutorialFlagsPacket(fixture.Store.GetAccountTutorialFlags(row.AccountId)),Watched=CharStore.GetWatchedCutscenes(row),Entry=CharStore.EntryCutsceneFlags(row),Other=fixture.Store.GetAccountTutorialFlags("tutorial_other_owner"),After=World(db),Commands=Commands(variant)});
        }
        var commands=new List<object>();var rejectedSetups=new List<string>();
        async Task Command(string name,int variant,string phase,uint dungeon,int room,bool current,byte[][] bodies,Action<JsonObject>? alter=null,bool selected=true)
        {
            var row=Seed(fixture.Store,prototype,variant);
            bool setupCommitted=true;CharRow? setupCandidate=null;
            if(alter!=null){var state=JsonNode.Parse(row.StateJson)!.AsObject();alter(state);setupCandidate=row with{StateJson=state.ToJsonString()};var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;var committed=commit.Invoke(fixture.Store,[row,setupCandidate.StateJson]) as CharRow;setupCommitted=committed!=null;
                // A rejected legacy candidate is an explicit in-memory input,
                // never a claim that the original store accepted that state.
                row=committed??setupCandidate;if(!setupCommitted)rejectedSetups.Add(name);
            }
            var game=new GameServer(cfg,fixture.Store,log,new AuthPending());using var stream=new MemoryStream();var s=new GameSession{Authed=true,Account=row.AccountId,Selected=selected?row:null,Roster=fixture.Store.ListCharacters(row.AccountId),Stream=stream,Phase=phase,DungeonId=dungeon,Room=room,GamePort=10019,Perks=SoloPerks.Legacy,Town=38,Area=1};
            if(current&&selected)typeof(GameServer).GetMethod("RegisterOnline",Private)!.Invoke(game,[s]);
            try {
                foreach(var body in bodies){stream.SetLength(0);stream.Position=0;var beforeRow=s.Selected;var before=World(db);var physicalBefore=Physical(db,row);long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();await (Task)typeof(GameServer).GetMethod("DispatchAsync",Private)!.Invoke(game,[stream,s,name,(ushort)143,body])!;
                    stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));commands.Add(new{Name=name,Variant=variant,Now=now,Phase=phase,Dungeon=dungeon,Room=room,Current=current,Body=body,Selected=beforeRow,Globals=before,AfterRow=s.Selected,After=World(db),Frames=frames,SetupAttempted=alter!=null,SetupCommitted=setupCommitted,SetupRejected=alter!=null&&!setupCommitted,SetupCandidate=setupCandidate,PhysicalBefore=physicalBefore,PhysicalAfter=Physical(db,row)});}
            } finally {s.Stream=null;if(current&&selected)typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[s]);}
        }
        await Command("town-scope-and-byte-limits",1,"Town",0,0,true,[Body(0,0),Body(0,0),Body(0,102),Body(0,103),Body(0,uint.MaxValue),Body(1,0),Body(1,15),Body(1,5),Body(1,5),Body(1,16),Body(1,255),Body(2,1),Body(0,7,0),[],[0],[0,38,0,0,0],[0,38,0,0,0,1,0]]);
        await Command("town-flag38-has-no-dungeon-gift",5,"Town",0,0,true,[Body(0,38),Body(0,38)]);
        await Command("unselected-ack",0,"Town",0,0,false,[Body(0,1),Body(1,1)],selected:false);
        foreach(int variant in Enumerable.Range(7,9))await Command($"potion-{variant}",variant,"Dungeon",10001,0,true,[Body(0,38),Body(0,38)]);
        await Command("potion-new-7115-full-bag",8,"Dungeon",7115,2,true,[Body(0,38),Body(0,38)]);
        await Command("potion-new-7115-row",13,"Dungeon",7115,2,true,[Body(0,38)]);
        await Command("watched-unfinished-no-gift",7,"Dungeon",10001,0,true,[Body(0,38)],state=>state["tutorial_finished"]=false);
        await Command("wrong-7115-room-falls-through",8,"Dungeon",7115,1,true,[Body(0,38)]);
        await Command("non-tutorial-falls-through",8,"Dungeon",99999,2,true,[Body(0,38)]);
        await Command("retired-current-fails-before-flags",8,"Dungeon",10001,0,false,[Body(0,38)]);
        await Command("finished-tutorial-no-gift",0,"Dungeon",10001,0,true,[Body(0,38)]);
        await Command("locked-first-stack",8,"Dungeon",10001,0,true,[Body(0,38)],state=>state["inventory_locks"]=new JsonObject{["66"]=false});
        await Command("received-slot-damaged-attributes",8,"Dungeon",10001,0,true,[Body(0,38)],state=>{state["inventory"]=new JsonArray();state["unsealed"]=new JsonArray();});
        await Command("nonobject-locks-block-all",8,"Dungeon",10001,0,true,[Body(0,38)],state=>state["sort_lock"]=true);
        await Command("retained-empty-expiry-blocks-write",8,"Dungeon",10001,0,true,[Body(0,38)],state=>state["adventure_item_expiry"]=new JsonObject{["65"]=new JsonArray()});
        await Command("effective-periods-and-lesson",8,"Dungeon",10001,0,true,[Body(0,38)],state=>{state["inventory"]!.AsArray().Add(new JsonArray(121,490020105,3));state["inventory"]!.AsArray().Add(new JsonArray(122,10316036,2));state["inventory"]!.AsArray().Add(new JsonArray(123,490710156,1));state["expert_job"]=new JsonObject{["id"]=1,["lesson_tool_slot"]=40};});
        var failed=new List<object>();foreach(var value in new JsonNode?[]{null,new JsonArray(-1),new JsonArray(256),new JsonArray("1"),JsonValue.Create(1)}){var state=JsonNode.Parse(prototype.StateJson)!.AsObject();state["watched_cutscenes"]=value?.DeepClone();var row=prototype with{StateJson=state.ToJsonString()};bool rejected=false;try{CharStore.GetWatchedCutscenes(row);}catch(Exception){rejected=true;}failed.Add(new{Row=row,Rejected=rejected});}
        var rejectedNames=rejectedSetups.OrderBy(name=>name,StringComparer.Ordinal).ToArray();
        Console.WriteLine($"CSHARP_TUTORIAL_FLAGS_SOURCE_PASS profiles={cases.Count} commands={commands.Count} malformed={failed.Count} setup-rejected={rejectedNames.Length} setup-names={string.Join(',',rejectedNames)} flags=actual cutscenes=history-only potion=atomic-receipt");
        return new{Cases=cases,CommandCases=commands,RejectedSetupNames=rejectedNames,MalformedWatched=failed,TutorialDungeons=TutorialCatalog.Layouts.Select(l=>l.Id).Order().ToArray(),PotionAck=S100LogBytes.Op143_Room3_12,PotionCategory=CharStore.CategoryRange(8474).ToString(),PotionDurability=RepairCatalog.MaxDurability(8474),EmptyFlags=fixture.Store.GetAccountTutorialFlags("")};
    }
}
