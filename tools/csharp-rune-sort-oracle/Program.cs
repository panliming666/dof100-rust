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
string connection=Required("CN100_MYSQL_CONNECTION");
var options=new MySqlConnectionStringBuilder(connection);
string sqlUser=Required("RUST_RUNE_SORT_SQL_USER"),account=Required("RUST_RUNE_SORT_ACCOUNT"),otherAccount=Required("RUST_RUNE_SORT_OTHER_ACCOUNT");
string password=Required("RUST_RUNE_SORT_PASSWORD"),otherPassword=Required("RUST_RUNE_SORT_OTHER_PASSWORD");
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=sqlUser||!Temporary(sqlUser,"cn100_audit_",12)||
   !Temporary(options.Password,"",48)||!options.Database.StartsWith("dnf100_rune_sort_source_")||
   !options.Database["dnf100_rune_sort_source_".Length..].All(char.IsAsciiDigit)||
   !Temporary(account,"runesort_",8)||!Temporary(otherAccount,"runesortpeer_",8)||account==otherAccount||
   !Temporary(password,"",48)||!Temporary(otherPassword,"",48))
    throw new InvalidDataException("Dedicated isolated accounts required");
string[] macs=[Required("RUST_RUNE_SORT_OWNER_MAC"),Required("RUST_RUNE_SORT_SIBLING_MAC"),Required("RUST_RUNE_SORT_PEER_MAC"),Required("RUST_RUNE_SORT_RECONNECT_MAC")];
if(macs.Any(mac=>!Temporary(mac,"",12))||macs.Distinct().Count()!=4)throw new InvalidDataException("Temporary distinct devices required");
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"source-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount(account,password)||!store.CreateAccount(otherAccount,otherPassword))
    throw new InvalidDataException("Fresh source accounts required");
