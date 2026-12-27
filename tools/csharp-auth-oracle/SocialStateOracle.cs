using System.Collections;
using System.Reflection;
using System.Security.Cryptography;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

internal static class NativeSocialStateOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private const string Other="social_other_owner";
    internal const int Count=16;
    private static object File(CharStore store)=>typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;
    private static object Property(CharStore store,string name)=>File(store).GetType().GetProperty(name)!.GetValue(File(store))!;
    private static JsonObject Block(string name="屏蔽😀",string group="分组",string note="保留备注",string date="2026-12-27",int job=9,int growth=0,int region=99)=>new(){["Account"]="blocked_source_account",["Name"]=name,["Group"]=group,["Note"]=note,["Added"]=date,["Job"]=job,["Growth"]=growth,["Region"]=region};
    private static JsonNode? Account(CharRow row,int variant){
        if(variant==1)return null;
        var data=new JsonObject();if(variant==2)return data;
        data["Standing"]=new JsonObject{[row.Id.ToString()]=variant==3?int.MaxValue:variant==5?int.MinValue:variant==15?-123:42,[(row.Id+1).ToString()]=-7,["-1"]=123};
        if(variant==3){data["Blocks"]=null;return data;}
        var block=Block();
        if(variant==5)block=Block(new string('中',15),new string('组',8),new string('注',20),"9999-12-31");
        if(variant==6)block["Name"]=new string('中',16);
        if(variant==7)block["Name"]="坏\n名称";
        if(variant==8)block["Group"]=new string('组',9);
        if(variant==9)block["Note"]=new string('注',21);
        if(variant==10)block["Note"]="旧\u0085备注";
        if(variant==11)block=Block("😀😀😀😀😀😀😀","\u200B","不剔除格式字符", "0001-01-01");
        if(variant==13){data["Standing"]=new JsonObject{[(row.Id+1).ToString()]=300};block=Block(new string('N',30),new string('G',16),new string('T',40),"1970-01-01");}
        if(variant==15)block=Block("Stored%Name","百分%组","保留%备注","2000-02-29",255,255,255);
        var blocks=new JsonArray(block);
        if(variant==12){blocks=new JsonArray(Block("第一","组一","顺序一","1899-12-31"),Block("第二","组二","顺序二","1900-01-01"),Block("第三","组一","顺序三","2156-02-29"));}
        if(variant==14)blocks.Add(Block("坏尾项","原列表","整体拒绝\r"));
        data["Blocks"]=blocks;return data;
    }
    internal static CharRow Seed(CharStore store,CharRow prototype,int variant){
        if(variant is <0 or >=Count)throw new ArgumentOutOfRangeException(nameof(variant));
        var row=NativeAppearanceOracle.Row(prototype,0);var state=JsonNode.Parse(row.StateJson)!.AsObject();state["tutorial_finished"]=variant%2==0;state.Remove("watched_cutscenes");row=row with{StateJson=state.ToJsonString()};var old=File(store);var next=old.GetType().GetMethod("StageRoster")!.Invoke(old,null)!;
        var property=next.GetType().GetProperty("SocialAccounts")!;
        var accounts=JsonSerializer.SerializeToNode(Property(store,"SocialAccounts"))!.AsObject();
        if(variant==0)accounts.Remove(row.AccountId);else accounts[row.AccountId]=Account(row,variant);
        accounts[Other]=new JsonObject{["Standing"]=new JsonObject{[row.Id.ToString()]=314159},["Blocks"]=new JsonArray(Block("另一账号","独立","不应泄露"))};
        property.SetValue(next,JsonSerializer.Deserialize(accounts.ToJsonString(),property.PropertyType));
        foreach(string name in new[]{"PremiumExpirations","PcRoomClaims","AccountTutorialFlags"}){
            var p=next.GetType().GetProperty(name)!;var map=(IDictionary)Activator.CreateInstance(p.PropertyType)!;
            if(p.GetValue(old) is IDictionary existing)foreach(DictionaryEntry item in existing)map.Add(item.Key,item.Value);
            map.Remove(row.AccountId);p.SetValue(next,map);
        }
        next.GetType().GetProperty("Characters")!.SetValue(next,((List<CharRow>)Property(store,"Characters")).Select(r=>r.Id==row.Id&&r.AccountId==row.AccountId?row:r).ToList());
        typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);return store.ListCharacters(row.AccountId).Single(r=>r.Id==row.Id);
    }
    private static JsonElement Globals(CharStore store)=>JsonSerializer.SerializeToElement(new{SocialAccounts=Property(store,"SocialAccounts")});
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype){
        var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"social-state-preview"));NativeGuildOracle.Seed(fixture.Store,prototype,0);
        var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());var cases=new List<object>();
        var publish=typeof(GameServer).GetMethod("SendSocialBlocksAsync",Private)!;
        for(int variant=0;variant<Count;variant++){
            var row=Seed(fixture.Store,prototype,variant);var entries=fixture.Store.BlockList(row.AccountId);using var stream=new MemoryStream();
            var session=new GameSession{Authed=true,Account=row.AccountId,Selected=row,Stream=stream,Phase="Town",GamePort=10019,Perks=SoloPerks.Legacy};
            long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var scene=(byte[])typeof(GameServer).GetMethod("UserInfo637For",Private)!.Invoke(game,[session,(byte)1,false])!;
            await (Task)publish.Invoke(game,[stream,session])!;stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
            cases.Add(new{Name=$"social-state-{variant}",Variant=variant,Now=now,Row=row,Globals=Globals(fixture.Store),Standing=fixture.Store.SpeechStanding(row),OtherStanding=fixture.Store.SpeechStanding(row with{AccountId=Other}),UnknownStanding=fixture.Store.SpeechStanding(row with{Id=65535}),AdventureLevel=fixture.Store.AdventureFor(row.AccountId).Level,Scene=scene,Body=BlockListPacket.List(entries),Entries=entries.Select(e=>new{Record=e,WithDate=BlockListPacket.Entry(e,true),WithoutDate=BlockListPacket.Entry(e,false)}).ToArray(),Frames=frames});
        }
        var guards=new List<object>();
        foreach(var (authed,account,selected,phase) in new[]{(false,prototype.AccountId,false,"Login"),(true,"",false,"Login"),(true,prototype.AccountId,false,"Login"),(true,prototype.AccountId,true,"Selected")}){
            using var stream=new MemoryStream();var session=new GameSession{Authed=authed,Account=account,Selected=selected?prototype:null,Phase=phase,Stream=stream};await (Task)publish.Invoke(game,[stream,session])!;stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));guards.Add(new{Authed=authed,Account=account,Selected=selected,Phase=phase,Frames=frames});
        }
        var limits=new List<object>();var template=Block("","","","1970-01-01").Deserialize<CharStore.BlockedAccount>()!;
        foreach(int count in new[]{0,1,65535,65536}){var bytes=BlockListPacket.List(Enumerable.Repeat(template,count).ToArray());limits.Add(new{Count=count,Template=template,Length=bytes.Length,Sha256=Convert.ToHexString(SHA256.HashData(bytes)).ToLowerInvariant(),Prefix=bytes.AsSpan(0,Math.Min(3,bytes.Length)).ToArray()});}
        var dates=new List<object>();foreach(string date in new[]{"0001-01-01","1899-12-31","1900-01-01","2000-02-29","2156-02-29","9999-12-31"}){var record=Block(date:date).Deserialize<CharStore.BlockedAccount>()!;dates.Add(new{Record=record,Body=BlockListPacket.Entry(record,true)});}
        Console.WriteLine($"CSHARP_SOCIAL_STATE_SOURCE_PASS profiles={cases.Count} guards={guards.Count} limits={limits.Count} dates={dates.Count} publisher=actual owner=isolated standing=signed text=gb18030");
        return new{Cases=cases,GuardCases=guards,LimitCases=limits,DateCases=dates};
    }
}
