using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeOrdinaryThreePickupOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal const int Count=28;
    private static JsonElement World(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",db);return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);}
    private static CharRow Physical(string connection,int id){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id",db);cmd.Parameters.AddWithValue("id",id);return JsonSerializer.Deserialize<CharRow>((string)cmd.ExecuteScalar()!)!;}
    private static JsonElement? Mailbox(CharStore store){var data=store.ReadNativeDocument("auction-mailbox");return data==null?null:JsonSerializer.Deserialize<JsonElement>(data);}
    private static async Task<byte[][]> Frames(MemoryStream stream){stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();}
    private static void Fault(string connection,bool add){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand(add?"CREATE TRIGGER ordinary_pickup_world_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='ordinary pickup rollback proof'":"DROP TRIGGER IF EXISTS ordinary_pickup_world_fault",db);cmd.ExecuteNonQuery();}
    internal static CharRow Seed(CharStore store,CharRow prototype,int variant){
        if(variant is <0 or >=Count)throw new ArgumentOutOfRangeException(nameof(variant));
        var row=NativeOrdinaryThreeCombatOracle.Seed(store,prototype,6);var state=JsonNode.Parse(row.StateJson)!.AsObject();state["inventory"]=new JsonArray();state["gold"]=0;state["cera"]=123;state.Remove("talisman_inventory");state.Remove("dungeon_reward_receipts");state.Remove("title_actions");
        return(CharRow?)typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString()])??throw new InvalidDataException("Original ordinary pickup seed rejected");
    }
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype){
        var metadata=JsonSerializer.SerializeToElement(NativeOrdinaryThreeCombatOracle.Metadata());var items=metadata.GetProperty("Items").EnumerateArray().ToArray();long gear=items.First(i=>i.GetProperty("Equipment").GetBoolean()&&i.GetProperty("Rarity").GetInt32()==0&&i.GetProperty("WornSlot").GetInt32()!=17).GetProperty("Item").GetInt64();
        var cases=new List<object>();var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;var visible=typeof(GameServer).GetMethod("VisibleTogether",Private)!;
        for(int variant=0;variant<Count;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"ordinary-three-pickup-preview"));var seed=Seed(fixture.Store,prototype,variant);string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new MemoryStream();var s=new GameSession{Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            async Task<byte[][]> Call(ushort op,byte[] body){stream.SetLength(0);stream.Position=0;await(Task)dispatch.Invoke(game,[stream,s,"ordinary-three-pickup-source",op,body])!;return await Frames(stream);}
            CharRow Setup(Action<JsonObject> change){var state=JsonNode.Parse(s.Selected!.StateJson)!.AsObject();change(state);var row=(CharRow?)commit.Invoke(fixture.Store,[fixture.Store.FindCharacter(seed.Id),state.ToJsonString()])??throw new InvalidDataException($"Original pickup setup {variant} rejected");s.Selected=row;s.AcceptedQuests=CharStore.GetAcceptedQuests(row);return row;}
            async Task<object> Pick(string name,byte[] body,bool storeOk=true){var row=s.Selected!;var physical=Physical(sql,seed.Id);var world=World(sql);var before=NativeRoomLoadingOracle.View(s);var mailbox=Mailbox(fixture.Store);long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();bool owns=(bool)current.Invoke(game,[s])!;bool journey=(bool)visible.Invoke(game,[new ushort[]{389}])!;var rules=JsonSerializer.SerializeToElement(fixture.Store.OperatingRules().Pickup);
                stream.SetLength(0);stream.Position=0;var args=new object?[core.GetParameters().Length];args[0]=stream;args[1]=s;args[2]="ordinary-three-pickup-core";args[3]=(ushort)43;args[4]=body;await(Task)core.Invoke(game,args)!;
                return new{Name=name,Body=body,Now=now,ClockAfter=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Row=row,PhysicalBeforeRow=physical,PhysicalAfterRow=Physical(sql,seed.Id),SelectedAfter=s.Selected,BeforeWorld=world,AfterWorld=World(sql),BeforeRuntime=before,AfterRuntime=NativeRoomLoadingOracle.View(s),CurrentOwner=owns,JourneyVisible=journey,PickupRules=rules,StoreOk=storeOk,MailboxBefore=mailbox,MailboxAfter=Mailbox(fixture.Store),Frames=await Frames(stream)};
            }
            try{
                var selection=await Call(4,BitConverter.GetBytes(checked((ushort)s.Roster.FindIndex(r=>r.Id==seed.Id))));s.Phase="Town";s.Town=38;s.Area=2;s.X=300;s.Y=250;s.Dir=5;var entry=await Call(16,[3,0,0,0,0]);var loading=await Call(37,[]);
                var commands=new List<object>();long item=variant switch{1 or 15 or 16 or 24=>0,2 or 10 or 11 or 12 or 23 or 25=>gear,3=>3030,4=>3619,5=>10149045,_=>6002};long count=variant==24?7:item==0?44:1;uint key=202000;ushort scene=2000;
                Setup(state=>{
                    if(variant==6)state["inventory"]=new JsonArray(new JsonArray(65,6002,1));
                    if(variant==7)state["inventory"]=new JsonArray(new JsonArray(65,6002,int.MaxValue));
                    if(variant==8){state["inventory"]=new JsonArray(new JsonArray(65,6002,1));state["inventory_locks"]=new JsonObject{{"65",false}};}
                    if(variant==9)state["inventory"]=new JsonArray(Enumerable.Range(65,32).Concat(Enumerable.Range(3,6)).Select(slot=>(JsonNode)new JsonArray(slot,6004,1000)).ToArray());
                    if(variant is 10 or 11){state["inventory"]=new JsonArray(Enumerable.Range(9,32).Select(slot=>(JsonNode)new JsonArray(slot,gear,1)).ToArray());if(variant==11)state["inventory_expansion_stage"]=1;}
                    if(variant==12){state["inventory_locks"]=new JsonObject{{"9",false},{"10",false}};state["unsealed"]=new JsonObject{{"11",JsonSerializer.SerializeToNode(new{count=1,ids=new[]{1},w1=new[]{2},w2=new[]{3}})}};state["durability"]=new JsonObject{{"11",2}};state["equipment_craft"]=new JsonObject{{"11",new JsonObject{{"Item",gear},{"Upgrade",3}}}};state["change_ability"]=new JsonObject{{"11",new JsonArray(1,2)}};}
                    if(variant==13)state["talisman_inventory"]=new JsonArray(new JsonObject{{"Slot",2},{"Item",1},{"Sockets","AAEC"},{"Extra",true}},null);
                    if(variant is 14 or 15)state["dungeon_reward_receipts"]=new JsonObject{{$"pickup:{s.DungeonEnteredAt.UtcTicks}:{key}",variant==14}};
                    if(variant==16)state["gold"]=int.MaxValue;
                    if(variant==23)state["title_actions"]=new JsonObject{{"6542",99}};
                    if(variant==24)state["title_actions"]=new JsonObject{{"6541",9}};
                    if(variant==25){state["completed_quests"]=new JsonArray(6542);state["title_actions"]=new JsonObject{{"6542",0}};}
                    if(variant==26)state["inventory"]=new JsonArray(new JsonArray(65,6002,1),new JsonArray(65,6002,2));
                    if(variant==27)state["inventory"]=new JsonArray(new JsonArray(121,3030,1),new JsonArray(121,3030,2));
                });
                s.GroundDrops[key]=new(key,scene,item,count,s.MapId);
                if(variant==19)s.Phase="Town";if(variant==20)s.GroundDrops[key]=s.GroundDrops[key] with{Map=58549};
                if(variant==22){var state=JsonNode.Parse(s.Selected!.StateJson)!.AsObject();state["gold"]=1;if(commit.Invoke(fixture.Store,[fixture.Store.FindCharacter(seed.Id),state.ToJsonString()])==null)throw new InvalidDataException("Original pickup stale setup rejected");}
                var request=variant==17?new byte[3]:BitConverter.GetBytes(variant==18?999999u:key);
                if(variant==21)Fault(sql,true);try{commands.Add(await Pick($"ordinary-pickup-{variant}-first",request,variant is not(21 or 22)));}finally{if(variant==21)Fault(sql,false);}
                if(variant==22){s.Selected=fixture.Store.FindCharacter(seed.Id)!;s.AcceptedQuests=CharStore.GetAcceptedQuests(s.Selected);}commands.Add(await Pick($"ordinary-pickup-{variant}-repeat-or-retry",request));
                if(variant==0){foreach(var rule in items){long found=rule.GetProperty("Item").GetInt64();if(found==6002)continue;Setup(state=>{state["inventory"]=new JsonArray();state.Remove("equipment_lock");state.Remove("inventory_locks");state.Remove("sort_lock");});key++;scene++;s.GroundDrops[key]=new(key,scene,found,1,s.MapId);commands.Add(await Pick($"ordinary-pickup-item-{found}",BitConverter.GetBytes(key)));commands.Add(await Pick($"ordinary-pickup-item-{found}-repeat",BitConverter.GetBytes(key)));}}
                cases.Add(new{Name=$"ordinary-pickup-family-{variant}",Variant=variant,SelectionFrames=selection,EntryFrames=entry,LoadingFrames=loading,Commands=commands});
            }finally{s.Stream=null;unregister.Invoke(game,[s]);}
        }
        Console.WriteLine($"CSHARP_ORDINARY3_PICKUP_SOURCE_PASS families={cases.Count} item-rules={items.Length} source-receipts=presence original-bag=true rollback=true");return new{Items=items,Cases=cases};
    }
}
