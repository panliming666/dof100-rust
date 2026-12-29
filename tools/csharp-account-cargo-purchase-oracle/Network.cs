using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeAccountCargoPurchaseNetwork
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal static async Task<object> Read(AppConfig config,CharStore store,FileLog log,string connection,string owner,string password)
    {
        owner+="_tcp";
        if(!store.CreateAccount(owner,password))throw new InvalidOperationException("New isolated TCP fixture account required");
        var role=store.CreateCharacter(owner,"现金仓库",0,0,0)!;
        var sibling=store.CreateCharacter(owner,"现金同户",0,1,0)!;
        var state=JsonNode.Parse(role.StateJson)!.AsObject();
        state["tutorial_finished"]=true;state["gold"]=3000000;state["cera"]=50000;
        state["inventory"]!.AsArray().Add(new JsonArray(363,3033,23));state["inventory"]!.AsArray().Add(new JsonArray(367,3037,8000));
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        if(commit.Invoke(store,[role,state.ToJsonString(),60])==null)throw new InvalidOperationException("Original TCP fixture commit rejected");
        using var sql=new MySqlConnection(connection);sql.Open();
        object Checkpoint(){
            JsonArray Rows(string table,string order){
                using var q=new MySqlCommand("SELECT snapshot_json FROM "+table+" ORDER BY "+order,sql);using var r=q.ExecuteReader();
                var result=new JsonArray();while(r.Read())result.Add(JsonNode.Parse(r.GetString(0)));return result;
            }
            JsonArray Documents(){
                using var q=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql);using var r=q.ExecuteReader();
                var result=new JsonArray();while(r.Read())result.Add(new JsonObject{["Key"]=r.GetString(0),["Revision"]=r.GetInt64(1),["Payload"]=JsonNode.Parse(r.GetString(2))});return result;
            }
            long revision;JsonNode globals;
            using(var q=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql))using(var r=q.ExecuteReader()){r.Read();revision=r.GetInt64(0);globals=JsonNode.Parse(r.GetString(1))!;}
            return new{Revision=revision,Globals=globals,Accounts=Rows("cn100_accounts","ordinal_value"),Rows=Rows("cn100_characters","ordinal_value"),Documents=Documents()};
        }
        long initialNow=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var initial=Checkpoint();
        var pending=new AuthPending();
        var auth=new AuthHttpHost(store,log,pending);
        string mac=Environment.GetEnvironmentVariable("RUST_PERSONAL_CARGO_TEST_MAC")??throw new InvalidOperationException("Isolated device observation required");
        var credentials=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac});
        // Invoke the original HTTP route handler, including its real password,
        // device validation and one-use pending login; no Authed/Account seed.
        var login=(ValueTuple<int,object>)typeof(AuthHttpHost).GetMethod("Login",Private)!.Invoke(auth,[credentials,null])!;
        if(login.Item1!=200||!JsonSerializer.SerializeToElement(login.Item2).GetProperty("ok").GetBoolean())
            throw new InvalidOperationException("Original HTTP login handler rejected isolated fixture");
        var game=new GameServer(config,store,log,pending);using var stream=new MemoryStream();
        var session=new GameSession{Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
        var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
        var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;
        async Task<byte[][]> Call(ushort opcode,byte[] body){
            stream.SetLength(0);stream.Position=0;await(Task)dispatch.Invoke(game,[stream,session,"cargo-purchase-network",opcode,body])!;
            stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();
        }
        async Task Barrier(bool selected){
            var before=JsonSerializer.SerializeToNode(Checkpoint());var frames=await Call(637,[]);
            byte[] expected=selected?new byte[]{0,1,0}:new byte[]{1,0};
            if(frames.Length!=1||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=637||!frames[0].AsSpan(16).SequenceEqual(expected)||
               !JsonNode.DeepEquals(before,JsonSerializer.SerializeToNode(Checkpoint())))
                throw new InvalidOperationException("Original C637 read-only completion barrier changed");
        }
        Console.WriteLine("ACCOUNT_CARGO_PURCHASE_NETWORK_CASE login-585");
        await Call(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray());
        if(!session.Authed||session.Account!=owner||session.LoginRejected)
            throw new InvalidOperationException("Original C585 did not consume verified login");
        Console.WriteLine("ACCOUNT_CARGO_PURCHASE_NETWORK_CASE roster-8");
        await Call(8,[]);await Barrier(false);var afterRoster=Checkpoint();
        Console.WriteLine("ACCOUNT_CARGO_PURCHASE_NETWORK_CASE entry-c4");
        await Call(4,[0,0]);
        await Barrier(true);
        if(!(bool)current.Invoke(game,[session])!||session.Phase!="Town")throw new InvalidOperationException("Original TCP C4 setup failed");
        var afterEntry=Checkpoint();
        if(JsonSerializer.SerializeToNode(afterEntry)!["Globals"]!["AdventureAccounts"]![owner]!["UniqueGauge"]!.GetValue<int>()!=0)
            throw new InvalidOperationException("Original C4 AdventureAccount default gauge changed");
        var beforeArad=JsonSerializer.SerializeToNode(afterRoster)!["Globals"]!["AdventureAccounts"]?[owner]?["AradState"]?.GetValue<string>();
        var beforeCampaign=string.IsNullOrEmpty(beforeArad)?new AradAccount().Campaign:JsonSerializer.Deserialize<AradAccount>(beforeArad)!.Campaign;
        var afterArad=JsonSerializer.SerializeToNode(afterEntry)!["Globals"]!["AdventureAccounts"]![owner]!["AradState"]!.GetValue<string>();
        var campaign=JsonNode.Parse(afterArad)!["Campaign"]!;
        bool newDay=campaign["Day"]!.GetValue<int>()>beforeCampaign.Day,newWeek=campaign["Week"]!.GetValue<int>()>beforeCampaign.Week;
        if(!newDay||!newWeek)throw new InvalidOperationException("Original fresh-account C4 random rollover witness required");
        var entryEntropy=new{NewDay=newDay,NewWeek=newWeek,LimitRegion=campaign["LimitRegion"]!.GetValue<int>(),DailyAttributes=campaign["DailyAttributes"]!.DeepClone(),Formation=campaign["Formation"]!.DeepClone()};
        var commands=new List<object>();
        var fixedProperty=typeof(CharRow).GetProperty("FixedMaterialRevision",BindingFlags.Instance|BindingFlags.Public|BindingFlags.NonPublic)!;
        async Task Check(string name,ushort opcode,byte[] body,bool success,int capacity,int cera,bool reselect=false,bool external=false){
            Console.WriteLine("ACCOUNT_CARGO_PURCHASE_NETWORK_CASE "+name);
            if(reselect){await Call(7,[]);await Barrier(false);await Call(4,[0,0]);await Barrier(true);}
            long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var beforeExternal=Checkpoint();var externalSteps=new List<object>();
            if(external){
                foreach(int delta in new[]{1,-1}){
                    var fresh=store.FindCharacter(sibling.Id)!;var next=JsonNode.Parse(fresh.StateJson)!.AsObject();
                    var material=next["inventory"]!.AsArray().First(node=>node![0]!.GetValue<int>()==363)!;
                    material[2]=checked(material[2]!.GetValue<long>()+delta);
                    if(commit.Invoke(store,[fresh,next.ToJsonString(),fresh.Level])==null)throw new InvalidOperationException("Original external fixed-material commit failed");
                    externalSteps.Add(new{Delta=delta,Character=sibling.Id,After=Checkpoint()});
                }
            }
            bool rawMatchesCurrent=store.FindCharacter(role.Id)!.StateJson==session.Selected!.StateJson;
            var selectedFixedRevision=fixedProperty.GetValue(session.Selected);var currentFixedRevision=fixedProperty.GetValue(store.FindCharacter(role.Id));
            if(external&&(!rawMatchesCurrent||Equals(selectedFixedRevision,currentFixedRevision)))throw new InvalidOperationException("Original full-dispatch stale fixed-version witness required");
            var before=Checkpoint();
            var frames=await Call(opcode,body);var after=Checkpoint();
            var ack=frames.FirstOrDefault(frame=>frame[0]==1&&BitConverter.ToUInt16(frame,1)==opcode);
            if(ack==null||ack[16]!=(success?1:0))throw new InvalidOperationException("Original full warehouse command outcome changed "+name);
            var afterView=JsonSerializer.SerializeToNode(after)!;
            if(afterView["Globals"]!["AccountCargoCapacity"]![owner]!.GetValue<int>()!=capacity||
               afterView["Globals"]!["AccountCera"]![owner]!.GetValue<int>()!=cera||
               afterView["Rows"]!.AsArray().Where(row=>row!["AccountId"]!.GetValue<string>()==owner)
                   .Any(row=>JsonNode.Parse(row!["StateJson"]!.GetValue<string>())!["cera"]!.GetValue<int>()!=cera))
                throw new InvalidOperationException("Original capacity or account wallet mirror changed "+name);
            if(!success&&!JsonNode.DeepEquals(JsonSerializer.SerializeToNode(before),afterView))
                throw new InvalidOperationException("Original rejected purchase mutated durable state "+name);
            commands.Add(new{Name=name,Opcode=opcode,Body=body,NowMillis=now,Reselect=reselect,BeforeExternal=beforeExternal,ExternalSteps=externalSteps,RawMatchesCurrent=rawMatchesCurrent,SelectedFixedRevision=selectedFixedRevision,CurrentFixedRevision=currentFixedRevision,Before=before,After=after,Frames=frames});
        }
        byte[] Purchase(uint product){var body=new byte[19];body[2]=1;BitConverter.GetBytes(product).CopyTo(body,7);return body;}
        uint first=CharStore.AccountCargoSales[0],second=CharStore.AccountCargoSales[1];
        await Check("create-gold",305,[],true,1,50000);
        await Check("upgrade-gold",306,[],true,8,50000);
        await Check("purchase-positive-pool",64,Purchase(first),true,16,48000);
        await Check("repeat-purchase",64,Purchase(first),false,16,48000);
        await Check("reselect-repeat-purchase",64,Purchase(first),false,16,48000,reselect:true);
        await Check("upgrade-material-first",306,[],true,24,48000);
        await Check("upgrade-material-second",306,[],true,32,48000);
        await Check("stale-fixed-version",64,Purchase(second),false,32,48000,external:true);
        await Check("repeat-stale-fixed-version",64,Purchase(second),false,32,48000);
        await Check("reselect-fresh-purchase",64,Purchase(second),true,40,46000,reselect:true);
        typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);
        Console.WriteLine("CSHARP_ACCOUNT_CARGO_PURCHASE_NETWORK_SOURCE_PASS commands=10");
        return new{Owner=owner,InitialNowMillis=initialNow,Initial=initial,AfterRoster=afterRoster,AfterEntry=afterEntry,EntryEntropy=entryEntropy,Commands=commands};
    }
}
