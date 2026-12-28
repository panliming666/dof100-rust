using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

// Execute the pinned store and publisher in the disposable preview schema.
internal static class NativeGuildOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private static object File(CharStore store)=>typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;
    internal static GuildBook? Book(CharStore store)=>(GuildBook?)File(store).GetType().GetProperty("Guilds")!.GetValue(File(store));
    internal static CharRow[] OtherRows(CharStore store,string owner)=>((List<CharRow>)File(store).GetType().GetProperty("Characters")!.GetValue(File(store))!).Where(r=>r.AccountId!=owner).ToArray();
    internal static object OtherAccounts(CharStore store,string owner)=>((IEnumerable<AccountRow>)File(store).GetType().GetProperty("Accounts")!.GetValue(File(store))!).Where(a=>a.Id!=owner).ToArray();
    private static void Save(CharStore store,GuildBook? book,List<CharRow> rows){
        var old=File(store);var next=old.GetType().GetMethod("StageRoster")!.Invoke(old,null)!;
        next.GetType().GetProperty("Guilds")!.SetValue(next,book);
        next.GetType().GetProperty("Characters")!.SetValue(next,rows);
        var nextId=next.GetType().GetProperty("NextCharId")!;
        nextId.SetValue(next,Math.Max((int)nextId.GetValue(next)!,rows.Select(r=>r.Id).DefaultIfEmpty(0).Max()+1));
        typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);
    }
    internal static CharRow Seed(CharStore store,CharRow row,int variant,bool peers=false){
        var now=DateTimeOffset.UtcNow;var p=GuildCN.Period(now);long unix=now.ToUnixTimeSeconds();
        var state=JsonNode.Parse(row.StateJson)!.AsObject();
        foreach(string key in new[]{"equipment_lock","inventory_locks","sort_lock"})state.Remove(key);
        state["inventory"]=new JsonArray(new JsonArray(177,1065,5));
        var rows=new List<CharRow>();row=row with{StateJson=state.ToJsonString()};rows.Add(row);
        if(peers){
            store.CreateAccount("guild_peer",FixtureCredentials.LoginSecret);
            rows.Add(row with{Id=2,AccountId="guild_peer",Slot=0,Name="跨账号会长"});
            rows.Add(row with{Id=3,AccountId="guild_peer",Slot=1,Name="同行会员"});
        }
        if(variant==0){Save(store,null,rows);return row;}
        var member=new GuildMember(Guild:71,Login:variant==3?p.Day:-1,Week:p.Week,Month:p.Month,Points:17,Monthly:23,ScrollDay:p.Day);
        var group=new GuildGroup(71,"进城对照公会",peers?2:row.Id,1700000000,Notice:"欢迎回城，先看公告。",Xp:305250,Funds:876543,Crystals:37,Introduction:"公会初始状态对照",JoinMode:2,Tags:0x10204);
        var book=new GuildBook(80,new(){{71,group}},new(){{row.Id,member}},new());
        if(peers){book.People[2]=new(Guild:71,Login:p.Day,Week:p.Week,Month:p.Month,Monthly:333);book.People[3]=new(Guild:71,Week:p.Week,Month:p.Month,Monthly:222);}
        book.People[999]=new(Guild:71,Login:p.Day,Week:p.Week,Month:p.Month,Monthly:111); // ledger-only historical member
        if(variant==1){book.People[row.Id]=member with{Guild=0};book.Applications!["missing"]=new(700,row.Id,row.AccountId,"",99,1);book.Applications["live"]=new(71,row.Id,row.AccountId,"申请",99,2);}
        if(variant==4)book.People[row.Id]=member with{Week=p.Week-1,Points=3001,Month=p.Month-1,Monthly=1700,Due=5,Bought=new(){{1,2}},ScrollDay=p.Day-1,Scrolls=[1,2]};
        if(variant==5)book.People[row.Id]=member with{Login=p.Day+1};
        if(variant is 6 or 7 or 8 or 9 or 10){
            state["inventory"]=new JsonArray(new JsonArray(177,1065,5),new JsonArray(65,GuildCN.Potion,2),new JsonArray(66,490016162,2),new JsonArray(67,490016162,5));
            member=member with{Login=variant==10?p.Day:-1,ElixirUntil=unix-10,ElixirNext=unix+100,Timed=new(){{490016162,new(p.Week-1,4)},{490016163,new(p.Week,9)}}};
            if(variant==7)state["inventory_locks"]=new JsonObject{["66"]=false};
            if(variant==8)state["sort_lock"]=new JsonObject{["65"]=true,["66"]=true,["67"]=true};
            if(variant==9){state["inventory"]=new JsonArray(new JsonArray(177,1065,5));member=member with{Login=p.Day};}
            row=row with{StateJson=state.ToJsonString()};rows[0]=row;book.People[row.Id]=member;
        }
        if(variant>=11){
            var ext=group.Extension with{RankMonth=p.Month-1,LastRank=[3,1,5,0,0,0],MonthScores=[7,4,2,0,1,0]};
            ext.Grades[row.Id]=3;ext.Permissions[3]=123456;ext.GradeNames[3]="资深会员";
            ext.Facilities[400001060]=new(400001060,2,unix-1);ext.Facilities[400001064]=new(400001064,2,unix-1,variant==12?unix-1:unix+3600);
            ext.Facilities[400001066]=new(400001066,1,0,unix+3600);
            ext.Benefits.AddRange([new(6001,0,unix+3600,5),new(8001,row.Id,unix+3600,2),new(8002,row.Id,unix+3600,3,true),new(99999,row.Id,unix+3600,-3),new(3001,0,unix-1,1)]);
            ext.Trainer[row.Id]=[0,1,2,3,3,2,0,1,2,3,0,0,0,0,0,0];
            ext.Circles[9]=new(9,"九组","成员按原序", "Ab1",row.Id,[row.Id,999,row.Id,888]);
            ext.Circles[3]=new(3,"三组","第二个插入的小组","",peers?2:row.Id,peers?[2,3]:[row.Id]);
            ext.Circles[8]=new(8,"失效组","组长已离会","",888,[row.Id,888]);
            group=group with{Tier=2,Promotion=unix-1,Extension=ext};book.Groups[71]=group;
            book.Groups[80]=new(80,"历史排名公会",999,1700000000){Extension=new(){RankMonth=p.Month-1,LastRank=[50,0,0,0,0,0]}};
        }
        if(variant==13)book.People[row.Id]=book.People[row.Id] with{Login=p.Day}; // readonly roll must not persist
        Save(store,book,rows);return row;
    }
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();
        for(int variant=0;variant<14;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"guild-preview"));
            var row=Seed(fixture.Store,prototype,variant,true);var before=JsonSerializer.SerializeToElement(Book(fixture.Store));
            var roster=((List<CharRow>)File(fixture.Store).GetType().GetProperty("Characters")!.GetValue(File(fixture.Store))!).ToArray();
            var now=DateTimeOffset.UtcNow;var view=fixture.Store.GuildFor(row,now);
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new MemoryStream();
            var session=new GameSession{Authed=true,Account=row.AccountId,Selected=row,Roster=fixture.Store.ListCharacters(row.AccountId),Stream=stream,Phase="Town",Town=38,Area=1,GamePort=10019};
            typeof(GameServer).GetMethod("RegisterOnline",Private)!.Invoke(game,[session]);
            try{
                await (Task)typeof(GameServer).GetMethod("GuildLoginAsync",Private)!.Invoke(game,[stream,session])!;
                stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
                var after=JsonSerializer.SerializeToElement(Book(fixture.Store));var finalRow=session.Selected;
                stream.SetLength(0);stream.Position=0;
                await (Task)typeof(GameServer).GetMethod("GuildLoginAsync",Private)!.Invoke(game,[stream,session])!;
                stream.Position=0;var repeatFrames=new List<byte[]>();while(stream.Position<stream.Length)repeatFrames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
                cases.Add(new{Name=$"guild-{variant}",Variant=variant,Now=now.ToUnixTimeSeconds(),Row=row,Roster=roster,AdventureAccounts=File(fixture.Store).GetType().GetProperty("AdventureAccounts")!.GetValue(File(fixture.Store)),Before=before,After=after,FinalRow=finalRow,RepeatAfter=Book(fixture.Store),RepeatRow=session.Selected,RepeatFrames=repeatFrames,SceneGuild=view?.Group.Id??0,SceneCircle=view==null?0:GuildExtensionRules.Group(view.Group,row.Id),Frames=frames});
            }finally{session.Stream=null;typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);}
        }
        Console.WriteLine($"CSHARP_GUILD_LOGIN_SOURCE_PASS cases={cases.Count} accounts=cross-owner login=first,repeat,period,future expiry=partial,locked,empty circles=ordered,normalized facilities=advance,contract");
        return new{Cases=cases,Defaults=new{Member=new GuildMember(),Group=new GuildGroup(0,"",0,0),Book=GuildBook.Empty()},Goals=GuildCN.Goals,BenefitNpcs=GuildBenefits.All.ToDictionary(p=>p.Key,p=>p.Value.Npc)};
    }
}
