using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
string Required(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidDataException("Missing isolated test environment");
bool Temporary(string value,string prefix,int count)=>value.StartsWith(prefix)&&value.Length==prefix.Length+count&&value[prefix.Length..].All(c=>c is >= '0' and <= '9' or >= 'a' and <= 'f');
if(args.Length!=1||Required("SOURCE_COMMIT")!=Pin)throw new InvalidDataException("Pinned source required");
// Fixed source metadata only, before any DB or credential setup.
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
var cap=typeof(CharStore).GetMethod("StackCapacity",BindingFlags.Static|BindingFlags.NonPublic,null,[typeof(long)],null)!;
var rules=new (int Item,int Level,int Group,int Recipe,int Rank)[]{
    (1110,36,0,2600149,1),(1111,46,0,2600151,2),(1116,36,1,2600150,1),(1117,46,1,2600152,2)};
foreach(var (item,level,group,recipe,rank) in rules){
    // CharStore.UseBagConsumable first tries RegularPotions, then
    // ExpertSupplies.Rule. These exactly four belong to the latter.
    var rule=ExpertSupplies.Rule(item);
    if(RegularPotions.Items.ContainsKey(item)||rule==null||rule.Level!=level||rule.Delay!=10000||
       rule.Key!=group||rule.Keep||rule.Title!=0||rule.Second!=0||RegularPotions.RequiresSeparateAction(item))
        throw new InvalidDataException("Original alchemy fallback rule");
    if(!ExpertJobs.FormulaFor(recipe,out var formula)||formula.Product!=item||formula.Job!=2||formula.Rank!=rank||formula.Count!=1)
        throw new InvalidDataException("Original alchemy recipe rule");
    if(JourneySupplies.Journey(item)||JourneySupplies.Shop(item)||FestivalSupplies.EventOf(item)!=0||
       CharStore.VoucherDays(item)!=0||CharStore.CategoryRange(item).Start!=65||
       CharStore.SeparateCopies(item)||(long)cap.Invoke(null,[(long)item])! != int.MaxValue||
       !ExpertSupplies.CanUse(item,"Town",0,false))
        throw new InvalidDataException("Original alchemy holding metadata");

}
if(args[0]=="--alchemy-rules-only"){Console.WriteLine("CSHARP_ORDINARY_ALCHEMY_RULE_PASS items=4 levels=36,46 groups=0,1 delay=10000");return;}
string connection=Required("CN100_MYSQL_CONNECTION");
var options=new MySqlConnectionStringBuilder(connection);
string sqlUser=Required("RUST_ORDINARY_ALCHEMY_SQL_USER"),account=Required("RUST_ORDINARY_ALCHEMY_ACCOUNT"),otherAccount=Required("RUST_ORDINARY_ALCHEMY_OTHER_ACCOUNT");
string password=Required("RUST_ORDINARY_ALCHEMY_PASSWORD"),otherPassword=Required("RUST_ORDINARY_ALCHEMY_OTHER_PASSWORD");
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=sqlUser||!Temporary(sqlUser,"cn100_audit_",12)||
   !Temporary(options.Password,"",48)||!options.Database.StartsWith("dnf100_alchemy_source_")||
   !options.Database["dnf100_alchemy_source_".Length..].All(char.IsAsciiDigit)||
   !Temporary(account,"alchemy_",8)||!Temporary(otherAccount,"alchemypeer_",8)||account==otherAccount||
   !Temporary(password,"",48)||!Temporary(otherPassword,"",48))
    throw new InvalidDataException("Dedicated isolated accounts required");
string[] macs=[Required("RUST_ORDINARY_ALCHEMY_OWNER_MAC"),Required("RUST_ORDINARY_ALCHEMY_SIBLING_MAC"),Required("RUST_ORDINARY_ALCHEMY_PEER_MAC"),Required("RUST_ORDINARY_ALCHEMY_RECONNECT_MAC")];
if(macs.Any(mac=>!Temporary(mac,"",12))||macs.Distinct().Count()!=4)throw new InvalidDataException("Temporary distinct devices required");
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"source-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount(account,password)||!store.CreateAccount(otherAccount,otherPassword))
    throw new InvalidDataException("Fresh source accounts required");
