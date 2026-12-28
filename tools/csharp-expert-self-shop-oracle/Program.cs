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
string sqlUser=Required("RUST_STALL_SQL_USER"),account=Required("RUST_STALL_ACCOUNT"),otherAccount=Required("RUST_STALL_OTHER_ACCOUNT");
string password=Required("RUST_STALL_PASSWORD"),otherPassword=Required("RUST_STALL_OTHER_PASSWORD");
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=sqlUser||!Temporary(sqlUser,"cn100_audit_",12)||
   !Temporary(options.Password,"",48)||!options.Database.StartsWith("dnf100_stall_source_")||
   !options.Database["dnf100_stall_source_".Length..].All(char.IsAsciiDigit)||
   !Temporary(account,"stall_",8)||!Temporary(otherAccount,"stallpeer_",8)||account==otherAccount||
   !Temporary(password,"",48)||!Temporary(otherPassword,"",48))
    throw new InvalidDataException("Dedicated isolated accounts required");
string[] macs=[Required("RUST_STALL_OWNER_MAC"),Required("RUST_STALL_SIBLING_MAC"),Required("RUST_STALL_PEER_MAC"),Required("RUST_STALL_RECONNECT_MAC")];
if(macs.Any(mac=>!Temporary(mac,"",12))||macs.Distinct().Count()!=4)throw new InvalidDataException("Temporary distinct devices required");
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"source-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount(account,password)||!store.CreateAccount(otherAccount,otherPassword))
    throw new InvalidDataException("Fresh source accounts required");
var owner=store.CreateCharacter(account,"店铺本人",9,0,CharStore.NormalizeCareer(9,1))!;
var sibling=store.CreateCharacter(account,"店铺同户",9,1,CharStore.NormalizeCareer(9,1))!;
var peer=store.CreateCharacter(otherAccount,"店铺路人",9,0,CharStore.NormalizeCareer(9,1))!;
var enchanter=store.CreateCharacter(account,"店铺附魔本人",9,2,CharStore.NormalizeCareer(9,1))!;
var withSkills=typeof(CharStore).GetMethod("WithSkillsAndSpSpent",BindingFlags.Static|BindingFlags.NonPublic)!;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",BindingFlags.Instance|BindingFlags.NonPublic,null,[typeof(CharRow),typeof(string)],null)!;
foreach(var (role,durability) in new[]{(owner,240),(sibling,0)}){
    var current=store.SetLevel(account,role.Id,80)??throw new InvalidDataException("Source legitimate role level");
    var state=JsonNode.Parse(current.StateJson)!.AsObject();
    state["tutorial_finished"]=true;
    state["accepted_quests"]=new JsonArray();
    state["completed_quests"]=new JsonArray();
    // Established ordinary source machine state in the isolated fixture.
    // No shop command creates/repairs a machine or consumes/credits assets.
    state["expert_job"]=new JsonObject{["id"]=3,["exp"]=700,["level"]=8,["machine_level"]=3,["durability"]=durability,["giveups"]=0,["recipes"]=new JsonArray()};
    var skills=CharStore.GetSkills(current);
    ExpertJobs.LearnSkill(current,ExpertJobs.Paths.Single(p=>p.Id==3),skills);
    var seeded=(string)withSkills.Invoke(null,[state.ToJsonString(),skills,CharStore.GetSpSpent(current)])!;
    if(commit.Invoke(store,[store.FindCharacter(current.Id)!,seeded])==null)throw new InvalidDataException("Source persisted ordinary machine fixture");
}
// Independent pre-existing legitimate profession record in the synthetic source world.
{
    var current=store.SetLevel(account,enchanter.Id,60)??throw new InvalidDataException("Source legitimate enchanter level");
    var state=JsonNode.Parse(current.StateJson)!.AsObject();
    state["tutorial_finished"]=true;
    state["accepted_quests"]=new JsonArray();
    state["completed_quests"]=new JsonArray();
    state["expert_job"]=new JsonObject{["id"]=1,["exp"]=500,["level"]=6,["machine_level"]=6,["durability"]=100,["giveups"]=0,["recipes"]=new JsonArray(10015130,10015129)};
    var skills=CharStore.GetSkills(current);
    ExpertJobs.LearnSkill(current,ExpertJobs.Paths.Single(p=>p.Id==1),skills);
    var seeded=(string)withSkills.Invoke(null,[state.ToJsonString(),skills,CharStore.GetSpSpent(current)])!;
    if(commit.Invoke(store,[store.FindCharacter(current.Id)!,seeded])==null)throw new InvalidDataException("Source persisted ordinary enchanter fixture");
}
var enchanting=store.FindCharacter(enchanter.Id)!;
if(ExpertJobs.Current(enchanting)!=1||ExpertJobs.State(enchanting)?["machine_level"]?.GetValue<int>()!=6||
   ExpertJobs.State(enchanting)?["durability"]?.GetValue<int>()!=100||ExpertJobs.Details(enchanting).Length!=20)
    throw new InvalidDataException("Actual source ordinary enchanter fixture changed");
