using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeEliteDeploymentOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private static object File(CharStore store)=>typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;
    private static object Property(CharStore store,string name)=>File(store).GetType().GetProperty(name)!.GetValue(File(store))!;
    private static JsonElement World(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",db);return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);}
    private static object? Dark(GameSession session){if(session.DarkRun is not {} run)return null;return new{run.Floor,SourceDungeon=run.Source.Dungeon,FirstMap=run.Route.First,run.Character,CheckedDeployment=(bool)run.GetType().GetField("checkedDeployment",Private)!.GetValue(run)!,Deployed=run.GetType().GetField("deployed",Private)!.GetValue(run)};}
    private static CharRow Career(CharRow prototype,int job,int level){var row=NativeAppearanceOracle.Row(prototype with{Job=job,Level=level},0);var state=JsonNode.Parse(row.StateJson)!.AsObject();state["job"]=job;state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);state["grow_type"]=0x21;state["tutorial_finished"]=true;return row with{StateJson=state.ToJsonString()};}
    private sealed record NotificationResult(EliteParty[]? Parties,byte[]? Body,bool Rejected);
    private static NotificationResult Notification(CharStore store,string owner){EliteParty[]? parties=null;try{parties=store.EliteParties(owner);return new(parties,EliteParty.Notification(parties),false);}catch(Exception error)when(error is NullReferenceException or ArgumentException or JsonException){return new(parties,null,true);}}
    internal static object Read(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();
        for(int variant=0;variant<39;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"elite-deployment-preview"));var store=fixture.Store;var preview=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var rows=((List<CharRow>)Property(store,"Characters")).ToList();var owner=Career(rows.Single(r=>r.Id==prototype.Id),0,100);var friends=new List<CharRow>();
            for(int index=1;index<=3;index++){int slot=Enumerable.Range(0,16).First(slot=>!rows.Any(r=>r.AccountId==owner.AccountId&&r.Slot==slot));var row=store.CreateCharacter(owner.AccountId,$"精锐源{index}",index,slot,1)??throw new InvalidOperationException("Source elite fixture character creation failed");rows=((List<CharRow>)Property(store,"Characters")).ToList();friends.Add(Career(row,index,100));}
            if(variant==15)friends[2]=Career(friends[2],3,99);if(variant==16)friends[2]=Career(friends[2],1,100);
            rows=rows.Select(r=>r.Id==owner.Id?owner:friends.FirstOrDefault(f=>f.Id==r.Id)??r).ToList();
            var members=friends.Select(r=>(EliteMember?)new EliteMember(r.Id,new[]{101,202})).ToArray();var saved=new EliteParty(1,members);var second=new EliteParty(2,new EliteMember?[3]);int today=CharStore.AdventureServiceDay();
            var deployed=new Dictionary<int,int>();if(variant is 1 or 2)deployed[friends[0].Id]=2;if(variant is 3 or 25)foreach(var member in friends)deployed[member.Id]=variant==3?1:2;
            if(variant==13)members[0]=new(owner.Id,[101]);if(variant==14)members[0]=new(int.MaxValue,[101]);
            if(variant==17){second=new(2,[members[0],members[1],members[2]]);saved=new(1,[members[0],null,null]);}
            if(variant==20)members=members.Select(m=>m with{Skills=null!}).ToArray();
            if(variant==21)members=members.Concat(new EliteMember?[]{null,new(int.MaxValue,[])}).ToArray();
            saved=variant==17?saved:new(1,members);
            var groups=new JsonObject();if(variant==19){groups["2"]=JsonSerializer.SerializeToNode(second);groups["1"]=JsonSerializer.SerializeToNode(saved);}else{groups["1"]=JsonSerializer.SerializeToNode(saved);groups["2"]=JsonSerializer.SerializeToNode(second);}
            if(variant==18)groups["99"]=null;
            var state=new JsonObject{["Groups"]=groups,["Day"]=variant is 1 or 24?today-1:variant is 2 or 25?today+7:today,["Deployed"]=JsonSerializer.SerializeToNode(deployed)};
            if(variant==24)state["Groups"]=new JsonObject();if(variant==27)state["Groups"]!["1"]!["Members"]=null;if(variant==28)state["Groups"]=null;if(variant==29)state["Deployed"]=null;
            if(variant==36){state["Groups"]!.AsObject().Remove("1");state["Groups"]!["01"]=JsonSerializer.SerializeToNode(saved);}
            if(variant==37)state["Groups"]!["01"]=JsonSerializer.SerializeToNode(saved with{Members=[members[0],null,members[2]]});
            if(variant==38)state["Deployed"]=new JsonObject{["000"+friends[0].Id]=2,[friends[0].Id.ToString()]=1};
            string text=variant==22?"":variant==23?"null":state.ToJsonString();
            var old=File(store);var next=old.GetType().GetMethod("StageRoster")!.Invoke(old,null)!;next.GetType().GetProperty("Characters")!.SetValue(next,rows);
            var accounts=JsonSerializer.SerializeToNode(Property(store,"AdventureAccounts"))!.AsObject();accounts[owner.AccountId]=new JsonObject{["EliteState"]=text};accounts["elite-other-owner"]=new JsonObject{["EliteState"]="foreign-preserved"};var property=next.GetType().GetProperty("AdventureAccounts")!;property.SetValue(next,JsonSerializer.Deserialize(accounts.ToJsonString(),property.PropertyType));typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);
            var loaded=new EliteParty(1,friends.Select(r=>(EliteMember?)new EliteMember(r.Id,[303,404])).ToArray());
            if(variant is 6 or 17)loaded=loaded with{Group=2};if(variant==11)loaded.Members[1]=null;if(variant==12)loaded.Members[1]=new(int.MaxValue,[]);if(variant==26)loaded=loaded with{Members=[loaded.Members[0]]};if(variant==30)loaded=loaded with{Members=null!};
            if(variant==31){saved=new(2,members);state["Groups"]!["2"]=JsonSerializer.SerializeToNode(saved);state["Groups"]!["1"]=JsonSerializer.SerializeToNode(new EliteParty(1,new EliteMember?[3]));accounts[owner.AccountId]!["EliteState"]=state.ToJsonString();next=File(store).GetType().GetMethod("StageRoster")!.Invoke(File(store),null)!;property.SetValue(next,JsonSerializer.Deserialize(accounts.ToJsonString(),property.PropertyType));typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);loaded=loaded with{Group=2};}
            var route=DarkDimensionCN.Pick(9650)??throw new InvalidOperationException("Pinned trace route");var run=DarkDimensionCN.Bind(route,owner.Id,0,0,variant==35?1:0)??throw new InvalidOperationException("Pinned trace binding");
            var session=new GameSession{Authed=true,Selected=variant==7?null!:owner,Account=variant==8?"elite-wrong-owner":owner.AccountId,Phase="DungeonSelect",DungeonId=variant==4?7115u:variant is 17 or 31?100000527u:9650u,MapId=run.Route.First,EliteOwner=variant==9?-1:owner.Id,LoadedEliteParty=variant==5?null:loaded,PartyId=variant==10?99u:0u,DarkRun=run};
            if(variant==34)session.MapId++;
            if(variant is 32 or 33){store.NoteEliteDeployment(session);session.LoadedEliteParty=new(1,loaded.Members.Select((member,index)=>variant==33&&index==1?new EliteMember(int.MaxValue,[]):member with{Skills=[909]}).ToArray());}
            var before=World(preview);var notification=Notification(store,owner.AccountId);var beforeDark=Dark(session);var account=JsonSerializer.SerializeToElement(Property(store,"Accounts")).EnumerateArray().Single(a=>a.GetProperty("Id").GetString()==owner.AccountId);long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();bool rejected=false;string? error=null;
            var input=new{session.Account,session.DungeonId,session.MapId,session.EliteOwner,session.PartyId,SoloRaidSquad=(bool)typeof(CharStore).GetMethod("SoloRaidSquad",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[session])!,Loaded=session.LoadedEliteParty,Dark=beforeDark};
            try{store.NoteEliteDeployment(session);}catch(Exception ex)when(ex is NullReferenceException or IndexOutOfRangeException or ArgumentException or JsonException){rejected=true;error=ex.GetType().Name;}
            var after=World(preview);cases.Add(new{Name=$"elite-deployment-{variant}",Variant=variant,Now=now,Account=account,Characters=rows.Where(r=>r.AccountId==owner.AccountId).ToArray(),Owner=session.Selected,Globals=before,AfterGlobals=after,Context=input,Dark=Dark(session),Notification=notification,Rejected=rejected,Error=error,Changed=before.GetRawText()!=after.GetRawText()});
        }
        var eligibility=new List<object>();for(int job=0;job<16;job++)for(int grow=0;grow<256;grow++)foreach(int level in new[]{99,100}){var row=prototype with{Job=job,Level=level,StateJson=$"{{\"grow_type\":{grow}}}"};eligibility.Add(new{Job=job,Grow=grow,Level=level,Key=EliteParty.Eligible(row)?(int?)AdventureRules.Key(row):null});}
        var boundaries=new HashSet<uint>{0,7115,9650,100000342,100000548,100000527,uint.MaxValue};foreach(var range in new[]{(400000897u,400000916u),(100000447u,100000476u),(400001556u,400001560u)})for(uint value=range.Item1-1;value<=range.Item2+1;value++)boundaries.Add(value);
        Console.WriteLine($"CSHARP_ELITE_DEPLOYMENT_SOURCE_PASS cases={cases.Count} eligibility={eligibility.Count} first-load=actual saved+loaded=actual day=actual dark-observe=actual");
        return new{SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Cases=cases,Eligibility=eligibility,Groups=boundaries.Order().Select(dungeon=>new{Dungeon=dungeon,Group=EliteParty.GroupOf(dungeon)}).ToArray()};
    }
}