var owner=store.CreateCharacter(account,"排序本人",0,0,0)!;
var sibling=store.CreateCharacter(account,"排序同户",0,1,0)!;
var peer=store.CreateCharacter(otherAccount,"排序路人",0,0,0)!;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",BindingFlags.Instance|BindingFlags.NonPublic,null,[typeof(CharRow),typeof(string)],null)!;
foreach(var (role,id,mode) in new[]{(owner,account,0),(sibling,account,1),(peer,otherAccount,2)}){
    var current=store.SetLevel(id,role.Id,100)??throw new InvalidDataException("Source legitimate role level");
    var state=JsonNode.Parse(current.StateJson)!.AsObject();
    state["tutorial_finished"]=true;
    state["accepted_quests"]=new JsonArray(3181);
    state["completed_quests"]=new JsonArray();
    state["grow_type"]=1;
    var bag=new List<CharStore.TalismanItem>();var worn=new List<CharStore.TalismanItem>();
    if(mode==0){
      bag.Add(new(11,100400003,[2,3,4]));
      bag.Add(new(7,100400002,[3,4,5]));
      bag.Add(new(3,100400002,[1,2,3]));
      bag.Add(new(102,10605129,[]));
      bag.Add(new(99,10605126,[]));
      bag.Add(new(320,10605126,[]));
      worn.Add(new(34,100400002,[1,2,3]));
    }else if(mode==1){
      bag.Add(new(79,100400003,[2,3,4]));
      bag.Add(new(319,10605129,[]));
    }
    state["talisman_inventory"]=JsonSerializer.SerializeToNode(bag);
    state["worn_talisman"]=JsonSerializer.SerializeToNode(worn);
    if(commit.Invoke(store,[store.FindCharacter(current.Id)!,state.ToJsonString()])==null)
        throw new InvalidDataException("Source persisted ordinary original copies");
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
static byte[][] SortFrames(byte[][] frames)=>frames.Where(f=>f[0]==0&&Opcode(f)==13&&f[16]==46||f[0]==1&&Opcode(f)==20).ToArray();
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
byte[] Sort(byte order=0)=>[6,0,0,0,16,46,24,0,32,order];
async Task Step(string label,string name,ushort op,byte[] body,bool? success=null,int roleId=0,bool setup=false,bool sqlFault=false){
    Console.WriteLine("RUNE_SORT_CASE "+name);
    var now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var before=Capture();
    void Sql(string command){using var sql=new MySqlConnection(connection);sql.Open();using var cmd=new MySqlCommand(command,sql);cmd.ExecuteNonQuery();}
    if(sqlFault)Sql("CREATE TRIGGER rune_sort_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated sort failure'");
    byte[][] own;
    try{own=SortFrames(await clients[label].Exchange(op,body));}
    finally{if(sqlFault)Sql("DROP TRIGGER rune_sort_fault");}
    var notifications=new Dictionary<string,byte[][]>();
    foreach(var (key,c) in clients){
        if(key==label)continue;
        var received=SortFrames(await c.Probe());
        notifications.Add(key,received);
        if(received.Length!=0)throw new InvalidDataException("Source private sort viewer boundary "+name);
    }
    var after=Capture();
    if(success.HasValue){
        var expected=success.Value?new[]{((byte)0,(ushort)13),((byte)1,(ushort)20)}:new[]{((byte)1,(ushort)20)};
        if(!own.Select(f=>(f[0],Opcode(f))).SequenceEqual(expected))throw new InvalidDataException("Source sort response boundary "+name);
        if(own[^1][16]!=(success.Value?1:0))throw new InvalidDataException("Source exact sort ACK "+name);
        if(!success.Value&&JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after))
            throw new InvalidDataException("Source rejected sort changed durable state "+name);
        if(success.Value){
            var previous=before.Characters.Select(raw=>JsonSerializer.Deserialize<CharRow>(raw)!).Single(r=>r.Id==roleId);
            var current=store.FindCharacter(roleId)!;
            var prior=CharStore.GetTalismanItems(previous);
            var result=CharStore.GetTalismanItems(current);
            var ordered=prior.Where(r=>r.Slot>=320).ToList();
            foreach(var group in new[]{prior.Where(r=>r.Slot<80).OrderBy(r=>r.Item),prior.Where(r=>r.Slot>=80&&r.Slot<320).OrderBy(r=>r.Item)}){
                int slot=group.Any()&&group.First().Slot>=80?80:0;
                foreach(var r in group)ordered.Add(r with{Slot=slot++});
            }
            if(JsonSerializer.Serialize(result)!=JsonSerializer.Serialize(ordered)||
               JsonSerializer.Serialize(CharStore.GetWornTalismans(previous))!=JsonSerializer.Serialize(CharStore.GetWornTalismans(current)))
                throw new InvalidDataException("Source original ordered copies and worn state "+name);
            var oldState=JsonNode.Parse(previous.StateJson)!.AsObject();var newState=JsonNode.Parse(current.StateJson)!.AsObject();
            oldState.Remove("talisman_inventory");newState.Remove("talisman_inventory");
            if(!JsonNode.DeepEquals(oldState,newState)||!before.Accounts.SequenceEqual(after.Accounts)||
              !before.Characters.Where(raw=>JsonSerializer.Deserialize<CharRow>(raw)!.Id!=roleId).SequenceEqual(
               after.Characters.Where(raw=>JsonSerializer.Deserialize<CharRow>(raw)!.Id!=roleId)))
                throw new InvalidDataException("Source unrelated original state changed "+name);
        }
    }
    cases.Add(new{Name=name,Label=label,Opcode=op,Body=body,Now=now,Setup=setup,Own=own,Peers=notifications,Before=before,After=after,Success=success,SqlFault=sqlFault});
}
try{
    await Open("owner",0,account,password);await Open("sibling",1,account,password);await Open("peer",2,otherAccount,otherPassword);
    await Step("owner","unselected-reject",20,Sort(),false);
    await Step("owner","owner-select",4,[0,0],setup:true);
    await Step("sibling","sibling-select",4,[1,0],setup:true);
    await Step("peer","peer-select",4,[0,0],setup:true);
    await Step("owner","wrong-order-reject",20,Sort(1),false);
    await Step("owner","sql-fault-reject",20,Sort(),false,sqlFault:true);
    await Step("owner","stable-mixed-sort",20,Sort(),true,owner.Id);
    await Step("owner","repeat-sort",20,Sort(),true,owner.Id);
    await Step("sibling","same-account-own-sort",20,Sort(),true,sibling.Id);
    await Step("peer","different-account-empty-own-sort",20,Sort(),true,peer.Id);
    await Step("owner","return-roster",7,[],setup:true);
    await Step("owner","roster-sort-reject",20,Sort(),false);
    await Step("owner","owner-reselect",4,[0,0],setup:true);
    await Step("owner","persisted-owner-sort",20,Sort(),true,owner.Id);
    clients["owner"].Dispose();clients.Remove("owner");
    for(int i=0;i<60&&game.IsOnline(owner.Id);i++)await Task.Delay(50);
    if(game.IsOnline(owner.Id))throw new InvalidDataException("Source owner did not disconnect");
    foreach(var c in clients.Values)if(SortFrames(await c.Probe()).Length!=0)throw new InvalidDataException("Source private sort replay on disconnect");
    cases.Add(new{Name="disconnect",Label="owner",Opcode=0,Body=Array.Empty<byte>(),Now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds(),Setup=true,Own=Array.Empty<byte[]>(),Peers=new Dictionary<string,byte[][]>()});
    await Open("reconnect",3,account,password);
    await Step("reconnect","reconnect-select",4,[0,0],setup:true);
    await Step("reconnect","reconnect-sort",20,Sort(),true,owner.Id);
}finally{
    foreach(var c in clients.Values)c.Dispose();
    auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;
}
if(cases.Count!=17)throw new InvalidDataException("Incomplete isolated sort source cases");
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,Initial=initial,Cases=cases}));
Console.WriteLine($"CSHARP_RUNE_SORT_PASS cases={cases.Count}");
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