var original=store.FindCharacter(owner.Id)!;
if(ExpertJobs.Current(original)!=3||ExpertJobs.State(original)?["machine_level"]?.GetValue<int>()!=3||
   ExpertJobs.State(original)?["durability"]?.GetValue<int>()!=240||ExpertJobs.Details(original).Length!=10)
    throw new InvalidDataException("Actual source ordinary machine fixture changed");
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
static byte[][] ShopFrames(byte[][] frames)=>frames.Where(f=>f[0]==0&&(Opcode(f) is 205 or 525 or 526)||f[0]==1&&(Opcode(f) is 590 or 591 or 592)).ToArray();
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
byte[] Area(byte area,ushort x,ushort y){var b=new byte[20];BitConverter.GetBytes(38u).CopyTo(b,0);b[4]=area;BitConverter.GetBytes(x).CopyTo(b,5);BitConverter.GetBytes(y).CopyTo(b,7);b[9]=5;return b;}
byte[] Move(ushort x,ushort y){var b=new byte[7];BitConverter.GetBytes(x).CopyTo(b,0);BitConverter.GetBytes(y).CopyTo(b,2);b[4]=2;return b;}
byte[] Stall(byte grade=3,ushort x=622,ushort y=196,byte kind=0){var b=new byte[16];b[0]=kind;b[1]=1;b[5]=grade;BitConverter.GetBytes(x).CopyTo(b,10);BitConverter.GetBytes(y).CopyTo(b,12);b[14]=255;b[15]=255;return b;}
byte[] Enter(int id)=>BitConverter.GetBytes(checked((ushort)id));
async Task Step(string label,string name,ushort op,byte[] body,(byte Class,ushort Op)[] expected,string[]? viewers=null,bool setup=false){
    Console.WriteLine("STALL_CASE "+name);
    var now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var before=Capture();
    var own=ShopFrames(await clients[label].Exchange(op,body));
    // Setup may publish profession N205 independently; compare only actual
    // shop objects there, with every C590-592 own frame retained.
    if(setup)own=own.Where(f=>Opcode(f)!=205).ToArray();
    var notifications=new Dictionary<string,byte[][]>();
    foreach(var (key,c) in clients){
        if(key==label)continue;
        var received=ShopFrames(await c.Probe());
        if(setup)received=received.Where(f=>Opcode(f)!=205).ToArray();
        notifications.Add(key,received);
        bool expectedPeer=viewers?.Contains(key)==true;
        if(received.Length!=(expectedPeer?1:0)||(expectedPeer&&Opcode(received[0])!=(op==592?526:525)))
            throw new InvalidDataException("Source public stall viewer boundary "+name);
    }
    if(!own.Select(f=>(f[0],Opcode(f))).SequenceEqual(expected))throw new InvalidDataException("Source stall response boundary "+name);
    if(op==590){
        var ack=own.Single(f=>f[0]==1&&Opcode(f)==590);
        byte[] wanted=expected.Length==3?[1]:[0,20,0];
        if(!ack[16..].SequenceEqual(wanted))throw new InvalidDataException("Source exact open ACK "+name);
    }
    if(op==591){
        var ack=own.Single(f=>f[0]==1&&Opcode(f)==591);
        byte[] wanted=name.Contains("reject")?[0,20,0]:[1,0,3,0,0,0,0,240,0,0,0];
        if(!ack[16..].SequenceEqual(wanted))throw new InvalidDataException("Source exact enter ACK "+name);
    }
    var after=Capture();
    if(op is 590 or 591 or 592 && JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after))
        throw new InvalidDataException("Source self stall changed durable state "+name);
    cases.Add(new{Name=name,Label=label,Opcode=op,Body=body,Now=now,Setup=setup,Own=own,Peers=notifications,Before=before,After=after});
}
(byte,ushort)[] Deny(ushort op)=>[(1,op)];
(byte,ushort)[] Opened()=>[(0,205),(0,525),(1,590)];
(byte,ushort)[] Entered()=>[(1,591)];
try{
    await Open("owner",0,account,password);await Open("sibling",1,account,password);await Open("peer",2,otherAccount,otherPassword);
    await Step("owner","unselected-open-reject",590,Stall(),Deny(590));
    await Step("owner","unselected-enter-reject",591,Enter(owner.Id),Deny(591));
    await Step("owner","unselected-close-silent",592,[],[]);
    await Step("owner","owner-select",4,[0,0],[],setup:true);
    await Step("sibling","sibling-select",4,[1,0],[],setup:true);
    await Step("peer","peer-select",4,[0,0],[],setup:true);
    await Step("owner","owner-public-town",36,Area(0,622,196),[],setup:true);
    await Step("peer","peer-public-town",36,Area(0,630,200),[],setup:true);
    await Step("owner","malformed-open-reject",590,[0],Deny(590));
    await Step("owner","wrong-grade-reject",590,Stall(2),Deny(590));
    await Step("owner","far-position-reject",590,Stall(x:2000),Deny(590));
    await Step("owner","ordinary-open",590,Stall(),Opened(),["peer"]);
    await Step("owner","self-enter",591,Enter(owner.Id),Entered());
    await Step("peer","other-owner-enter-reject",591,Enter(owner.Id),Deny(591));
    await Step("owner","malformed-close-silent",592,[1],[]);
    await Step("owner","self-enter-after-invalid-close",591,Enter(owner.Id),Entered());
    await Step("sibling","sibling-public-replay",36,Area(0,630,200),[(0,525)],setup:true);
    await Step("sibling","zero-durability-reject",590,Stall(x:630,y:200),Deny(590));
    await Step("sibling","same-account-other-role-enter-reject",591,Enter(owner.Id),Deny(591));
    await Step("owner","normal-close",592,[],[(0,526)],["peer","sibling"]);
    await Step("owner","repeat-close-silent",592,[],[]);
    await Step("owner","enter-closed-reject",591,Enter(owner.Id),Deny(591));
    await Step("owner","reopen",590,Stall(),Opened(),["peer","sibling"]);
    await Step("owner","same-area-move",35,Move(650,210),[],setup:true);
    await Step("owner","enter-after-move",591,Enter(owner.Id),Entered());
    await Step("owner","leave-public-area",36,Area(1,450,234),[],setup:true);
    await Step("owner","enter-after-leave-reject",591,Enter(owner.Id),Deny(591));
    await Step("owner","return-public-area",36,Area(0,622,196),[],setup:true);
    await Step("owner","open-before-reselect",590,Stall(),Opened(),["peer","sibling"]);
    await Step("owner","return-roster",7,[],[],setup:true);
    await Step("owner","reselect-role",4,[0,0],[],setup:true);
    await Step("owner","enter-after-reselect-reject",591,Enter(owner.Id),Deny(591));
    await Step("owner","public-before-disconnect",36,Area(0,622,196),[],setup:true);
    await Step("owner","open-before-disconnect",590,Stall(),Opened(),["peer","sibling"]);
    clients["owner"].Dispose();clients.Remove("owner");
    for(int i=0;i<60&&game.IsOnline(owner.Id);i++)await Task.Delay(50);
    if(game.IsOnline(owner.Id))throw new InvalidDataException("Source owner did not disconnect");
    var gone=new Dictionary<string,byte[][]>();
    foreach(var (key,c) in clients){
        var notices=(await c.Probe()).Where(f=>f[0]==0&&Opcode(f)==6&&f[16..].SequenceEqual(Enter(owner.Id))).ToArray();
        if(notices.Length!=1)throw new InvalidDataException("Source disconnected public actor retained");
        gone.Add(key,notices);
    }
    cases.Add(new{Name="disconnect",Label="owner",Opcode=0,Body=Array.Empty<byte>(),Now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds(),Setup=true,Own=Array.Empty<byte[]>(),Peers=gone});
    await Open("reconnect",3,account,password);
    await Step("reconnect","reconnect-select",4,[0,0],[],setup:true);
    await Step("reconnect","reconnect-public",36,Area(0,622,196),[],setup:true);
    await Step("reconnect","enter-after-reconnect-reject",591,Enter(owner.Id),Deny(591));
    await Step("reconnect","kind3-wrong-job-reject",590,Stall(kind:3),Deny(590));
    await Step("reconnect","kind3-return-roster",7,[],[],setup:true);
    await Step("reconnect","kind3-owner-select",4,[2,0],[],setup:true);
    await Step("reconnect","kind3-owner-public",36,Area(0,622,196),[],setup:true);
    await Step("reconnect","kind3-wrong-grade-reject",590,Stall(5,kind:3),Deny(590));
    await Step("reconnect","kind3-open",590,Stall(6,kind:3),Opened(),["peer","sibling"]);
    await Step("reconnect","kind3-self-enter-reject",591,Enter(enchanter.Id),Deny(591));
    await Step("peer","kind3-other-enter-reject",591,Enter(enchanter.Id),Deny(591));
    await Step("peer","kind3-viewer-leave",36,Area(1,450,234),[],setup:true);
    await Step("peer","kind3-public-replay",36,Area(0,630,200),[(0,525)],setup:true);
    await Step("reconnect","kind3-normal-close",592,[0,0],[(0,526)],["peer","sibling"]);
    await Step("reconnect","kind3-repeat-close-silent",592,[],[]);
    await Step("reconnect","kind3-reopen",590,Stall(6,kind:3),Opened(),["peer","sibling"]);
    await Step("reconnect","kind3-owner-leave",36,Area(1,450,234),[],setup:true);
    await Step("reconnect","kind3-owner-return",36,Area(0,622,196),[],setup:true);
    await Step("reconnect","kind3-close-after-leave-silent",592,[],[]);

}finally{
    foreach(var c in clients.Values)c.Dispose();
    auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;
}
if(cases.Count!=54)throw new InvalidDataException("Incomplete isolated stall source cases");
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,Initial=initial,Cases=cases}));
Console.WriteLine($"CSHARP_EXPERT_SELF_SHOP_PASS cases={cases.Count}");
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
