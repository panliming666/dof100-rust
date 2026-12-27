using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using System.Reflection;
using FreshRoot;
using MySqlConnector;
const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
string rust=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
if(args.Length!=1||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=Pin||!Regex.IsMatch(rust,"^[0-9a-f]{40}$"))throw new InvalidDataException("Source and native commit pins required");
string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??throw new InvalidDataException("Dedicated database required");
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_package_wallet_source_[0-9]+$"))throw new InvalidDataException("Dedicated loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);

var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"package-wallet-source-log"));
string root=Path.Combine(dir,"package-wallet-source-world"),stateDir=Path.Combine(root,"state");Directory.CreateDirectory(stateDir);
var defaults=new ActivityControl(stateDir).Read();
var settings=defaults with {Revision=7,MasterEnabled=false,Events=defaults.Events.Select(e=>e with {Enabled=false,StartUtc=null,EndUtc=null}).ToArray()};
File.WriteAllText(Path.Combine(stateDir,"activities.json"),JsonSerializer.Serialize(settings));
var store=new CharStore(cfg,log,root);
const BindingFlags Hidden=BindingFlags.NonPublic|BindingFlags.Instance;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
const string owner="package_wallet",foreignOwner="package_foreign";
var roles=new Dictionary<string,List<CharRow>>();
const long sourceItem=490710857;
long[] rewardIds=[490710858,490710859,490710860,490710862,490710864,490710865,490710866,490710867,490710868,490710869,490710870];
foreach(string account in new[]{owner,foreignOwner}){
    if(!store.CreateAccount(account,"tcp-test-only"))throw new InvalidDataException("Source initial account");
    var rows=roles[account]=[];
    for(int slot=0;slot<2;slot++){
        var row=store.CreateCharacter(account,$"礼包钱包{roles.Count:D2}{slot:D2}",0,slot,0)!;
        var state=JsonNode.Parse(row.StateJson)!.AsObject();state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();state["gold"]=123456;state["level"]=60;state["exp"]=CharStore.TotalExpForLevel(60);state["cera"]=0;
        state["inventory"]=new JsonArray(new JsonArray(65,sourceItem,1));
        rows.Add((CharRow?)commit.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString(),60])??throw new InvalidDataException("Source role save"));
    }
}
int id=roles[owner][0].Id,sibling=roles[owner][1].Id,foreign=roles[foreignOwner][0].Id,other=roles[foreignOwner][1].Id;
Physical Capture()
{
    using var sql=new MySqlConnection(connection);sql.Open();
    string[] Rows(string query){using var cmd=new MySqlCommand(query,sql);using var reader=cmd.ExecuteReader();var values=new List<string>();while(reader.Read())values.Add(reader.GetString(0));return values.ToArray();}
    var accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id");
    var characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id");
    var documents=new List<PhysicalDocument>();
    using(var cmd=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))
    using(var reader=cmd.ExecuteReader())while(reader.Read())documents.Add(new(reader.GetString(0),reader.GetInt64(1),reader.GetString(2)));
    using var world=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql);using var w=world.ExecuteReader();
    if(!w.Read())throw new InvalidDataException("Source world fixture unavailable");
    return new(w.GetInt64(0),w.GetString(1),accounts,characters,documents.ToArray());
}