var owner=store.CreateCharacter(account,"恢复本人",0,0,0)!;
var sibling=store.CreateCharacter(account,"恢复同户",0,1,0)!;
var peer=store.CreateCharacter(otherAccount,"恢复异户",0,0,0)!;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",BindingFlags.Instance|BindingFlags.NonPublic,null,[typeof(CharRow),typeof(string)],null)!;
// Reuse the historical isolated source role initialization (80/5/80).
// This is neither natural leveling nor natural recipe/product acquisition.
foreach(var (role,id,level,mode) in new[]{(owner,account,80,0),(sibling,account,5,1),(peer,otherAccount,80,2)}){
    var current=store.SetLevel(id,role.Id,level)??throw new InvalidDataException("Source controlled existing role level");
    var state=JsonNode.Parse(current.StateJson)!.AsObject();
    state["tutorial_finished"]=true;
    state["accepted_quests"]=new JsonArray();
    state["completed_quests"]=new JsonArray();
    state["grow_type"]=1;
    var bag=state["inventory"]!.AsArray();
    (int Slot,long Item,int Count)[] holdings=mode==0?
        [(65,1110,2),(66,1111,1),(67,1116,2),(68,1117,1),(69,1110,1)]:
        [(65,1110,1),(66,1111,1),(67,1116,1),(68,1117,1)];
    var original=CharStore.GetInventory(current);
    foreach(var (slot,item,count) in holdings){
        if(original.Any(v=>v.Slot==slot)||!CharStore.AllowedBagPosition(current,item,slot)||CharStore.LockedInBag(current,slot))
            throw new InvalidDataException("Source original legal existing product slot");
        bag.Add(new JsonArray(slot,item,count));
    }
    if(mode==0){
        if(state["inventory_locks"]!=null&&state["inventory_locks"] is not JsonObject{Count:0})
            throw new InvalidDataException("Unexpected initial inventory locks");
        state["inventory_locks"]=new JsonObject{["69"]=true};
    }
    if(commit.Invoke(store,[store.FindCharacter(current.Id)!,state.ToJsonString()])==null)
        throw new InvalidDataException("Source persisted controlled existing ordinary products");
}
Physical Capture(){
    using var sql=new MySqlConnection(connection);sql.Open();
    string[] Rows(string query){using var cmd=new MySqlCommand(query,sql);using var reader=cmd.ExecuteReader();var values=new List<string>();while(reader.Read())values.Add(reader.GetString(0));return values.ToArray();}
    var accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id");
    var characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id");
    var documents=new List<PhysicalDocument>();
    using(var cmd=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))
    using(var reader=cmd.ExecuteReader())while(reader.Read())documents.Add(new(reader.GetString(0),reader.GetInt64(1),reader.GetString(2)));
    using var world=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql);using var w=world.ExecuteReader();
    if(!w.Read())throw new InvalidDataException("Isolated physical fixture");
    return new(w.GetInt64(0),w.GetString(1),accounts,characters,documents.ToArray());
}
var initial=Capture();
var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
var game=new GameServer(cfg,store,log,pending);
var defaults=game.Activities.Read();
game.Activities.Update(defaults.Revision,false,defaults.Events.Select(e=>e with{Enabled=false}).ToArray());
var gameLoop=game.RunAsync(listener,stop.Token);
var clients=new Dictionary<string,NativeClient>();
var cases=new List<object>();
static ushort Opcode(byte[] frame)=>BinaryPrimitives.ReadUInt16LittleEndian(frame.AsSpan(1));
static byte[][] UseFrames(byte[][] frames,bool setup)=>frames.Where(f=>f[0]==1&&Opcode(f)==44||!setup&&f[0]==0&&Opcode(f)==14).ToArray();
async Task Open(string label,int index,string id,string pw){
    string mac=macs[index];
    byte[] loginBody=JsonSerializer.SerializeToUtf8Bytes(new{account=id,password=pw,mac});
    using(var http=new TcpClient()){
        await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);
        using var stream=http.GetStream();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
        byte[] head=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {loginBody.Length}\r\nConnection: close\r\n\r\n");
        await stream.WriteAsync(head,timeout.Token);await stream.WriteAsync(loginBody,timeout.Token);
        using var memory=new MemoryStream();await stream.CopyToAsync(memory,timeout.Token);
        if(!Encoding.UTF8.GetString(memory.ToArray()).StartsWith("HTTP/1.1 200 "))throw new InvalidDataException("Source HTTP login rejected");
    }
    var c=new NativeClient();await c.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);
    using var timeout2=new CancellationTokenSource(TimeSpan.FromSeconds(20));
    var welcome=await c.Read(timeout2.Token);
    if(welcome[0]!=1||Opcode(welcome)!=1)throw new InvalidDataException("Source welcome missing");
    await c.Send(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray(),timeout2.Token);
    var mid=new List<byte>();Wire.PutU32(mid,(uint)id.Length);mid.AddRange(Encoding.ASCII.GetBytes(id));mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);
    var login=await c.Exchange(1,mid.ToArray());
    if(!login.Any(f=>f[0]==1&&Opcode(f)==1&&f[16]==1))throw new InvalidDataException("Source TCP login rejected");
    var roster=await c.Exchange(8,[]);if(!roster.Any(f=>Opcode(f)==2))throw new InvalidDataException("Source roster missing");
    clients.Add(label,c);
}
byte[] Use(ushort slot,uint item,bool compact=false){
    var result=new List<byte>();Wire.PutU16(result,slot);if(!compact)result.Add(0);
    Wire.PutU32(result,1);Wire.PutU32(result,item);if(!compact)result.AddRange(new byte[4]);return result.ToArray();
}
int consumed=0,rollbacks=0;var consumedByItem=new Dictionary<long,int>();
async Task Step(string label,string name,ushort op,byte[] body,bool? success=null,int roleId=0,bool setup=false,bool sqlFault=false,bool wait=false){
    Console.WriteLine("ALCHEMY_CASE "+name);
    if(wait)await Task.Delay(10200);
    var now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var before=Capture();
    void Sql(string command){using var sql=new MySqlConnection(connection);sql.Open();using var cmd=new MySqlCommand(command,sql);cmd.ExecuteNonQuery();}
    if(sqlFault){
        Sql("CREATE TABLE alchemy_attempts(marker INT NOT NULL) ENGINE=MyISAM");
        Sql("CREATE TRIGGER ordinary_alchemy_fault BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN INSERT INTO alchemy_attempts VALUES(1); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated alchemy failure'; END");
    }
    byte[][] own;
    try{
        var actual=await clients[label].Exchange(op,body);
        if(op==4){
            var expectedRole=label=="sibling"?sibling.Id:label=="peer"?peer.Id:owner.Id;
            var ack=actual.Single(f=>f[0]==1&&Opcode(f)==4);
            if(ack[16]!=1||BitConverter.ToUInt16(ack,25)!=(ushort)expectedRole)
                throw new InvalidDataException("Source actual selected role");
        }
        own=UseFrames(actual,setup);
    }
    finally{
        if(sqlFault){
            Sql("DROP TRIGGER ordinary_alchemy_fault");
            using var checkSql=new MySqlConnection(connection);checkSql.Open();
            using var check=new MySqlCommand("SELECT COUNT(*) FROM alchemy_attempts",checkSql);
            if(Convert.ToInt32(check.ExecuteScalar())!=1)throw new InvalidDataException("Actual original alchemy failure not attempted");
            rollbacks++;
            Sql("DROP TABLE alchemy_attempts");
        }
    }
    var notifications=new Dictionary<string,byte[][]>();
    foreach(var (key,c) in clients){
        if(key==label)continue;
        var received=UseFrames(await c.Probe(),true);
        notifications.Add(key,received);
        if(received.Length!=0)throw new InvalidDataException("Source private recovery viewer boundary "+name);
    }
    var after=Capture();
    if(success.HasValue){
        var expected=success.Value?new[]{((byte)1,(ushort)44),((byte)0,(ushort)14)}:new[]{((byte)1,(ushort)44)};
        if(!own.Select(f=>(f[0],Opcode(f))).SequenceEqual(expected)||own[0][16]!=(success.Value?1:0))
            throw new InvalidDataException("Source recovery response boundary "+name);
        if(!success.Value&&JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after))
            throw new InvalidDataException("Source rejected recovery changed durable state "+name);
        if(success.Value){
            var previous=before.Characters.Select(raw=>JsonSerializer.Deserialize<CharRow>(raw)!).Single(r=>r.Id==roleId);
            var current=store.FindCharacter(roleId)!;
            int slot=BitConverter.ToUInt16(body,0);
            var prior=CharStore.GetInventory(previous);
            var original=prior.Single(r=>r.Slot==slot);
            var expectedRows=prior.Where(r=>r.Slot!=slot).ToList();
            if(original.Count>1)expectedRows.Add((original.Slot,original.ItemId,original.Count-1));
            if(!CharStore.GetInventory(current).OrderBy(r=>r.Slot).SequenceEqual(expectedRows.OrderBy(r=>r.Slot)))
                throw new InvalidDataException("Source consumption exactly one existing copy "+name);
            var oldState=JsonNode.Parse(previous.StateJson)!.AsObject();var newState=JsonNode.Parse(current.StateJson)!.AsObject();
            oldState.Remove("inventory");newState.Remove("inventory");
            if(!JsonNode.DeepEquals(oldState,newState)||!before.Accounts.SequenceEqual(after.Accounts)||
              !before.Characters.Where(raw=>JsonSerializer.Deserialize<CharRow>(raw)!.Id!=roleId).SequenceEqual(
               after.Characters.Where(raw=>JsonSerializer.Deserialize<CharRow>(raw)!.Id!=roleId)))
                throw new InvalidDataException("Source unrelated original state changed "+name);
            if(after.Revision!=before.Revision+1||before.Globals!=after.Globals||
               !before.Documents.SequenceEqual(after.Documents))
                throw new InvalidDataException("Source alchemy unrelated persistent state changed");
            consumed++;
            consumedByItem[original.ItemId]=consumedByItem.GetValueOrDefault(original.ItemId)+1;
        }
    }
    cases.Add(new{Name=name,Label=label,Opcode=op,Body=body,Now=now,Setup=setup,Own=own,Peers=notifications,Before=before,After=after,Success=success,SqlFault=sqlFault,Wait=wait,Role=roleId});
}
try{
    await Open("owner",0,account,password);await Open("sibling",1,account,password);await Open("peer",2,otherAccount,otherPassword);
    await Step("owner","unselected-alchemy",44,Use(65,1110),false);
    await Step("owner","owner-select",4,[0,0],setup:true);
    await Step("sibling","sibling-select",4,[1,0],setup:true);
    await Step("peer","peer-select",4,[0,0],setup:true);
    await Step("owner","wrong-alchemy-template",44,Use(65,1111),false);
    await Step("owner","locked-alchemy",44,Use(69,1110,true),false);
    await Step("owner","alchemy-write-failure",44,Use(65,1110),false,sqlFault:true);
    await Step("owner","owner-low-hp-first",44,Use(65,1110),true,owner.Id);
    await Step("owner","high-hp-shared-cooldown",44,Use(66,1111),false);
    await Step("owner","owner-low-mp-independent",44,Use(67,1116,true),true,owner.Id);
    await Step("owner","high-mp-shared-cooldown",44,Use(68,1117),false);
    await Step("sibling","low-level-hp-low",44,Use(65,1110),false);
    await Step("sibling","low-level-hp-high",44,Use(66,1111),false);
    await Step("sibling","low-level-mp-low",44,Use(67,1116),false);
    await Step("sibling","low-level-mp-high",44,Use(68,1117),false);
    await Step("peer","peer-own-hp-high",44,Use(66,1111),true,peer.Id);
    await Step("peer","peer-own-mp-high",44,Use(68,1117,true),true,peer.Id);
    await Step("owner","owner-hp-real-expiry",44,Use(66,1111),true,owner.Id,wait:true);
    await Step("owner","owner-mp-real-expiry",44,Use(68,1117,true),true,owner.Id);
    await Step("owner","low-hp-blocked-by-high",44,Use(65,1110),false);
    await Step("owner","low-mp-blocked-by-high",44,Use(67,1116),false);
    await Step("owner","owner-roster",7,[],setup:true);
    await Step("owner","owner-reselect",4,[0,0],setup:true);
    await Step("owner","owner-hp-last-after-reselect",44,Use(65,1110,true),true,owner.Id);
    clients["owner"].Dispose();clients.Remove("owner");
    for(int i=0;i<60&&game.IsOnline(owner.Id);i++)await Task.Delay(50);
    if(game.IsOnline(owner.Id))throw new InvalidDataException("Source owner not disconnected");
    foreach(var c in clients.Values)if(UseFrames(await c.Probe(),true).Length!=0)
        throw new InvalidDataException("Source private alchemy replay on disconnect");
    cases.Add(new{Name="disconnect",Label="owner",Opcode=0,Body=Array.Empty<byte>(),Now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds(),Setup=true,Own=Array.Empty<byte[]>(),Peers=new Dictionary<string,byte[][]>()});
    await Open("reconnect",3,account,password);
    await Step("reconnect","reconnect-select",4,[0,0],setup:true);
    await Step("reconnect","owner-mp-last-after-relogin",44,Use(67,1116),true,owner.Id);
    await Step("reconnect","owner-hp-empty",44,Use(65,1110),false);
    await Step("reconnect","owner-mp-empty",44,Use(67,1116),false);
    if(store.FindCharacter(owner.Id)!.Level!=80||store.FindCharacter(sibling.Id)!.Level!=5||store.FindCharacter(peer.Id)!.Level!=80)
        throw new InvalidDataException("Source controlled initial levels changed");
}finally{
    foreach(var c in clients.Values)c.Dispose();
    auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;
}
if(cases.Count!=29||consumed!=8||rollbacks!=1||consumedByItem.Count!=4||
   consumedByItem.Values.Any(n=>n!=2))
    throw new InvalidDataException("Incomplete isolated source alchemy cases");
string rust=Required("RUST_COMMIT");
if(!Temporary(rust,"",40))throw new InvalidDataException("Exact Rust commit");
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Cases=cases,AlchemyOnly=true}));
Console.WriteLine("CSHARP_ORDINARY_ALCHEMY_PASS cases=29 consumed=8 each=2 rollback=1 levels=80,5");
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
