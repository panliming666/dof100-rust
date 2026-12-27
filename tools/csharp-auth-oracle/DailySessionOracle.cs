using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeDailySessionOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private static object File(CharStore store)=>typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;
    private static object Property(CharStore store,string key)=>File(store).GetType().GetProperty(key)!.GetValue(File(store))!;
    private static void Replace(CharStore store,CharRow row){var next=File(store).GetType().GetMethod("StageRoster")!.Invoke(File(store),null)!;next.GetType().GetProperty("Characters")!.SetValue(next,((List<CharRow>)Property(store,"Characters")).Select(role=>role.Id==row.Id?row:role).ToList());typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);}
    private static CharRow Physical(string connection,int id){using var db=new MySqlConnection(connection);db.Open();using var command=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id",db);command.Parameters.AddWithValue("@id",id);return JsonSerializer.Deserialize<CharRow>((string)command.ExecuteScalar()!)!;}
    private static CharRow[] Rows(string connection,CharStore store)=>((List<CharRow>)Property(store,"Characters")).Select(role=>Physical(connection,role.Id)).ToArray();
    private static (long Revision,JsonElement Globals) World(string connection){using var db=new MySqlConnection(connection);db.Open();using var command=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",db);using var r=command.ExecuteReader();if(!r.Read())throw new InvalidDataException();return(r.GetInt64(0),JsonSerializer.Deserialize<JsonElement>(r.GetString(1)));}
    private static void Fault(string connection,bool create){using var db=new MySqlConnection(connection);db.Open();using var command=new MySqlCommand(create?"CREATE TRIGGER source_daily_session_fail BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual pre-command daily world save rejected'":"DROP TRIGGER IF EXISTS source_daily_session_fail",db);command.ExecuteNonQuery();}
    private sealed class ObservedStream:MemoryStream {internal Action<byte[]>? Observe;public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){Observe?.Invoke(buffer.ToArray());return base.WriteAsync(buffer,token);}}
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype)
    {
        var cases=new List<object>();var refresh=typeof(GameServer).GetMethod("RefreshDailyFatigueAsync",Private)!;var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
        for(int variant=0;variant<16;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"daily-session-preview"));var store=fixture.Store;string preview=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;var row=NativeSelectionMutationsOracle.Seed(store,prototype,0);var state=JsonNode.Parse(row.StateJson)!.AsObject();state.Remove("town_rest_seconds");state["fatigue"]=12;state["fatigue_day"]=variant==2?CharStore.FatigueDay(DateTimeOffset.UtcNow):"20000101";state["level100_highest_mail_sent"]=true;
            if(variant==12)state["pc_room_inventory_day"]=CharStore.FatigueDay(DateTimeOffset.UtcNow);
            if(variant==13){state["quest_daily_day"]="20000101";uint daily=NativeFatigueOracle.DailyIds().First();state["completed_quests"]=new JsonArray(daily,daily,6404);}
            row=row with{StateJson=state.ToJsonString()};Replace(store,row);
            CharRow? target=null;if(variant==15){int slot=Enumerable.Range(0,16).First(value=>!store.ListCharacters(row.AccountId).Any(role=>role.Slot==value));var peer=store.CreateCharacter(row.AccountId,"前置日刷新角色",0,slot,1)??throw new InvalidOperationException("Actual daily target creation rejected");target=row with{Id=peer.Id,Slot=peer.Slot,Name=peer.Name};Replace(store,target);}
            row=store.ListCharacters(row.AccountId).Single(role=>role.Id==row.Id);var game=new GameServer(fixture.Config,store,log,new AuthPending());using var stream=new ObservedStream();var perks=variant==10?new SoloPerks(0,false):variant==11?new SoloPerks(1,false):SoloPerks.Legacy;var s=new GameSession{Authed=true,Account=variant==1?"daily-other-account":row.AccountId,Selected=variant==0?null:row,Roster=store.ListCharacters(row.AccountId),Phase=variant==4?"Dungeon":variant==5?"Roster":"Town",Town=38,Area=1,X=450,Y=234,Dir=5,Stream=stream,GamePort=10019,Perks=perks,PcRoomBuff=variant==8?0u:variant==9?1250u:1249u,IsLoopback=true};s.AcceptedQuests.AddRange(new uint[]{3146,3146});
            if(variant==6){var current=store.ListCharacters(row.AccountId).Single(role=>role.Id==row.Id);var newer=JsonNode.Parse(current.StateJson)!.AsObject();newer["gold"]=CharStore.GetGold(current)+1;var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;if(commit.Invoke(store,[current,newer.ToJsonString()])==null)throw new InvalidOperationException("Actual stale daily setup failed");}
            var input=Physical(preview,row.Id);var world=World(preview);var all=Rows(preview,store);var accounts=JsonSerializer.SerializeToElement(Property(store,"Accounts"));var account=accounts.EnumerateArray().Single(a=>a.GetProperty("Id").GetString()==row.AccountId);var selected=s.Selected;var runtime=NativeRoomLoadingOracle.View(s);var frames=new List<byte[]>();var captures=new List<object>();long started=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();ushort sequence=s.Seq;
            stream.Observe=frame=>{var observed=World(preview);captures.Add(new{Index=frames.Count,Revision=observed.Revision,Globals=observed.Globals,Selected=s.Selected,Runtime=NativeRoomLoadingOracle.View(s)});frames.Add(frame);};
            string? error=null;if(variant is 2 or 7)Fault(preview,true);
            try{await (Task)refresh.Invoke(game,[stream,s])!;}catch(Exception ex){error=(ex is TargetInvocationException call&&call.InnerException!=null?call.InnerException:ex).GetType().Name;}
            finally{stream.Observe=null;if(variant is 2 or 7)Fault(preview,false);}
            var after=World(preview);var final=Physical(preview,row.Id);var finalRows=Rows(preview,store);var finalSelected=s.Selected;var finalRuntime=NativeRoomLoadingOracle.View(s);var nextFrames=new List<byte[]>();object? nextSelected=null;object? nextRuntime=null;long? nextAckRevision=null;
            if(variant is 14 or 15){stream.Observe=frame=>{nextFrames.Add(frame);if(frame[0]==1&&BitConverter.ToUInt16(frame,1)==4)nextAckRevision=World(preview).Revision;};byte[] body=variant==14?new byte[]{255,255}:BitConverter.GetBytes(checked((ushort)s.Roster.FindIndex(role=>role.Id==target!.Id)));try{await(Task)dispatch.Invoke(game,[stream,s,"daily-pre-command-original-c4",(ushort)4,body])!;nextSelected=s.Selected;nextRuntime=NativeRoomLoadingOracle.View(s);}finally{stream.Observe=null;}}
            cases.Add(new{Name=$"daily-session-{variant}",Variant=variant,BeforeMillis=started,AfterMillis=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds(),InputSequence=sequence,Account=account,AllAccounts=accounts,AllCharacters=all,Input=input,InputRevision=world.Revision,InputGlobals=world.Globals,InputRoster=all.Where(role=>role.AccountId==row.AccountId).OrderBy(role=>role.Slot).ToArray(),InputSelected=selected,InputRuntime=runtime,Owner=s.Account,RoomType=perks.RoomType,HasRewardGrade=perks.HasRewardGrade,perks.Epic,FaultInjected=variant==7,ZeroWriteTrap=variant==2,Captures=captures,Frames=frames.ToArray(),Final=final,AfterCharacters=finalRows,AfterRevision=after.Revision,AfterGlobals=after.Globals,FinalSelected=finalSelected,Runtime=finalRuntime,NextFrames=nextFrames.ToArray(),NextSelected=nextSelected,NextRuntime=nextRuntime,NextAckRevision=nextAckRevision,Target=target,Error=error});
            s.Stream=null;unregister.Invoke(game,[s]);
        }
        Console.WriteLine($"CSHARP_DAILY_SESSION_SOURCE_PASS cases={cases.Count} pre-command=original-method same-day=world-trigger-zero-write stale+failure=null-CAS old-selected=before-C4-indexing");
        return new{SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Cases=cases};
    }
}
