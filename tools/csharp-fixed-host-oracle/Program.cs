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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_fixed_host_source_[0-9]+$"))throw new InvalidDataException("Dedicated loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);

var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"fixed-host-source-log"));
string root=Path.Combine(dir,"fixed-host-source-world"),stateDir=Path.Combine(root,"state");Directory.CreateDirectory(stateDir);
var defaults=new ActivityControl(stateDir).Read();
var settings=defaults with {Revision=7,MasterEnabled=false,Events=defaults.Events.Select(e=>e with {Enabled=false,StartUtc=null,EndUtc=null}).ToArray()};
File.WriteAllText(Path.Combine(stateDir,"activities.json"),JsonSerializer.Serialize(settings));
var store=new CharStore(cfg,log,root);
const BindingFlags Hidden=BindingFlags.NonPublic|BindingFlags.Instance;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
var roles=new Dictionary<string,List<CharRow>>();
var modes=new[]{"full","zero","drained","foreign"};
long[] fixedIds=[3033,3034,3035,3036,3037,3262,10100115,10100116,10099773,10099774,10099775,10158124];
foreach(string owner in modes){
    if(!store.CreateAccount(owner,"tcp-test-only"))throw new InvalidDataException("Fresh fixed pool account");
    var rows=roles[owner]=[];
    for(int slot=0;slot<(owner=="full"?4:1);slot++){
        var row=store.CreateCharacter(owner,$"固定材料{roles.Count:D2}{slot:D2}",0,slot,0)!;
        var state=JsonNode.Parse(row.StateJson)!.AsObject();state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();state["gold"]=123456;state["level"]=60;state["exp"]=CharStore.TotalExpForLevel(60);
        state["inventory"]=new JsonArray(new JsonArray(65,6002,6),new JsonArray(121,3027,3));
        rows.Add((CharRow?)commit.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString(),60])??throw new InvalidDataException("Source role save"));
    }
}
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

JsonNode Globals(Physical p)=>JsonNode.Parse(p.Globals)!;
JsonObject Pool(Physical p,string owner)=>Globals(p)["AccountFixedMaterials"]![owner]!.AsObject();
JsonObject RoleState(Physical p,int id)=>JsonNode.Parse(JsonNode.Parse(p.Characters.Single(x=>JsonNode.Parse(x)!["Id"]!.GetValue<int>()==id))!["StateJson"]!.GetValue<string>())!.AsObject();
long[] Counts(Physical p,string account)=>Pool(p,account)["Counts"]!.AsArray().Select(v=>v!.GetValue<long>()).ToArray();
long Revision(Physical p,string account)=>Pool(p,account)["Revision"]!.GetValue<long>();
void PhysicalNoFixed(Physical p){
    foreach(var raw in p.Characters){
        var row=JsonNode.Parse(raw)!;var state=JsonNode.Parse(row["StateJson"]!.GetValue<string>())!;
        if((state["inventory"] as JsonArray??new()).Any(i=>i is JsonArray a&&(a[0]!.GetValue<int>() is >=363 and <=374||fixedIds.Contains(a[1]!.GetValue<long>()))))
            throw new InvalidDataException("Fixed rows duplicated in physical original role "+row["Id"]);
    }
}
var producers=new List<object>();
void Grant(string owner,int index,int slot,long amount,bool remove=false){
    var role=roles[owner][slot];var before=Capture();
    if(remove){
        var result=store.RemoveInventoryItem(owner,role.Id,fixedIds[index],amount);
        if(!result.Ok||result.Removed!=amount)throw new InvalidDataException("Actual original fixed remove "+owner+" "+fixedIds[index]);
    }else{
        var result=store.AddInventoryItem(owner,role.Id,fixedIds[index],amount);
        if(result.Row==null||result.Slot!=363+index)throw new InvalidDataException("Actual original fixed grant "+owner+" "+fixedIds[index]);
    }
    var after=Capture();var expected=Counts(before,owner);expected[index]+=remove?-amount:amount;
    if(!Counts(after,owner).SequenceEqual(expected)||Revision(after,owner)!=Revision(before,owner)+1||after.Revision!=before.Revision+1)throw new InvalidDataException("Actual source single fixed delta revision "+owner+" "+fixedIds[index]);
    foreach(string other in modes.Where(k=>k!=owner))if(!JsonNode.DeepEquals(Pool(before,other),Pool(after,other)))throw new InvalidDataException("Cross-account fixed delta");
    PhysicalNoFixed(after);
    Console.WriteLine($"SOURCE_FIXED_PRODUCER owner={owner} item={fixedIds[index]} count={expected[index]} revision={Revision(after,owner)}");producers.Add(new{Owner=owner,Role=role.Id,Item=fixedIds[index],Amount=amount,Remove=remove,Before=before,After=after});
}
for(int i=0;i<fixedIds.Length;i++){Grant("full",i,i%2,i+1);Grant("foreign",i,0,101+i);Grant("drained",i,0,1);Grant("drained",i,0,1,true);}
if(Counts(Capture(),"zero").Any(v=>v!=0)||Revision(Capture(),"zero")!=0||Counts(Capture(),"drained").Any(v=>v!=0)||Revision(Capture(),"drained")!=24)
    throw new InvalidDataException("Source original initial zero vs drained real token distinction");
