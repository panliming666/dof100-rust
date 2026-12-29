using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeGoldContractNetwork
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal static async Task<object> Read(AppConfig config,CharStore store,FileLog log,string connection,string owner,string password,string mac)
    {
        owner+="_tcp";
        if(!store.CreateAccount(owner,password))throw new InvalidOperationException("Fresh isolated TCP account required");
        var main=store.CreateCharacter(owner,"契约网络",0,0,0)??throw new InvalidOperationException("Unique TCP main required");
        var sibling=store.CreateCharacter(owner,"契约同户",0,1,0)??throw new InvalidOperationException("Unique TCP sibling required");
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        CharRow Save(CharRow row,Action<JsonObject> change,int level){var state=JsonNode.Parse(row.StateJson)!.AsObject();change(state);return (CharRow?)commit.Invoke(store,[row,state.ToJsonString(),level])??throw new InvalidOperationException("Original TCP setup commit rejected");}
        Save(main,state=>{state["gold"]=300000000;state["cera"]=99;state["tutorial_finished"]=true;state["inventory"]!.AsArray().Add(new JsonArray(363,3033,23));},60);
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
        var session=new GameSession{Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
        var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
        async Task<(byte[][] Frames,string? Error)> Call(ushort opcode,byte[] body){
            stream.SetLength(0);stream.Position=0;string? error=null;
            try{await(Task)dispatch.Invoke(game,[stream,session,"gold-contract-tcp",opcode,body])!;}
            catch(Exception failure){error=(failure is TargetInvocationException invocation?invocation.InnerException:failure)!.GetType().Name;}
            stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return(frames.ToArray(),error);
        }
        async Task Barrier(bool selected){var before=JsonSerializer.SerializeToNode(Checkpoint());var result=await Call(637,[]);byte[] body=selected?[0,1,0]:[1,0];if(result.Error!=null||result.Frames.Length!=1||result.Frames[0][0]!=1||BitConverter.ToUInt16(result.Frames[0],1)!=637||!result.Frames[0].AsSpan(16).SequenceEqual(body)||!JsonNode.DeepEquals(before,JsonSerializer.SerializeToNode(Checkpoint())))throw new InvalidOperationException("Original read-only C637 barrier changed");}
        var confirmation=await Call(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray());if(confirmation.Error!=null||!session.Authed)throw new InvalidOperationException("Original C585 confirmation failed");
        var roster=await Call(8,[]);if(roster.Error!=null)throw new InvalidOperationException("Original C8 failed");await Barrier(false);var afterRoster=Checkpoint();
        var entry=await Call(4,[0,0]);if(entry.Error!=null||session.Phase!="Town"||session.Selected?.Id!=main.Id)throw new InvalidOperationException("Original C4 failed");await Barrier(true);var afterEntry=Checkpoint();
        var aradText=JsonSerializer.SerializeToNode(afterEntry)!["Globals"]!["AdventureAccounts"]![owner]!["AradState"]!.GetValue<string>();var campaign=JsonNode.Parse(aradText)!["Campaign"]!;
        var entryEntropy=new{LimitRegion=campaign["LimitRegion"]!.GetValue<int>(),DailyAttributes=campaign["DailyAttributes"]!.DeepClone(),Formation=campaign["Formation"]!.DeepClone()};
        var cases=new List<object>();
        byte[] Body(uint product,int quantity){var body=new byte[4+15*quantity];body[2]=(byte)quantity;for(int index=0;index<quantity;index++)BitConverter.GetBytes(product).CopyTo(body,7+15*index);return body;}
        async Task Check(string name,uint product,int quantity,bool expected,string? external=null,bool reselect=false,bool late=false){
            Console.WriteLine("GOLD_CONTRACT_TCP_CASE "+name);
            if(reselect){if((await Call(7,[])).Error!=null)throw new InvalidOperationException("Original C7 failed");await Barrier(false);if((await Call(4,[0,0])).Error!=null)throw new InvalidOperationException("Original reselect failed");await Barrier(true);}
            long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var beforeExternal=Checkpoint();var steps=new List<object>();
            if(external=="sibling"){
                Save(store.FindCharacter(sibling.Id)!,state=>state["inventory"]!.AsArray().Add(new JsonArray(65,6002,7)),2);steps.Add(new{Kind="sibling",Character=sibling.Id,Delta=0,After=Checkpoint()});
            }else if(external=="fixed")foreach(int delta in new[]{1,-1}){
                Save(store.FindCharacter(sibling.Id)!,state=>{var row=state["inventory"]!.AsArray().First(row=>row![0]!.GetValue<int>()==363)!;row[2]=row[2]!.GetValue<long>()+delta;},store.FindCharacter(sibling.Id)!.Level);steps.Add(new{Kind="fixed",Character=sibling.Id,Delta=delta,After=Checkpoint()});
            }else if(external=="gold"){
                Save(store.FindCharacter(main.Id)!,state=>state["gold"]=state["gold"]!.GetValue<long>()+1,store.FindCharacter(main.Id)!.Level);steps.Add(new{Kind="gold",Character=main.Id,Delta=1,After=Checkpoint()});
            }else if(external=="pc-null"){
                var file=typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;var next=file.GetType().GetMethod("StageRoster",BindingFlags.Instance|BindingFlags.Public|BindingFlags.NonPublic)!.Invoke(file,null)!;next.GetType().GetProperty("PcRoomClaims")!.SetValue(next,null);
                typeof(CharStore).GetMethods(Private).Single(method=>method.Name=="SaveFile"&&method.GetParameters().Length==1&&method.GetParameters()[0].ParameterType==next.GetType()).Invoke(store,[next]);steps.Add(new{Kind="pc-null",Character=main.Id,Delta=0,After=Checkpoint()});
            }
            var cacheBefore=Cache(session);var selected=JsonSerializer.SerializeToElement(session.Selected);bool rawMatches=store.FindCharacter(main.Id)!.StateJson==session.Selected!.StateJson;
            var oldToken=fixedProperty.GetValue(session.Selected);var freshToken=fixedProperty.GetValue(store.FindCharacter(main.Id));
            if(external=="fixed"&&(!rawMatches||Equals(oldToken,freshToken)))throw new InvalidOperationException("Original hidden stale-token witness missing");
            if(external=="gold"&&rawMatches)throw new InvalidOperationException("Original stale raw wallet witness missing");
            var before=Checkpoint();long start=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var call=await Call(64,Body(product,quantity));long end=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var after=Checkpoint();
            if(call.Error!=(late?"NullReferenceException":null))throw new InvalidOperationException("Original C64 dispatch error boundary changed");
            var acks=call.Frames.Where(frame=>frame[0]==1&&BitConverter.ToUInt16(frame,1)==64).ToArray();if(acks.Length!=(expected?quantity:1)||acks.Any(frame=>frame[16]!=(expected?1:0)))throw new InvalidOperationException("Original TCP purchase outcome changed");
            var beforeView=JsonSerializer.SerializeToNode(before)!;var afterView=JsonSerializer.SerializeToNode(after)!;
            if(afterView["Revision"]!.GetValue<long>()!=beforeView["Revision"]!.GetValue<long>()+(expected?1:0)||!expected&&!JsonNode.DeepEquals(beforeView,afterView))throw new InvalidOperationException("Original TCP purchase persistence changed");
            long commitNow=start,publishNow=start;
            if(expected){var rule=PremiumContracts.Rules[CharStore.GoldContract(product).Item];long prior=beforeView["Globals"]!["PremiumExpirations"]?[owner]?[rule.Type.ToString()]?.GetValue<long>()??0;long expiry=afterView["Globals"]!["PremiumExpirations"]![owner]![rule.Type.ToString()]!.GetValue<long>();if(prior<=start)commitNow=expiry-rule.Seconds*quantity;var premium=call.Frames.Single(frame=>frame[0]==0&&BitConverter.ToUInt16(frame,1)==1755);for(int index=0;index<premium[16];index++)if(premium[17+9*index]==rule.Type)publishNow=expiry-checked((long)BitConverter.ToUInt64(premium,18+9*index));if(commitNow<start||commitNow>end||publishNow<start||publishNow>end)throw new InvalidOperationException("Original TCP sampled clock outside dispatch bounds");}
            var cacheAfter=Cache(session);for(int index=0;index<cacheBefore.Length;index++){var previous=JsonSerializer.SerializeToNode(cacheBefore[index])!;if(previous["Row"]!["Id"]!.GetValue<int>()!=main.Id&&!JsonNode.DeepEquals(previous,JsonSerializer.SerializeToNode(cacheAfter[index])))throw new InvalidOperationException("Original C64 changed a sibling cache entry");}
            cases.Add(new{Name=name,Product=product,Quantity=quantity,Body=Body(product,quantity),NowMillis=now,Reselect=reselect,BeforeExternal=beforeExternal,ExternalSteps=steps,Before=before,After=after,Selected=selected,SelectedFixedRevision=oldToken,CurrentFixedRevision=freshToken,RawMatchesCurrent=rawMatches,CacheBefore=cacheBefore,CacheAfter=cacheAfter,CommitNow=commitNow,PublishNow=publishNow,Success=expected,Late=late,Error=call.Error,Frames=call.Frames});
            if(!late)await Barrier(true);
        }
        await Check("purchase-one",105770,1,true,external:"sibling");
        await Check("repeat-purchase",105770,1,true);
        await Check("purchase-three",105771,3,true);
        await Check("stale-hidden-version",105772,1,false,external:"fixed");
        await Check("repeat-stale-hidden-version",105772,1,false);
        await Check("reselect-current-purchase",105772,1,true,reselect:true);
        await Check("stale-raw-wallet",105770,1,false,external:"gold");
        await Check("reselect-raw-wallet",105770,1,true,reselect:true);
        await Check("late-pc-publication",105770,1,true,external:"pc-null",late:true);
        typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);var afterClose=Checkpoint();
        Console.WriteLine("CSHARP_GOLD_CONTRACT_TCP_SOURCE_PASS commands=9");
        return new{Owner=owner,InitialNowMillis=initialNow,Initial=initial,AfterRoster=afterRoster,AfterEntry=afterEntry,EntryEntropy=entryEntropy,Cases=cases,AfterClose=afterClose};
    }
}
