using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeMythLightFd72Network
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal static async Task<object> Read(AppConfig config,CharStore store,FileLog log,string connection,string owner,string password,string mac,bool repairOnly=false)
    {
        owner+="_tcp";
        if(!store.CreateAccount(owner,password))throw new InvalidOperationException("Fresh isolated TCP account required");
        var main=store.CreateCharacter(owner,"光网",0,0,0)??throw new InvalidOperationException("Unique TCP main required");
        var sibling=store.CreateCharacter(owner,"光网副角",0,1,0)??throw new InvalidOperationException("Unique TCP sibling required");
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        CharRow Save(CharRow row,Action<JsonObject> change,int level){var state=JsonNode.Parse(row.StateJson)!.AsObject();change(state);return (CharRow?)commit.Invoke(store,[row,state.ToJsonString(),level])??throw new InvalidOperationException("Original TCP setup commit rejected");}
        Save(main,state=>{state["gold"]=3_000_000;state["cera"]=50000;state["tutorial_finished"]=true;state["inventory"]=new JsonArray(new JsonArray(121,490023249,8),new JsonArray(122,490023249,4),new JsonArray(363,3033,23));state["personal_cargo_items"]=new JsonArray(new JsonArray(0,6002,7));if(repairOnly){state["inventory"]!.AsArray().Insert(0,new JsonArray(65,490023249,3));state["inventory"]!.AsArray().Insert(1,new JsonArray(73,6002,7));state["sort_lock"]=new JsonObject{["73"]=6002};}},60);
        var created=store.CreateAccountCargo(store.FindCharacter(main.Id)!)??throw new InvalidOperationException("Original TCP warehouse creation required");
        var upgraded=store.UpgradeAccountCargo(created)??throw new InvalidOperationException("Original TCP warehouse upgrade required");
        if(store.AccountCargoCapacity(owner)!=8||CharStore.GetGold(upgraded)!=900000)throw new InvalidOperationException("Original TCP paid warehouse qualification required");
        Save(store.FindCharacter(sibling.Id)!,state=>state["inventory"]=new JsonArray(new JsonArray(121,490023249,2),new JsonArray(363,3033,23)),1);
        using var sql=new MySqlConnection(connection);sql.Open();
        object Checkpoint(){
            JsonArray Rows(string table){using var q=new MySqlCommand("SELECT snapshot_json FROM "+table+" ORDER BY ordinal_value",sql);using var r=q.ExecuteReader();var result=new JsonArray();while(r.Read())result.Add(JsonNode.Parse(r.GetString(0)));return result;}
            var documents=new JsonArray();using(var q=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))using(var r=q.ExecuteReader())while(r.Read())documents.Add(new JsonObject{["Key"]=r.GetString(0),["Revision"]=r.GetInt64(1),["Payload"]=JsonNode.Parse(r.GetString(2))});
            long revision;JsonNode globals;using(var q=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql))using(var r=q.ExecuteReader()){r.Read();revision=r.GetInt64(0);globals=JsonNode.Parse(r.GetString(1))!;}
            return new{Revision=revision,Globals=globals,Accounts=Rows("cn100_accounts"),Rows=Rows("cn100_characters"),Documents=documents};
        }
        var fixedProperty=typeof(CharRow).GetProperty("FixedMaterialRevision",BindingFlags.Instance|BindingFlags.Public|BindingFlags.NonPublic)!;
        object[] Cache(GameSession session)=>session.Roster.Select(row=>(object)new{Row=JsonSerializer.SerializeToElement(row),FixedRevision=fixedProperty.GetValue(row)}).ToArray();
        var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
        long initialNow=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var initial=Checkpoint();
        var login=(ValueTuple<int,object>)typeof(AuthHttpHost).GetMethod("Login",Private)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac}),null])!;
        if(login.Item1!=200||!JsonSerializer.SerializeToElement(login.Item2).GetProperty("ok").GetBoolean())throw new InvalidOperationException("Original HTTP login rejected");
        var game=new GameServer(config,store,log,pending);using var stream=new MemoryStream();
        if((bool)typeof(GameServer).GetMethod("BattlePassOpen",BindingFlags.Instance|BindingFlags.NonPublic)!.Invoke(game,null)!)throw new InvalidOperationException("Factory-closed pass scope required; no activity override applied");
        var session=new GameSession{Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
        var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
        async Task<(byte[][] Frames,string? Error)> Call(ushort opcode,byte[] body){
            stream.SetLength(0);stream.Position=0;string? error=null;
            try{await(Task)dispatch.Invoke(game,[stream,session,"myth-light-fd72-tcp",opcode,body])!;}
            catch(Exception failure){error=(failure is TargetInvocationException invocation?invocation.InnerException:failure)!.GetType().Name;}
            stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return(frames.ToArray(),error);
        }
        async Task Barrier(bool selected){var before=JsonSerializer.SerializeToNode(Checkpoint());var result=await Call(637,[]);byte[] body=selected?[0,1,0]:[1,0];if(result.Error!=null||result.Frames.Length!=1||result.Frames[0][0]!=1||BitConverter.ToUInt16(result.Frames[0],1)!=637||!result.Frames[0].AsSpan(16).SequenceEqual(body)||!JsonNode.DeepEquals(before,JsonSerializer.SerializeToNode(Checkpoint())))throw new InvalidOperationException("Original read-only C637 barrier changed");}
        if(repairOnly){
            // The production HandleAsync sends this original greeting before
            // authentication; include it when comparing full transport headers.
            var field=typeof(GameServer).GetField("_peerCounter",Private)!;
            int peer=(int)field.GetValue(game)!+1;field.SetValue(game,peer);session.Peer=peer;
            var channel=typeof(GameServer).GetMethod("LoginChannelType",BindingFlags.Instance|BindingFlags.Static|BindingFlags.NonPublic)!;
            var channelType=channel.Invoke(channel.IsStatic?null:game,[session]);
            var body=(byte[])typeof(Packets).GetMethod("LoginBody",BindingFlags.Static|BindingFlags.Public)!.Invoke(null,[peer,config.PublicAddress,config.RelayPort,channelType])!;
            await(Task)typeof(GameServer).GetMethod("SendAsync",Private)!.Invoke(game,[stream,session,(byte)1,(ushort)1,body,"login54-connect",false])!;
        }
        var confirmation=await Call(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray());if(confirmation.Error!=null||!session.Authed)throw new InvalidOperationException("Original C585 confirmation failed");
        var roster=await Call(8,[]);if(roster.Error!=null)throw new InvalidOperationException("Original C8 failed");await Barrier(false);var afterRoster=Checkpoint();
        var entry=await Call(4,[0,0]);if(entry.Error!=null||session.Phase!="Town"||session.Selected?.Id!=main.Id)throw new InvalidOperationException("Original C4 failed");await Barrier(true);var afterEntry=Checkpoint();
        var aradText=JsonSerializer.SerializeToNode(afterEntry)!["Globals"]!["AdventureAccounts"]![owner]!["AradState"]!.GetValue<string>();var campaign=JsonNode.Parse(aradText)!["Campaign"]!;
        var entryEntropy=new{LimitRegion=campaign["LimitRegion"]!.GetValue<int>(),DailyAttributes=campaign["DailyAttributes"]!.DeepClone(),Formation=campaign["Formation"]!.DeepClone()};
        if(repairOnly){
            long deselectNow=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var deselect=await Call(7,[]);if(deselect.Error!=null)throw new InvalidOperationException("Original repair C7 failed");await Barrier(false);var afterDeselect=Checkpoint();
            long reselectNow=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var reselect=await Call(4,[0,0]);if(reselect.Error!=null)throw new InvalidOperationException("Original repair reselect failed");await Barrier(true);var afterReselect=Checkpoint();
            typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);var repairAfterClose=Checkpoint();
            Console.WriteLine("CSHARP_MYTH_LIGHT_REPAIR_FD72_TCP_SOURCE_PASS selections=2");
            return new{Owner=owner,InitialNowMillis=initialNow,Initial=initial,AfterRoster=afterRoster,AfterEntry=afterEntry,EntryEntropy=entryEntropy,EntryFrames=entry.Frames,DeselectNowMillis=deselectNow,DeselectFrames=deselect.Frames,AfterDeselect=afterDeselect,ReselectNowMillis=reselectNow,ReselectFrames=reselect.Frames,AfterReselect=afterReselect,AfterClose=repairAfterClose};
        }
        var cases=new List<object>();
        byte[] Body(long item,bool deposit,int count,int from,int target,int custody=12,uint second=0){var body=new byte[28];body[0]=(byte)(deposit?0:custody);BitConverter.GetBytes((ushort)from).CopyTo(body,1);BitConverter.GetBytes((uint)item).CopyTo(body,3);BitConverter.GetBytes((uint)count).CopyTo(body,7);body[11]=(byte)(deposit?custody:0);BitConverter.GetBytes((ushort)target).CopyTo(body,12);BitConverter.GetBytes(second).CopyTo(body,14);return body;}
        async Task Check(string name,long item,bool deposit,int quantity,bool expected,int from=121,int target=0,bool resync=false,string? external=null,bool reselect=false,int? selection=null,int custody=12,uint second=0){
            Console.WriteLine("MYTH_LIGHT_FD72_TCP_CASE "+name);
            if(reselect){if((await Call(7,[])).Error!=null)throw new InvalidOperationException("Original C7 failed");await Barrier(false);if((await Call(4,[0,0])).Error!=null)throw new InvalidOperationException("Original reselect failed");await Barrier(true);}
            if(selection.HasValue){if((await Call(4,[(byte)selection.Value,0])).Error!=null)throw new InvalidOperationException("Original sibling selection failed");await Barrier(true);}
            long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var beforeExternal=Checkpoint();var steps=new List<object>();
            if(external=="sibling"){
                Save(store.FindCharacter(sibling.Id)!,state=>state["inventory"]!.AsArray().Add(new JsonArray(70,6002,7)),2);steps.Add(new{Kind="sibling",Character=sibling.Id,Delta=0,After=Checkpoint()});
            }else if(external=="fixed")foreach(int delta in new[]{1,-1}){
                Save(store.FindCharacter(sibling.Id)!,state=>{var row=state["inventory"]!.AsArray().First(row=>row![0]!.GetValue<int>()==363)!;row[2]=row[2]!.GetValue<long>()+delta;},store.FindCharacter(sibling.Id)!.Level);steps.Add(new{Kind="fixed",Character=sibling.Id,Delta=delta,After=Checkpoint()});
            }else if(external=="gold"){
                Save(store.FindCharacter(main.Id)!,state=>state["gold"]=state["gold"]!.GetValue<long>()+1,store.FindCharacter(main.Id)!.Level);steps.Add(new{Kind="gold",Character=main.Id,Delta=1,After=Checkpoint()});
            }else if(external=="header"){var fresh=store.FindCharacter(main.Id)!;var advanced=(CharRow?)commit.Invoke(store,[fresh,fresh.StateJson,61])??throw new InvalidOperationException("Original level-only setup rejected");if(advanced.Level!=61||session.Selected!.Level!=60||advanced.StateJson!=session.Selected.StateJson)throw new InvalidOperationException("Original old header raw-equal witness required");steps.Add(new{Kind="header",Character=main.Id,Level=61,After=Checkpoint()});
            }
            int current=session.Selected!.Id;
            var currentBefore=JsonSerializer.SerializeToElement(store.FindCharacter(current));var cacheBefore=Cache(session);var selected=JsonSerializer.SerializeToElement(session.Selected);bool rawMatches=store.FindCharacter(current)!.StateJson==session.Selected!.StateJson;
            var oldToken=fixedProperty.GetValue(session.Selected);var freshToken=fixedProperty.GetValue(store.FindCharacter(current));
            if(external=="fixed"&&(!rawMatches||Equals(oldToken,freshToken)))throw new InvalidOperationException("Original hidden stale-token witness missing");
            if(external=="gold"&&rawMatches)throw new InvalidOperationException("Original stale raw wallet witness missing");
            var before=Checkpoint();var call=await Call(19,Body(item,deposit,quantity,from,target,custody,second));var after=Checkpoint();
            if(call.Error!=null)throw new InvalidOperationException("Original C64 dispatch error boundary changed");
            var acks=call.Frames.Where(frame=>frame[0]==1&&BitConverter.ToUInt16(frame,1)==19).ToArray();if(acks.Length!=1||acks[0][16]!=(expected?1:0)||call.Frames.Length!=(expected?(custody==0?2:3):resync?3:1))throw new InvalidOperationException("Original box TCP outcome changed");
            var beforeView=JsonSerializer.SerializeToNode(before)!;var afterView=JsonSerializer.SerializeToNode(after)!;
            if(afterView["Revision"]!.GetValue<long>()!=beforeView["Revision"]!.GetValue<long>()+(expected?1:0)||!expected&&!JsonNode.DeepEquals(beforeView,afterView))throw new InvalidOperationException("Original TCP purchase persistence changed");
            var cacheAfter=Cache(session);for(int index=0;index<cacheBefore.Length;index++){var previous=JsonSerializer.SerializeToNode(cacheBefore[index])!;if(previous["Row"]!["Id"]!.GetValue<int>()!=current&&!JsonNode.DeepEquals(previous,JsonSerializer.SerializeToNode(cacheAfter[index])))throw new InvalidOperationException("Original C64 changed a sibling cache entry");}
            cases.Add(new{Name=name,CurrentBefore=currentBefore,Item=item,Quantity=quantity,Resync=resync,Body=Body(item,deposit,quantity,from,target,custody,second),NowMillis=now,Reselect=reselect,Selection=selection,BeforeExternal=beforeExternal,ExternalSteps=steps,Before=before,After=after,Selected=selected,SelectedFixedRevision=oldToken,CurrentFixedRevision=freshToken,RawMatchesCurrent=rawMatches,CacheBefore=cacheBefore,CacheAfter=cacheAfter,Success=expected,Error=expected?(int?)null:2,Frames=call.Frames});
            await Barrier(true);
        }
        const long item=490023249;
        await Check("main-split",item,true,1,true,121,124,custody:0);
        await Check("main-drag-merge",item,true,0,true,122,124,custody:0,second:(uint)item);
        await Check("personal-deposit",item,true,1,true,121,1,custody:2);
        await Check("personal-withdraw",item,false,1,true,1,125,custody:2);
        await Check("deposit-first",item,true,1,true,external:"sibling");
        await Check("count-resync",item,true,99,false,resync:true);
        await Check("stale-hidden-version",item,true,1,false,external:"fixed");
        await Check("repeat-stale-hidden-version",item,true,1,false);
        await Check("reselect-fresh-deposit",item,true,1,true,reselect:true);
        await Check("stale-raw-wallet",item,true,1,false,external:"gold");
        await Check("old-header-level-rollback",item,true,1,true,external:"header",reselect:true);
        await Check("sibling-deposit",item,true,1,true,121,1,selection:1);
        typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);var afterClose=Checkpoint();
        Console.WriteLine("CSHARP_MYTH_LIGHT_FD72_TCP_SOURCE_PASS commands=12");
        return new{Owner=owner,InitialNowMillis=initialNow,Initial=initial,AfterRoster=afterRoster,AfterEntry=afterEntry,EntryEntropy=entryEntropy,Cases=cases,AfterClose=afterClose};
    }
}