var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();var game=new GameServer(cfg,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
var operations=new List<object>();bool recording=false;int peerIndex=0,cases=0,selects=0;
static ushort Opcode(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
long Now()=>DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
byte[] Move(byte from,ushort slot,uint item,uint count,byte to,ushort target){var b=new byte[28];b[0]=from;BitConverter.GetBytes(slot).CopyTo(b,1);BitConverter.GetBytes(item).CopyTo(b,3);BitConverter.GetBytes(count).CopyTo(b,7);b[11]=to;BitConverter.GetBytes(target).CopyTo(b,12);return b;}
void WireFixed(byte[] frame,Physical p,string owner){
    if(frame[0]!=0||Opcode(frame)!=13||frame[16]!=0)throw new InvalidDataException("Original main inventory N13");
    int count=BitConverter.ToUInt16(frame,19);
    if(frame.Length!=21+153*count)throw new InvalidDataException("Original main inventory shape");
    var actual=new Dictionary<int,(uint Item,uint Count)>();
    for(int i=0;i<count;i++){
        int at=21+153*i;int slot=BitConverter.ToUInt16(frame,at);uint item=BitConverter.ToUInt32(frame,at+2),n=BitConverter.ToUInt32(frame,at+6);
        if(slot>=363&&slot<=374)actual.Add(slot,(item,n));
        if(fixedIds.Contains(item)&&(slot<363||slot>374))throw new InvalidDataException("Fixed template duplicated outside original slots");
        if(item==10302653&&slot==67)throw new InvalidDataException("Expired ordinary voucher must be filtered on wire only");
    }
    var counts=Counts(p,owner);for(int i=0;i<fixedIds.Length;i++){
        if(counts[i]==0){if(actual.ContainsKey(363+i))throw new InvalidDataException("Zero fixed row must be absent");}
        else if(!actual.TryGetValue(363+i,out var row)||row.Item!=fixedIds[i]||row.Count!=counts[i])throw new InvalidDataException("Original all 12 fixed material rows mismatch "+owner+" "+i);
    }
}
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
async Task Select(NativeClient c,int slot,string label,string owner){
    var before=Capture();var body=BitConverter.GetBytes((ushort)slot);long call=Now();var frames=await c.Exchange(4,body);var after=Capture();
    if(!frames.Any(f=>f[0]==1&&Opcode(f)==4&&f[16]==1))throw new InvalidDataException("Source actual C4 "+label);
    var frame=frames.Single(f=>f[0]==0&&Opcode(f)==13&&f.Length>16&&f[16]==0);
    WireFixed(frame,after,owner);PhysicalNoFixed(after);
    var live=(System.Collections.Concurrent.ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Hidden)!.GetValue(game)!;
    int id=roles[owner][slot].Id;long? token=Revision(after,owner)!=0||Counts(after,owner).Any(v=>v!=0)?Revision(after,owner):null;
    if(!live.TryGetValue(id,out var s)||s.Selected?.Id!=id||s.Selected.FixedMaterialRevision!=token)throw new InvalidDataException("Original source selected hidden fixed token "+owner);
    if(recording){
        foreach(string account in modes)if(!JsonNode.DeepEquals(Pool(before,account),Pool(after,account)))throw new InvalidDataException("Source selection rewrites fixed pool");
        if(!before.Characters.SequenceEqual(after.Characters))throw new InvalidDataException("Source C4 read unexpectedly rewrites physical roles "+label);
        Console.WriteLine($"SOURCE_FIXED_SELECT owner={owner} slot={slot} revision={token}");operations.Add(new{Kind="select",Peer=label,Now=call,Opcode=(ushort)4,Body=body,Frames=new[]{frame},Before=before,After=after,Owner=owner,Selected=id,FixedRevision=token});
        selects++;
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
    foreach(var owner in modes){using var c=await Open(owner,"warm-"+owner);for(int slot=0;slot<roles[owner].Count;slot++){await Select(c,slot,"warm-"+owner,owner);await Release(c,"warm-"+owner);}}
}finally{await StopGame();}
// Existing valid physical source pool with an archive-lexical JSON key and
// expired ordinary data; no new authority or fixed material is synthesized.
using(var sql=new MySqlConnection(connection)){
    sql.Open();
    foreach(var owner in modes)foreach(var r in roles[owner]){
        if(owner=="full"&&(r.Id==roles[owner][2].Id||r.Id==roles[owner][3].Id))continue;
        using var read=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id",sql);read.Parameters.AddWithValue("id",r.Id);
        var physical=JsonNode.Parse((string)read.ExecuteScalar()!)!.AsObject();var state=JsonNode.Parse(physical["StateJson"]!.GetValue<string>())!.AsObject();
        state["inventory"]!.AsArray().Add(new JsonArray(67,10302653,1));state["adventure_item_expiry"]=new JsonObject{["67"]=new JsonArray(10302653,DateTimeOffset.UtcNow.ToUnixTimeSeconds()-86400)};
        state["fixed_fixture_unrelated"]=new JsonObject{["text"]="原仓库显示",["number"]=16};
        string raw=state.ToJsonString();
        if(owner=="full"&&r.Id==roles[owner][1].Id)raw=raw.Replace("\"inventory\"","\"\\u0069nventory\"");
        physical["StateJson"]=raw;
        using var update=new MySqlCommand("UPDATE cn100_characters SET snapshot_json=@raw WHERE character_id=@id",sql);update.Parameters.AddWithValue("raw",physical.ToJsonString());update.Parameters.AddWithValue("id",r.Id);update.ExecuteNonQuery();
    }
}
store=new CharStore(cfg,log,root);
var initial=Capture();PhysicalNoFixed(initial);
if(!JsonNode.Parse(initial.Characters.Single(x=>JsonNode.Parse(x)!["Id"]!.GetValue<int>()==roles["full"][1].Id))!["StateJson"]!.GetValue<string>().Contains("\\u0069nventory"))throw new InvalidDataException("Actual escaped historical source physical key was not retained");
pending=new AuthPending();auth=new AuthHttpHost(store,log,pending);stop=new CancellationTokenSource();authLoop=auth.RunAsync(stop.Token);
listener=new TcpListener(IPAddress.Loopback,0);listener.Start();game=new GameServer(cfg,store,log,pending);gameLoop=game.RunAsync(listener,stop.Token);
recording=true;peerIndex=0;
async Task CheckMove(NativeClient c,string label,int id,string name,bool allowed){
    var before=Capture();var body=Move(0,65,6002,1,0,66);long call=Now();var frames=await c.Exchange(19,body);var after=Capture();
    var wanted=allowed?Packets.MoveItemspaceAck(0,65,1,0,66):Packets.MoveItemspaceFail(2,0,0,6002);
    if(frames.Length<(allowed?2:1)||(!allowed&&frames.Length!=1)||frames[0][0]!=1||Opcode(frames[0])!=19||!frames[0][16..].SequenceEqual(wanted))throw new InvalidDataException("Original source fixed token C19 "+name+" frames "+string.Join(",",frames.Select(f=>f[0]+":"+Opcode(f))));
    if(allowed){if(after.Revision!=before.Revision+1)throw new InvalidDataException("Actual successful fresh material view move");}
    else if(after.Revision!=before.Revision||before.Globals!=after.Globals||!before.Characters.SequenceEqual(after.Characters)||!before.Accounts.SequenceEqual(after.Accounts)||!before.Documents.SequenceEqual(after.Documents))throw new InvalidDataException("Original stale fixed token reject cannot write");
    foreach(string account in modes)if(!JsonNode.DeepEquals(Pool(before,account),Pool(after,account)))throw new InvalidDataException("Ordinary move must not mutate fixed pool");
    PhysicalNoFixed(after);
    operations.Add(new{Kind="move",Peer=label,Selected=id,Name=name,Opcode=(ushort)19,Body=body,Now=call,Before=before,After=after,Frames=frames,Allowed=allowed});
    cases++;
}
try{
    foreach(string owner in modes){using var c=await Open(owner,owner);for(int slot=0;slot<roles[owner].Count;slot++){await Select(c,slot,owner,owner);await Release(c,owner);}}
    using(var c=await Open("full","full-aba")){
        int id=roles["full"][2].Id,external=roles["full"][3].Id;await Select(c,2,"full-aba","full");
        var prior=Capture();var current=store.FindCharacter(id)!;var live=(System.Collections.Concurrent.ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Hidden)!.GetValue(game)!;var oldSelected=live[id].Selected!;
        if(oldSelected.FixedMaterialRevision!=current.FixedMaterialRevision)throw new InvalidDataException("Source selected initial token");
        Grant("full",4,3,1);Grant("full",4,3,1,true);
        var after=Capture();var fresh=store.FindCharacter(id)!;
        var beforeRoles=prior.Characters.ToDictionary(x=>JsonNode.Parse(x)!["Id"]!.GetValue<int>(),x=>x);
        var afterRoles=after.Characters.ToDictionary(x=>JsonNode.Parse(x)!["Id"]!.GetValue<int>(),x=>x);
        bool counts=Counts(prior,"full").SequenceEqual(Counts(after,"full")),token=Revision(after,"full")==Revision(prior,"full")+2&&fresh.FixedMaterialRevision!=oldSelected.FixedMaterialRevision,logical=fresh.StateJson==oldSelected.StateJson;
        int lexical=roles["full"][1].Id;
        bool otherRaw=beforeRoles.Where(p=>p.Key!=lexical).All(p=>afterRoles[p.Key]==p.Value);
        var a=JsonNode.Parse(beforeRoles[lexical])!.AsObject();var b=JsonNode.Parse(afterRoles[lexical])!.AsObject();
        var aRaw=a["StateJson"]!.GetValue<string>();var bRaw=b["StateJson"]!.GetValue<string>();
        var aState=JsonNode.Parse(aRaw)!;var bState=JsonNode.Parse(bRaw)!;
        a.Remove("StateJson");b.Remove("StateJson");
        // Source actual shared fixed projection SaveFile serializes the old
        // same-account lexical key once. The source artifact proved this is
        // the only changed physical role, not the selected or external payer.
        bool lexicalOnly=aRaw.Contains("\\u0069nventory")&&aRaw.Replace("\"\\u0069nventory\"","\"inventory\"")==bRaw&&JsonNode.DeepEquals(a,b)&&JsonNode.DeepEquals(aState,bState);
        File.WriteAllBytes(Path.Combine(dir,"source-aba-observed.json"),JsonSerializer.SerializeToUtf8Bytes(new{Before=prior,After=after,Selected=id,External=external,Lexical=lexical,CountsEqual=counts,TokenChanged=token,SelectedLogicalEqual=logical,OtherRawEqual=otherRaw,LexicalOnly=lexicalOnly}));
        Console.WriteLine($"SOURCE_FIXED_ABA counts={counts} token={token} selectedLogical={logical} otherRaw={otherRaw} lexicalOnly={lexicalOnly}");
        if(!counts||!token||!logical||!otherRaw||!lexicalOnly||!prior.Accounts.SequenceEqual(after.Accounts)||!prior.Documents.SequenceEqual(after.Documents))
            throw new InvalidDataException("Original same-value ABA exact selected raw/logical preserved, only actual old lexical role key canonicalizes at the source write");
        operations.Add(new{Kind="external-aba",Peer="full-aba",Selected=id,External=external,Lexical=lexical,Owner="full",Now=Now(),Before=prior,After=after});
        await CheckMove(c,"full-aba",id,"same-value-stale-fixed-token-refuses-ordinary-move",false);
        await Release(c,"full-aba");await Select(c,2,"full-aba","full");
        await CheckMove(c,"full-aba",id,"source-fresh-hidden-token-allows-ordinary-move",true);
        await Release(c,"full-aba");await Select(c,1,"full-aba","full");await Release(c,"full-aba");
    }
}finally{await StopGame();}
if(cases!=2||selects!=10||producers.Count!=50)throw new InvalidDataException("Source incomplete full fixed host cases="+cases+" selects="+selects+" producers="+producers.Count);
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Initial=initial,Producers=producers,Operations=operations,FixedIds=fixedIds,Cases=cases,Selects=selects,SourceCommit=Pin,RustCommit=rust,Complete=true}));
Console.WriteLine($"CSHARP_FIXED_HOST_SOURCE_PASS cases={cases} selects={selects} producers={producers.Count} slots={fixedIds.Length} TCP=actual SQL=actual");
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