var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();var game=new GameServer(cfg,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
var operations=new List<object>();bool recording=false;int peerIndex=0;
static ushort Opcode(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
long Now()=>DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
void Sql(string statement){using var conn=new MySqlConnection(connection);conn.Open();using var cmd=new MySqlCommand(statement,conn);cmd.ExecuteNonQuery();}
JsonObject Row(Physical p,int id)=>JsonNode.Parse(p.Characters.Single(x=>JsonNode.Parse(x)!["Id"]!.GetValue<int>()==id))!.AsObject();
JsonObject State(Physical p,int id)=>JsonNode.Parse(Row(p,id)["StateJson"]!.GetValue<string>())!.AsObject();
JsonObject Globals(Physical p)=>JsonNode.Parse(p.Globals)!.AsObject();
int Cera(Physical p,int id)=>State(p,id)["cera"]?.GetValue<int>()??0;
long Quantity(Physical p,int id,long item)=>(State(p,id)["inventory"] as JsonArray??new()).Where(x=>x![1]!.GetValue<long>()==item).Sum(x=>x![2]!.GetValue<long>());
bool SameRaw(Physical a,Physical b)=>a.Revision==b.Revision&&a.Globals==b.Globals&&a.Accounts.SequenceEqual(b.Accounts)&&a.Characters.SequenceEqual(b.Characters)&&a.Documents.SequenceEqual(b.Documents);
JsonNode Wallet(Physical p)=>new JsonObject{["Owner"]=Globals(p)["AccountCera"]![owner]?.DeepClone(),["Foreign"]=Globals(p)["AccountCera"]![foreignOwner]?.DeepClone(),["Mirrors"]=new JsonArray(Cera(p,id),Cera(p,sibling),Cera(p,foreign),Cera(p,other))};
JsonNode Pool(Physical p)=>Globals(p)["AccountFixedMaterials"]!;
byte[] Body()=>new byte[]{65,0,0};
async Task<NativeClient> Open(string account,string label){
    string mac="aabbccddee"+(++peerIndex+10).ToString("x2");
    byte[] loginBody=JsonSerializer.SerializeToUtf8Bytes(new{account,password="tcp-test-only",mac});
    byte[] loginReply;
    using(var http=new TcpClient()){
        await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var stream=http.GetStream();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
        await stream.WriteAsync(Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {loginBody.Length}\r\nConnection: close\r\n\r\n"),timeout.Token);await stream.WriteAsync(loginBody,timeout.Token);
        using var memory=new MemoryStream();await stream.CopyToAsync(memory,timeout.Token);loginReply=memory.ToArray();
        if(!Encoding.UTF8.GetString(loginReply).StartsWith("HTTP/1.1 200 "))throw new InvalidDataException("Original HTTP login rejected");
    }
    var c=new NativeClient();await c.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);
    using var token=new CancellationTokenSource(TimeSpan.FromSeconds(20));var welcome=await c.Read(token.Token);
    if(welcome[0]!=1||Opcode(welcome)!=1)throw new InvalidDataException("Source welcome missing");
    if(recording)operations.Add(new{Kind="connect",Peer=label,Now=Now()});
    var report=new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray();await c.Send(585,report,token.Token);
    if(recording)operations.Add(new{Kind="bind",Peer=label,Now=Now(),LoginBody=loginBody,Body=report});
    var mid=new List<byte>();Wire.PutU32(mid,(uint)account.Length);mid.AddRange(Encoding.ASCII.GetBytes(account));mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);
    var login=await c.Exchange(1,mid.ToArray());if(!login.Any(f=>f[0]==1&&Opcode(f)==1&&f[16]==1))throw new InvalidDataException("Source TCP login rejected");
    if(recording)operations.Add(new{Kind="prelude",Peer=label,Now=Now(),Opcode=(ushort)1,Body=mid.ToArray(),Frames=login});
    var roster=await c.Exchange(8,[]);if(!roster.Any(f=>Opcode(f)==2))throw new InvalidDataException("Source roster missing");
    if(recording)operations.Add(new{Kind="prelude",Peer=label,Now=Now(),Opcode=(ushort)8,Body=Array.Empty<byte>(),Frames=roster});
    return c;
}
async Task Select(NativeClient c,int slot,string label,string account){
    var before=Capture();var body=BitConverter.GetBytes((ushort)slot);long call=Now();var frames=await c.Exchange(4,body);var after=Capture();
    if(!frames.Any(f=>f[0]==1&&Opcode(f)==4&&f[16]==1))throw new InvalidDataException("Source actual C4 "+label);
    int selected=roles[account][slot].Id;
    var online=(System.Collections.Concurrent.ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Hidden)!.GetValue(game)!;
    if(!online.TryGetValue(selected,out var live)||live.Selected?.Id!=selected||live.Account!=account)throw new InvalidDataException("Source actual selected owner "+account);
    if(recording){
        var wallet=frames.Where(f=>f[0]==0&&Opcode(f)==53).ToArray();
        // The original wallet notification belongs to C63, not C4.
        // Record/compare the exact actual absence and the selected row amount.
        if(wallet.Length!=0)throw new InvalidDataException("Unexpected source C4 wallet notification count "+wallet.Length);
        int selectedCera=CharStore.GetCera(live.Selected!);
        if(!SameRaw(before,after))throw new InvalidDataException("Source warmed C4 must not reconcile wallet before real asset write "+label);
        operations.Add(new{Kind="select",Peer=label,Now=call,Opcode=(ushort)4,Body=body,Frames=wallet,Before=before,After=after,Account=account,Selected=selected,SelectedCera=selectedCera});
    }
}
async Task Release(NativeClient c,string label){
    var frames=await c.Exchange(7,[]);
    if(recording)operations.Add(new{Kind="prelude",Peer=label,Now=Now(),Opcode=(ushort)7,Body=Array.Empty<byte>(),Frames=frames});
}
async Task StopGame(){
    auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();
}
try{
    foreach(var account in new[]{owner,foreignOwner}){
        using var c=await Open(account,"warm-"+account);for(int slot=0;slot<2;slot++){await Select(c,slot,"warm-"+account,account);await Release(c,"warm-"+account);}
    }
}finally{await StopGame();}
var zero=Capture();
if(store.AddInventoryItem(owner,sibling,3037,10).Row==null)throw new InvalidDataException("Actual positive fixed source seed");
var positive=Capture();
if(Pool(zero)[owner]!["Counts"]![4]!.GetValue<long>()!=0||Pool(positive)[owner]!["Counts"]![4]!.GetValue<long>()!=10)throw new InvalidDataException("Source positive/zero canonical fixture");
void Restore(Spec spec){
    var baseline=spec.Positive?positive:zero;
    var globals=Globals(baseline);
    var wallets=globals["AccountCera"]!.AsObject();
    if(spec.OwnerWallet.HasValue)wallets[owner]=spec.OwnerWallet.Value;else wallets.Remove(owner);
    if(spec.ForeignWallet.HasValue)wallets[foreignOwner]=spec.ForeignWallet.Value;else wallets.Remove(foreignOwner);
    int[] ids=[id,sibling,foreign,other],values=[spec.First,spec.Second,spec.Third,spec.Fourth];
    using var conn=new MySqlConnection(connection);conn.Open();
    for(int i=0;i<ids.Length;i++){
        var row=Row(baseline,ids[i]);var state=State(baseline,ids[i]);state["cera"]=values[i];row["StateJson"]=state.ToJsonString();
        using var q=new MySqlCommand("UPDATE cn100_characters SET snapshot_json=@raw WHERE character_id=@id",conn);q.Parameters.AddWithValue("raw",row.ToJsonString());q.Parameters.AddWithValue("id",ids[i]);q.ExecuteNonQuery();
    }
    using var world=new MySqlCommand("UPDATE cn100_world SET revision=@rev,globals_json=@raw WHERE singleton=1",conn);world.Parameters.AddWithValue("rev",baseline.Revision);world.Parameters.AddWithValue("raw",globals.ToJsonString());world.ExecuteNonQuery();
    var before=Capture();
    if(!before.Accounts.SequenceEqual(baseline.Accounts)||!before.Documents.SequenceEqual(baseline.Documents))throw new InvalidDataException("Source unrelated fixture records");
}
var specs=new Spec[]{
    new("zero-canonical",false,300,300,300,12,12,12),
    new("zero-both-wallet-missing",false,null,101,202,null,5,7),
    new("zero-divergent-wallet-sql-fault",false,333,77,88,44,5,7,Fault:true),
    new("positive-canonical",true,300,300,300,12,12,12),
    new("positive-foreign-missing",true,300,300,300,null,5,7),
    new("positive-same-value-old-token",true,300,300,300,12,12,12,Aba:true)
};
var cases=new List<object>();
foreach(var spec in specs){
    Restore(spec);store=new CharStore(cfg,log,root);
    var initial=Capture();
    pending=new AuthPending();auth=new AuthHttpHost(store,log,pending);stop=new CancellationTokenSource();authLoop=auth.RunAsync(stop.Token);
    listener=new TcpListener(IPAddress.Loopback,0);listener.Start();game=new GameServer(cfg,store,log,pending);gameLoop=game.RunAsync(listener,stop.Token);
    operations=[];recording=true;peerIndex=0;
    int expectedOwner=spec.OwnerWallet??spec.First+spec.Second,expectedForeign=spec.ForeignWallet??spec.Third+spec.Fourth;
    async Task Package(NativeClient c,string label,string name,bool success,bool fault=false){
        var live=(System.Collections.Concurrent.ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Hidden)!.GetValue(game)!;
        if(!live.TryGetValue(id,out var current)||current.Selected?.Id!=id||current.Account!=owner)throw new InvalidDataException("Actual source C510 owner");
        var before=Capture();long call=Now();
        if(fault)Sql("CREATE TRIGGER package_wallet_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual C510 wallet CAS failure'");
        byte[][] frames;try{frames=await c.Exchange(510,Body());}finally{if(fault)Sql("DROP TRIGGER package_wallet_fault");}
        var after=Capture();var ack=frames.FirstOrDefault(f=>f[0]==1&&Opcode(f)==510)??throw new InvalidDataException("Source original package ACK "+name);
        var expected=success?new byte[]{1,65,0}:new byte[]{0,4,0};
        if(!ack[16..].SequenceEqual(expected))throw new InvalidDataException("Source original package ACK state "+name);
        if(success){
            if(after.Revision!=before.Revision+1||Quantity(before,id,sourceItem)!=Quantity(after,id,sourceItem)+1||
                rewardIds.Any(item=>Quantity(after,id,item)!=Quantity(before,id,item)+1)||
                Wallet(after).ToJsonString()!=new JsonObject{["Owner"]=expectedOwner,["Foreign"]=expectedForeign,["Mirrors"]=new JsonArray(expectedOwner,expectedOwner,expectedForeign,expectedForeign)}.ToJsonString())
                throw new InvalidDataException("Source actual package grants and wallet reconcile "+name);
            if(!JsonNode.DeepEquals(Pool(before),Pool(after)))throw new InvalidDataException("Source ordinary package changes fixed material");
        }else if(!SameRaw(before,after))throw new InvalidDataException("Source package failure writes asset "+name);
        operations.Add(new{Kind="package",Peer=label,Selected=id,Name=name,Opcode=(ushort)510,Body=Body(),Now=call,Before=before,After=after,Frames=frames,Success=success,Fault=fault});
    }
    try{
        using(var c=await Open(owner,"owner")){
            await Select(c,0,"owner",owner);
            if(spec.Aba){
                var before=Capture();
                var online=(System.Collections.Concurrent.ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Hidden)!.GetValue(game)!;var old=online[id].Selected!;
                if(store.AddInventoryItem(owner,sibling,3037,1).Row==null||!store.RemoveInventoryItem(owner,sibling,3037,1).Ok)throw new InvalidDataException("Actual source package stale ABA setup");
                var after=Capture();var fresh=store.FindCharacter(id)!;
                if(old.StateJson!=fresh.StateJson||old.FixedMaterialRevision==fresh.FixedMaterialRevision||
                    !JsonNode.DeepEquals(Pool(before)[owner]!["Counts"],Pool(after)[owner]!["Counts"])||!before.Characters.SequenceEqual(after.Characters)||!before.Accounts.SequenceEqual(after.Accounts)||!before.Documents.SequenceEqual(after.Documents))
                    throw new InvalidDataException("Source same-value selected token ABA");
                operations.Add(new{Kind="external",Peer="owner",Selected=id,Owner=owner,Now=Now(),Before=before,After=after});
                await Package(c,"owner","stale-same-value-old-token",false);
                await Release(c,"owner");await Select(c,0,"owner",owner);
                await Package(c,"owner","fresh-after-stale-actual-package",true);
            }else{
                if(spec.Fault)await Package(c,"owner","actual-sql-rollback",false,true);
                await Package(c,"owner","actual-original-package",true);
            }
            await Package(c,"owner","duplicate-package-no-grant",false);
            await Release(c,"owner");await Select(c,0,"owner",owner);
            await Package(c,"owner","reselect-package-no-grant",false);
            await Release(c,"owner");await Select(c,1,"owner",owner);await Release(c,"owner");
        }
        using(var c=await Open(foreignOwner,"foreign")){await Select(c,0,"foreign",foreignOwner);await Release(c,"foreign");}
    }finally{await StopGame();}
    cases.Add(new{spec.Name,spec.Positive,spec.Fault,spec.Aba,Initial=initial,Operations=operations,ExpectedOwner=expectedOwner,ExpectedForeign=expectedForeign});
}
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Cases=cases,Owner=owner,ForeignOwner=foreignOwner,Id=id,Sibling=sibling,Foreign=foreign,Other=other,SourceCommit=Pin,RustCommit=rust,Complete=true}));
Console.WriteLine($"CSHARP_PACKAGE_WALLET_SOURCE_PASS cases={cases.Count} real_http_tcp=true");
record Spec(string Name,bool Positive,int? OwnerWallet,int First,int Second,int? ForeignWallet,int Third,int Fourth,bool Fault=false,bool Aba=false);
record PhysicalDocument(string Key,long Revision,string Raw);
record Physical(long Revision,string Globals,string[] Accounts,string[] Characters,PhysicalDocument[] Documents);
sealed class NativeClient:IDisposable
{
    public TcpClient Client{get;}=new();
    ushort sequence;
    public async Task<byte[]> Read(CancellationToken token)=>await Wire.ReadServerFrameAsync(Client.GetStream(),token);
    public async Task Send(ushort opcode,byte[] body,CancellationToken token)
    {
        byte[] frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),opcode);
        BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),sequence++);
        body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));
        await Client.GetStream().WriteAsync(frame,token);
    }
    public async Task<byte[][]> Exchange(ushort opcode,byte[] body)
    {
        using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));await Send(opcode,body,timeout.Token);await Send(637,[],timeout.Token);
        var frames=new List<byte[]>();for(int i=0;i<512;i++){var f=await Read(timeout.Token);if(f[0]==1&&BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1))==637)return frames.ToArray();frames.Add(f);}throw new InvalidDataException("Source C637 barrier missing");
    }
    public async Task<byte[][]> Probe()
    {
        using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));await Send(637,[],timeout.Token);
        var frames=new List<byte[]>();for(int i=0;i<512;i++){var f=await Read(timeout.Token);if(f[0]==1&&BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1))==637)return frames.ToArray();frames.Add(f);}throw new InvalidDataException("Source probe barrier missing");
    }
    public void Dispose(){Client.Dispose();}
}
