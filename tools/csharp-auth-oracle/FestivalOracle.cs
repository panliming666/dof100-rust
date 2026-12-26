using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

// Actual original publishers; no replacement packet serializer in the oracle.
internal static class NativeFestivalOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private static readonly Type Festival=typeof(GameServer).GetNestedType("Festival",BindingFlags.NonPublic)!;
    private static readonly Type Auction=typeof(GameServer).GetNestedType("AuctionState",BindingFlags.NonPublic)!;
    internal static JsonNode FullAccount(JsonObject input)=>JsonSerializer.SerializeToNode(JsonSerializer.Deserialize(input.ToJsonString(),Festival),Festival)!;
    private static async Task<object[]> PcBuffs(CharStore store,AppConfig cfg,FileLog log,CharRow row){
        var cases=new List<object>();var game=new GameServer(cfg,store,log,new AuthPending());
        foreach(int grade in new[]{1,2})foreach(string time in new[]{"2026-12-26T21:59:59Z","2026-12-26T22:00:00Z","2026-12-26T23:59:59Z","2026-12-27T00:00:00Z","2026-12-27T21:59:59Z","2026-12-27T22:00:00Z"}){
            var now=DateTimeOffset.Parse(time,System.Globalization.CultureInfo.InvariantCulture);using var stream=new MemoryStream();
            var session=new GameSession{Authed=true,Account=row.AccountId,Selected=row,Stream=stream,Perks=new SoloPerks(grade,false)};
            await (Task)typeof(GameServer).GetMethod("SendPcRoomBuffAsync",Private)!.Invoke(game,[stream,session,"clock-probe",now])!;
            stream.Position=0;var frame=await Wire.ReadServerFrameAsync(stream,CancellationToken.None);
            if(stream.Position!=stream.Length)throw new InvalidOperationException("Expected exactly one original PC buff frame");
            cases.Add(new{Name=$"{grade}:{time}",Now=now.ToUnixTimeSeconds(),Buff=grade==2?1249:1250,Frame=frame});
        }
        Console.WriteLine($"CSHARP_PC_BUFF_CLOCK_SOURCE_PASS cases={cases.Count} expiry=next-CN06");return cases.ToArray();
    }
    internal static object Metadata()=>new{Schema=1,Source="panliming666/dof100",Branch="dev",Commit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Account=JsonSerializer.SerializeToElement(Activator.CreateInstance(Festival,true),Festival),Jars=GraveTowerCN.Jars.ToDictionary(id=>id.ToString(System.Globalization.CultureInfo.InvariantCulture),id=>(string)typeof(GameServer).GetMethod("FestivalName",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[(long)id])!)};
    private static JsonObject CurrentAccount(int day,int week){
        JsonObject Member(string name,int depth,bool paid=false,bool received=false)=>new(){["Name"]=name,["Depth"]=depth,["Paid"]=paid,["Received"]=received};
        JsonObject Grave(string name,int best)=>new(){["Name"]=name,["Entry"]=Guid.Empty.ToString(),["Best"]=best,["BonusVisits"]=2};
        JsonObject Seat(string name,int date)=>new(){["Name"]=name,["Day"]=date,["Dungeon"]=450100};
        return new JsonObject{
            ["Abaddon"]=new JsonObject{["Day"]=day,["Shallow"]=new JsonObject{["17"]=Member("离开账号的旧成员名字超长😀ABCDEFG",17),["1"]=Member("旧一号",-2),["2"]=Member("旧二号",8)},
                ["Deep"]=new JsonObject{["9"]=Member("深渊😀abcdefghijklmnopqrstuv",2,true),["2"]=Member("已领奖",6,true,true)}},
            ["Grave"]=new JsonObject{["Week"]=week,["Total"]=321,["Members"]=new JsonObject{["7"]=Grave("名字很长的旧七号😀abcdefghijk",120),["1"]=Grave("旧一号",-2),["2"]=Grave("旧二号",88),["4"]=Grave("四",4),["3"]=Grave("三",3),["6"]=Grave("六",6),["5"]=Grave("第七席被截断",99)},["Previous"]=new JsonObject{["1"]=90}},
            ["DazzleWeek"]=week,["DazzleSeats"]=new JsonObject{["7"]=Seat("旧七号",day),["2"]=Seat("旧二号",day-1),["1"]=Seat("旧一号",day),["888"]=Seat("不在名册",day),["3"]=Seat("旧三号",day),["4"]=Seat("第六席被截断",day)}};
    }
    internal static JsonObject EntryAccount(int variant){
        int day=DateOnly.FromDateTime(DateTimeOffset.UtcNow.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber,week=(day-3)/7;
        var current=CurrentAccount(day,week);
        switch(variant){
            case 1:current["Abaddon"]!["Day"]=day-1;current["Grave"]!["Week"]=week-1;current["Grave"]!["Members"]!["1"]!["Best"]=83;current["DazzleWeek"]=week-1;break;
            case 2:current["Abaddon"]!["Day"]=day+1;current["Grave"]!["Week"]=week+1;current["DazzleWeek"]=week+1;break;
            case 3:current["Grave"]!["Due"]=new JsonObject{["1"]=new JsonObject{["Amount"]=25,["Jar"]=490020889}};break;
            case 5:current["Grave"]!["Due"]=new JsonObject{["1"]=new JsonObject{["Amount"]=0,["Jar"]=0}};break;
            case 6:current["Grave"]!["Due"]=new JsonObject{["999"]=new JsonObject{["Amount"]=25,["Jar"]=490020889}};break;
        }
        return current;
    }
    internal static async Task<object> Read(CharStore store,AppConfig cfg,FileLog log,CharRow prototype)
    {
        int day=DateOnly.FromDateTime(DateTimeOffset.UtcNow.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber,week=(day-3)/7;
        var cases=new List<object>();
        var seed=JsonNode.Parse(prototype.StateJson)!.AsObject();seed["level"]=100;
        var primary=prototype with{Level=100,Name="当前一号",StateJson=seed.ToJsonString()};
        var roster=new List<CharRow>{primary};
        for(int i=2;i<=7;i++)roster.Add(primary with{Id=i,Slot=i-1,Name=$"当前{i}号"});
        var current=CurrentAccount(day,week);
        async Task Add(JsonObject account,string name,int level=100){
            var state=(JsonObject)seed.DeepClone();state["level"]=level;
            var row=primary with{Level=level,StateJson=state.ToJsonString()};
            var auctionJson=new JsonObject{["Festivals"]=new JsonObject{[row.AccountId]=account.DeepClone()}};
            object auction=JsonSerializer.Deserialize(auctionJson.ToJsonString(),Auction)!;
            var canonical=JsonSerializer.SerializeToElement(JsonSerializer.Deserialize(account.ToJsonString(),Festival),Festival);
            var game=new GameServer(cfg,store,log,new AuthPending());
            typeof(GameServer).GetField("_auctionState",Private)!.SetValue(game,auction);
            using var stream=new MemoryStream();
            var session=new GameSession{Authed=true,Account=row.AccountId,Selected=row,Roster=roster,Stream=stream,Phase="Town",Town=38,Area=1,GamePort=10019};
            typeof(GameServer).GetMethod("RegisterOnline",Private)!.Invoke(game,[session]);
            var before=JsonSerializer.SerializeToNode(auction,Auction);
            long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            try{
                await (Task)typeof(GameServer).GetMethod("PublishAbaddonAsync",Private)!.Invoke(game,[stream,session])!;
                await (Task)typeof(GameServer).GetMethod("PublishGraveAsync",Private)!.Invoke(game,[stream,session,false])!;
                await (Task)typeof(GameServer).GetMethod("PublishDazzlementAsync",Private)!.Invoke(game,[stream,session,false])!;
                var after=JsonSerializer.SerializeToNode(auction,Auction);
                if(!JsonNode.DeepEquals(before,after))throw new InvalidOperationException("Read-only original festival view changed shared state");
                stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
                cases.Add(new{Name=name,Now=now,Row=row,Roster=roster,Input=account,Account=canonical,Frames=frames});
            }finally{session.Stream=null;typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);}
        }
        await Add(new JsonObject(),"default");await Add(current,"current-insertion-order");
        var old=(JsonObject)current.DeepClone();old["Abaddon"]!["Day"]=day-1;old["Grave"]!["Week"]=week-1;old["Grave"]!["Members"]!["1"]!["Best"]=83;old["DazzleWeek"]=week-1;await Add(old,"previous-day-and-week");
        var older=(JsonObject)old.DeepClone();older["Grave"]!["Week"]=week-2;await Add(older,"older-week");
        var future=(JsonObject)current.DeepClone();future["Abaddon"]!["Day"]=day+1;future["Grave"]!["Week"]=week+1;future["DazzleWeek"]=week+1;await Add(future,"future-books");
        await Add(current,"level94",94);await Add(current,"level95",95);await Add(current,"level99",99);
        var absent=(JsonObject)current.DeepClone();absent["Grave"]!["Members"]!.AsObject().Remove("1");await Add(absent,"previous-floor-without-current-seat");
        var debt=(JsonObject)current.DeepClone();debt["Grave"]!["Due"]=new JsonObject{["1"]=new JsonObject{["Amount"]=25,["Jar"]=490020889}};await Add(debt,"read-view-keeps-unpaid-debt");
        Console.WriteLine($"CSHARP_FESTIVAL_VIEW_SOURCE_PASS cases={cases.Count} publishers=1722,1772,2052,1596,1593 insertion-order=original mutation=none");
        return new{Metadata=Metadata(),Cases=cases,PcBuffCases=await PcBuffs(store,cfg,log,primary)};
    }
}
