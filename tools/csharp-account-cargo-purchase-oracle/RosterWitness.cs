using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeAccountCargoRosterWitness
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal static async Task<object[]> Read(AppConfig config,CharStore store,FileLog log,string connection,string owner,string password)
    {
        var cases=new List<object>();
        Console.WriteLine("FIXTURE_CHECKPOINT roster_start index=0");
        for(int variant=0;variant<2;variant++)cases.Add(await Case(config,store,log,connection,owner+"_cache"+variant,password,variant));
        return cases.ToArray();
    }
    private static async Task<object> Case(AppConfig config,CharStore store,FileLog log,string connection,string owner,string password,int variant)
    {
        void Trace(string stage)=>Console.WriteLine($"FIXTURE_CHECKPOINT roster_{stage} index={variant}");
        Trace("account");
        if(!store.CreateAccount(owner,password))throw new InvalidOperationException("Isolated roster witness owner required");
        var main=store.CreateCharacter(owner,"缓存主角"+variant,0,0,0)??throw new InvalidOperationException("Unique source main required");
        var sibling=store.CreateCharacter(owner,"缓存副角"+variant,0,1,0)??throw new InvalidOperationException("Unique source sibling required");
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        CharRow Save(CharRow row,Action<JsonObject> edit,int level){
            var state=JsonNode.Parse(row.StateJson)!.AsObject();edit(state);
            return (CharRow?)commit.Invoke(store,[row,state.ToJsonString(),level])??throw new InvalidOperationException("Original roster fixture commit rejected");
        }
        main=Save(main,state=>{
            state["gold"]=3000000;state["cera"]=50000;state["tutorial_finished"]=true;
            state["inventory"]!.AsArray().Add(new JsonArray(363,3033,23));
        },60);
        sibling=Save(store.FindCharacter(sibling.Id)!,state=>state["tutorial_finished"]=true,60);
        var fixedProperty=typeof(CharRow).GetProperty("FixedMaterialRevision",BindingFlags.Instance|BindingFlags.Public|BindingFlags.NonPublic)!;
        JsonElement View(CharRow row)=>JsonSerializer.SerializeToElement(row);
        object Token(CharRow row)=>fixedProperty.GetValue(row)!;
        using var sql=new MySqlConnection(connection);sql.Open();
        JsonElement Physical(int id){using var q=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id",sql);q.Parameters.AddWithValue("@id",id);return JsonSerializer.Deserialize<JsonElement>((string)q.ExecuteScalar()!);}
        object World(){using var q=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql);using var r=q.ExecuteReader();r.Read();return new{Revision=r.GetInt64(0),Globals=JsonSerializer.Deserialize<JsonElement>(r.GetString(1))};}
        var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
        string mac=Environment.GetEnvironmentVariable("RUST_PERSONAL_CARGO_TEST_MAC")!;
        var login=(ValueTuple<int,object>)typeof(AuthHttpHost).GetMethod("Login",Private)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac}),null])!;
        if(login.Item1!=200||!JsonSerializer.SerializeToElement(login.Item2).GetProperty("ok").GetBoolean())throw new InvalidOperationException("Original roster witness HTTP login failed");
        var game=new GameServer(config,store,log,pending);using var stream=new MemoryStream();
        var session=new GameSession{Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
        var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
        async Task<byte[][]> Call(ushort opcode,byte[] body){
            stream.SetLength(0);stream.Position=0;await(Task)dispatch.Invoke(game,[stream,session,"cargo-roster-witness",opcode,body])!;
            stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();
        }
        Trace("login");await Call(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray());Trace("roster");await Call(8,[]);Trace("entry");await Call(4,[0,0]);Trace("capacity");
        await Call(305,[]);await Call(306,[]);
        if(store.AccountCargoCapacity(owner)!=8)throw new InvalidOperationException("Original roster witness precondition capacity changed");
        var cached=session.Roster.Single(row=>row.Id==sibling.Id);
        var cachedBefore=View(cached);var cachedToken=Token(cached);
        Trace("external");var beforeExternal=World();
        Save(store.FindCharacter(sibling.Id)!,state=>{
            state["inventory"]!.AsArray().Add(new JsonArray(65,6002,7));
            if(variant==1){var material=state["inventory"]!.AsArray().First(row=>row![0]!.GetValue<int>()==363)!;material[2]=24;}
        },61);
        var afterExternal=World();
        // C4 refreshes the current main's credential after a real pool change,
        // while its sibling's old roster reference is deliberately retained.
        Trace("reselect");if(variant==1)await Call(4,[0,0]);
        var currentBefore=View(session.Selected!);var currentTokenBefore=Token(session.Selected!);
        var beforePurchase=World();var physicalBefore=Physical(sibling.Id);
        byte[] body=new byte[19];body[2]=1;BitConverter.GetBytes(CharStore.AccountCargoSales[0]).CopyTo(body,7);
        Trace("purchase");var frames=await Call(64,body);Trace("purchased");var afterPurchase=World();var physicalAfter=Physical(sibling.Id);
        var ack=frames.Single(frame=>frame[0]==1&&BitConverter.ToUInt16(frame,1)==64);
        if(ack[16]!=1||store.AccountCargoCapacity(owner)!=16)throw new InvalidOperationException("Original roster witness purchase must succeed");
        var cachedAfter=session.Roster.Single(row=>row.Id==sibling.Id);
        if(!ReferenceEquals(cached,cachedAfter)||cached.StateJson!=cachedAfter.StateJson||!Equals(cachedToken,Token(cachedAfter)))
            throw new InvalidOperationException("Original C64 unexpectedly adopted a sibling roster entry");
        if(CharStore.GetCera(cachedAfter)!=50000||CharStore.GetCera(store.FindCharacter(sibling.Id)!)!=48000||cachedAfter.Level!=60||store.FindCharacter(sibling.Id)!.Level!=61)
            throw new InvalidOperationException("Original C64 durable wallet mirror or stale sibling header changed");
        var cachedAfterView=View(cachedAfter);var cachedAfterToken=Token(cachedAfter);
        var freshBeforeSelect=store.FindCharacter(sibling.Id)!;var freshBeforeSelectView=View(freshBeforeSelect);var freshToken=Token(freshBeforeSelect);
        if(variant==1&&Equals(cachedToken,freshToken))throw new InvalidOperationException("Original stale sibling fixed credential witness missing");
        Trace("sibling");var selectFrames=await Call(4,[1,0]);Trace("selected");
        if(session.Selected?.Id!=sibling.Id||session.Selected.Level!=61||CharStore.GetCera(session.Selected)!=48000||!CharStore.GetInventory(session.Selected).Any(row=>row.ItemId==6002&&row.Count==7))
            throw new InvalidOperationException("Original direct C4 did not restore the selected sibling from the store");
        var result=new{Variant=variant,Owner=owner,SiblingId=sibling.Id,BeforeExternal=beforeExternal,AfterExternal=afterExternal,CurrentBefore=currentBefore,CurrentFixedBefore=currentTokenBefore,
            BeforePurchase=beforePurchase,AfterPurchase=afterPurchase,PhysicalBefore=physicalBefore,PhysicalAfter=physicalAfter,
            CachedBefore=cachedBefore,CachedAfter=cachedAfterView,CachedFixedBefore=cachedToken,CachedFixedAfter=cachedAfterToken,
            FreshBeforeSelect=freshBeforeSelectView,FreshFixedBeforeSelect=freshToken,Frames=frames,SelectFrames=selectFrames,SelectedAfter=View(session.Selected),SelectedFixedAfter=Token(session.Selected),AfterSelect=World()};
        typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);
        Console.WriteLine("ACCOUNT_CARGO_ROSTER_WITNESS_CASE "+(variant==0?"ordinary-inventory":"fixed-material"));
        return result;
    }
}
