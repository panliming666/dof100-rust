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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_tutorial_life_host_source_[0-9]+$"))throw new InvalidDataException("Dedicated mailbox state loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);

var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"tutorial-life-host-source-log"));
string root=Path.Combine(dir,"tutorial-life-host-source-world");var store=new CharStore(cfg,log,root);
const BindingFlags Hidden=BindingFlags.NonPublic|BindingFlags.Instance;
const string FixturePassword="tutorial-life-host-only";
var modes=new[]{"old","current","legacy","none","fault","rst"};
var roles=new Dictionary<string,List<CharRow>>();
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Hidden,null,[typeof(CharRow),typeof(string)],null)!;
var samples=new long[]{490020105,10306760,490706432,10318088,490710156,490710134,10302653,490024545};
var start=DateTimeOffset.UtcNow;var day=start.ToOffset(TimeSpan.FromHours(8)).AddHours(-6).Date;
var thursday=day.AddDays(-((7+(int)day.DayOfWeek-4)%7));var saturday=day.AddDays(-((7+(int)day.DayOfWeek-6)%7));var monday=day.AddDays(-((7+(int)day.DayOfWeek-1)%7));
string Stamp(DateTime d)=>d.ToString("yyyyMMdd",System.Globalization.CultureInfo.InvariantCulture);
string Month(DateTime d)=>d.ToString("yyyyMM",System.Globalization.CultureInfo.InvariantCulture);
var stamps=new(string Key,string Current,string Old)[]{
    ("spirit_stone_inventory_week",Stamp(thursday),Stamp(thursday.AddDays(-7))),
    ("raid_ticket_inventory_week",Stamp(saturday),Stamp(saturday.AddDays(-7))),
    ("pc_room_inventory_day",Stamp(day),Stamp(day.AddDays(-1))),
    ("special_item_inventory_week",Stamp(thursday),Stamp(thursday.AddDays(-7))),
    ("monday_shop_inventory_week",Stamp(monday),Stamp(monday.AddDays(-7))),
    ("cash_item_inventory_month",Month(day),Month(day.AddMonths(-1)))
};
foreach(string mode in modes){
    if(!store.CreateAccount(mode,FixturePassword))throw new InvalidDataException("Fresh tutorial account");
    var rows=roles[mode]=[];
    for(int slot=0;slot<(mode=="old"?2:1);slot++){
        var route=TutorialCatalog.Routes[mode is "current" or "legacy"?1:0];
        var row=store.CreateCharacter(mode,$"复活验证{roles.Count:D2}{slot:D2}",route.Job,slot,(byte)route.Grow)!;
        var state=JsonNode.Parse(row.StateJson)!.AsObject();
        state["tutorial_finished"]=false;
        var bag=CharStore.GetInventory(row).Where(i=>i.ItemId!=1&&i.Slot is not (14 or 15)).Select(i=>(i.Slot,i.ItemId,i.Count)).ToList();
        if(mode=="legacy") {bag.Add((14,1,2));bag.Add((15,1,3));}
        else if(mode!="none")bag.Add((1,1,mode=="old"||mode=="rst"?2:1));
        if(mode is "old" or "current" or "none"){
            var used=bag.Select(i=>i.Slot).ToHashSet();var expiry=new JsonObject();
            foreach(long item in samples){
                var range=CharStore.CategoryRange(item);int cell=Enumerable.Range(range.Start,Math.Min(32,range.End-range.Start+1)).FirstOrDefault(s=>!used.Contains(s),-1);
                if(cell<3||cell>288)throw new InvalidDataException("Actual tutorial period category "+item);
                used.Add(cell);bag.Add((cell,item,1));
                if(item==10302653||item==490024545)expiry[cell.ToString()]=new JsonArray(item,start.ToUnixTimeSeconds()+(mode=="current"?86400:-86400));
            }
            foreach(var stamp in stamps)state[stamp.Key]=mode=="current"?stamp.Current:stamp.Old;
            state["adventure_item_expiry"]=expiry;state["life_fixture_unrelated"]=new JsonObject{["keep"]="原物品以外元数据",["number"]=19};
        }
        state["inventory"]=JsonSerializer.SerializeToNode(bag.Select(i=>new long[]{i.Slot,i.ItemId,i.Count}).ToList());
        rows.Add((CharRow?)commit.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString()])??throw new InvalidDataException("Source tutorial asset setup"));
    }
}
if(store.AddInventoryItem("old",roles["old"][0].Id,3037,10).Row==null)throw new InvalidDataException("Actual source positive fixed pool setup");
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

var initial=Capture();
var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();var game=new GameServer(cfg,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
var operations=new List<object>();int peerIndex=0,cases=0;
static ushort Opcode(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
void Sql(string statement){using var conn=new MySqlConnection(connection);conn.Open();using var cmd=new MySqlCommand(statement,conn);cmd.ExecuteNonQuery();}
long Now()=>DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
JsonObject RoleState(Physical p,int id)=>JsonNode.Parse(JsonNode.Parse(p.Characters.Single(x=>JsonNode.Parse(x)!["Id"]!.GetValue<int>()==id))!["StateJson"]!.GetValue<string>())!.AsObject();
long Coins(Physical p,int id)=>RoleState(p,id)["inventory"]!.AsArray().Where(i=>i![1]!.GetValue<long>()==1).Sum(i=>i![2]!.GetValue<long>());
byte[] Target(int id)=>BitConverter.GetBytes((ushort)id);
var online=(System.Collections.Concurrent.ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Hidden)!.GetValue(game)!;
async Task<NativeClient> Open(string account,string label){
    string mac="aabbccddee"+(++peerIndex+10).ToString("x2");
    byte[] loginBody=JsonSerializer.SerializeToUtf8Bytes(new{account,password=FixturePassword,mac});
    using(var http=new TcpClient()){
        await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var stream=http.GetStream();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
        await stream.WriteAsync(Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {loginBody.Length}\r\nConnection: close\r\n\r\n"),timeout.Token);await stream.WriteAsync(loginBody,timeout.Token);
        using var memory=new MemoryStream();await stream.CopyToAsync(memory,timeout.Token);
        if(!Encoding.UTF8.GetString(memory.ToArray()).StartsWith("HTTP/1.1 200 "))throw new InvalidDataException("Source actual HTTP auth");
    }
    var c=new NativeClient();await c.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);
    using var token=new CancellationTokenSource(TimeSpan.FromSeconds(20));var welcome=await c.Read(token.Token);
    if(welcome[0]!=1||Opcode(welcome)!=1)throw new InvalidDataException("Source welcome");
    operations.Add(new{Kind="connect",Peer=label,Now=Now()});
    var report=new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray();await c.Send(585,report,token.Token);
    operations.Add(new{Kind="bind",Peer=label,Now=Now(),LoginBody=loginBody,Body=report});
    var mid=new List<byte>();Wire.PutU32(mid,(uint)account.Length);mid.AddRange(Encoding.ASCII.GetBytes(account));mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);
    var login=await c.Exchange(1,mid.ToArray());if(!login.Any(f=>f[0]==1&&Opcode(f)==1&&f[16]==1))throw new InvalidDataException("Source C1 login");
    operations.Add(new{Kind="prelude",Peer=label,Now=Now(),Opcode=(ushort)1,Body=mid.ToArray(),Frames=login});
    var roster=await c.Exchange(8,[]);if(!roster.Any(f=>Opcode(f)==2))throw new InvalidDataException("Source C8 roster");
    operations.Add(new{Kind="prelude",Peer=label,Now=Now(),Opcode=(ushort)8,Body=Array.Empty<byte>(),Frames=roster});
    return c;
}
async Task Select(NativeClient c,int slot,string label){
    var body=BitConverter.GetBytes((ushort)slot);var frames=await c.Exchange(4,body);
    if(!frames.Any(f=>f[0]==1&&Opcode(f)==4&&f[16]==1))throw new InvalidDataException("Source real C4");
    operations.Add(new{Kind="prelude",Peer=label,Now=Now(),Opcode=(ushort)4,Body=body,Frames=frames});
}
async Task Release(NativeClient c,string label){
    var frames=await c.Exchange(7,[]);
    operations.Add(new{Kind="prelude",Peer=label,Now=Now(),Opcode=(ushort)7,Body=Array.Empty<byte>(),Frames=frames});
}
async Task Prelude(NativeClient c,string label,ushort op,byte[] body,bool success=false){
    var frames=await c.Exchange(op,body);
    if(success&&!frames.Any(f=>f[0]==1&&Opcode(f)==op&&f[16]==1))throw new InvalidDataException("Source real phase prelude "+op);
    operations.Add(new{Kind="prelude",Peer=label,Now=Now(),Opcode=op,Body=body,Frames=frames});
}
Sql("CREATE TABLE life_noop_probe(n BIGINT NOT NULL) ENGINE=MyISAM");Sql("INSERT INTO life_noop_probe VALUES(0)");
int Attempts(){using var conn=new MySqlConnection(connection);conn.Open();using var cmd=new MySqlCommand("SELECT n FROM life_noop_probe",conn);return Convert.ToInt32(cmd.ExecuteScalar());}
async Task Life(NativeClient c,string label,int selected,string name,ushort opcode,byte[] body,bool paid,bool? dead,bool failure=false,string fault=""){
    var before=Capture();long now=Now();
    if(fault=="world")Sql("CREATE TRIGGER life_actual_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual tutorial C41 world failure'");
    if(fault=="row")Sql("CREATE TRIGGER life_actual_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual tutorial C41 role failure'");
    bool guard=!paid&&fault=="";
    if(guard){Sql("UPDATE life_noop_probe SET n=0");Sql("CREATE TRIGGER life_noop_world BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN UPDATE life_noop_probe SET n=n+1; SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='unexpected source no-op life world write'; END");Sql("CREATE TRIGGER life_noop_row BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN UPDATE life_noop_probe SET n=n+1; SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='unexpected source no-op life role write'; END");}
    byte[][] frames;try{frames=await c.Exchange(opcode,body);}finally{if(fault!="")Sql("DROP TRIGGER life_actual_fault");if(guard){Sql("DROP TRIGGER life_noop_world");Sql("DROP TRIGGER life_noop_row");}}
    if(guard&&Attempts()!=0)throw new InvalidDataException("Source actual no-op life attempted a write "+name);
    var after=Capture();
    if(dead.HasValue&&(!online.TryGetValue(selected,out var live)||live.Selected?.Id!=selected||live.PlayerDead!=dead.Value))throw new InvalidDataException("Original live tutorial death state "+name);
    if(opcode==40){
        bool notify=dead==true&&body.Length==6&&!failure;
        if(frames.Length!=(notify?1:0)||(notify&&(frames[0][0]!=0||Opcode(frames[0])!=32||!frames[0][16..].SequenceEqual(Target(selected).Concat(new byte[]{0,0}))))){throw new InvalidDataException("Original C40 death frame "+name);}
    }else if(opcode==41){
        var expected=paid?new byte[]{1,body[0],body[1],0}:new byte[]{0,0,0};
        if(frames.Length<(paid?3:1)||frames[0][0]!=1||Opcode(frames[0])!=41||!frames[0][16..].SequenceEqual(expected)
            ||(!paid&&frames.Length!=1)||(paid&&(frames[1][0]!=0||Opcode(frames[1])!=32||frames[2][0]!=0||Opcode(frames[2])!=14)))
            throw new InvalidDataException("Original C41 ACK/life/coin order "+name);
        if(paid&&Coins(after,selected)!=Coins(before,selected)-1)throw new InvalidDataException("Source actual one coin debit "+name);
    }
    if(after.Revision-before.Revision!=(paid?1:0)||before.Globals!=after.Globals||!before.Accounts.SequenceEqual(after.Accounts)||!before.Documents.SequenceEqual(after.Documents))throw new InvalidDataException("Source actual tutorial life world scope "+name);
    if(!paid&&!before.Characters.SequenceEqual(after.Characters))throw new InvalidDataException("Unpaid source tutorial command can't write role "+name);
    if(paid){foreach(var rs in roles.Values)foreach(var other in rs)if(other.Id!=selected&&!JsonNode.DeepEquals(RoleState(before,other.Id),RoleState(after,other.Id)))throw new InvalidDataException("Unrelated source role changed");}
    operations.Add(new{Kind="life",Peer=label,Selected=selected,Name=name,Opcode=opcode,Body=body,Now=now,Before=before,After=after,Frames=frames,Paid=paid,Dead=dead,Fault=fault,Guard=guard});
    cases++;
}
async Task End(NativeClient c,string label,int id){
    c.Dispose();for(int i=0;i<400&&online.ContainsKey(id);i++)await Task.Delay(10);
    if(online.ContainsKey(id))throw new InvalidDataException("Source actual tutorial disconnect not retired "+label);
    operations.Add(new{Kind="close",Peer=label,Selected=id,Now=Now()});
}
async Task Enter(NativeClient c,string label,int id){
    await Select(c,0,label);
    await Prelude(c,label,120,[],true);
    await Prelude(c,label,37,[],true);
}
try{
    using(var c=await Open("old","old")){
        int id=roles["old"][0].Id;
        await Life(c,"old",0,"unselected-coin",41,Target(id),false,null);
        await Select(c,0,"old");
        await Prelude(c,"old",120,[],true);
        await Life(c,"old",id,"dungeon-select-coin",41,Target(id),false,false);
        await Prelude(c,"old",37,[],true);
        await Life(c,"old",id,"alive-revive-fails",41,Target(id),false,false);
        await Life(c,"old",id,"short-death-silent",40,new byte[5],false,false);
        await Life(c,"old",id,"long-death-silent",40,new byte[7],false,false);
        await Life(c,"old",id,"actual-death",40,new byte[6],false,true);
        await Life(c,"old",id,"repeat-death-notify",40,new byte[]{255,255,255,255,255,255},false,true);
        await Life(c,"old",id,"dead-wrong-target",41,Target(id+1),false,true);
        await Life(c,"old",id,"dead-short-body",41,new byte[1],false,true);
        await Life(c,"old",id,"dead-long-body",41,new byte[3],false,true);
        var reloadBefore=Capture();var reloaded=await c.Exchange(37,[]);var reloadAfter=Capture();
        if(Coins(reloadBefore,id)!=Coins(reloadAfter,id))throw new InvalidDataException("Source dead room reload cannot spend a coin");
        if(!reloaded.Any(f=>f[0]==0&&Opcode(f)==32&&f[16..].SequenceEqual(Target(id).Concat(new byte[]{0,0}))))throw new InvalidDataException("Source actual room reload preserves dead");
        operations.Add(new{Kind="reload",Peer="old",Selected=id,Now=Now(),Opcode=(ushort)37,Body=Array.Empty<byte>(),Frames=reloaded.Where(f=>f[0]==0&&Opcode(f)==32).ToArray(),Before=reloadBefore,After=reloadAfter});
        await Life(c,"old",id,"debit-old-period-valid-source-prune",41,Target(id),true,false);
        await Life(c,"old",id,"same-death-replay-no-debit",41,Target(id),false,false);
        await Life(c,"old",id,"second-real-death",40,new byte[6],false,true);
        await Life(c,"old",id,"second-coin-debit-to-zero",41,Target(id),true,false);
        await Life(c,"old",id,"third-real-death",40,new byte[6],false,true);
        await Life(c,"old",id,"zero-coins-no-normalization",41,Target(id),false,true);
        // Close the real session while dead; reconnect at the original
        // tutorial entry, not by issuing a synthetic runtime transition.
        await End(c,"old",id);
    }
    foreach(string mode in new[]{"current","legacy","none","fault"}){
        using var c=await Open(mode,mode);int id=roles[mode][0].Id;await Enter(c,mode,id);
        await Life(c,mode,id,mode+"-actual-death",40,new byte[6],false,true);
        if(mode=="fault"){
            await Life(c,mode,id,"world-fault-keeps-dead-and-coin",41,Target(id),false,true,fault:"world");
            await Life(c,mode,id,"role-fault-keeps-dead-and-coin",41,Target(id),false,true,fault:"row");
            await Life(c,mode,id,"real-rollback-retry-one-coin",41,Target(id),true,false);
        }else{
            await Life(c,mode,id,mode+"-source-coin",41,Target(id),mode!="none",mode=="none");
            await Life(c,mode,id,mode+"-repeat-no-debit",41,Target(id),false,mode=="none");
        }
        await End(c,mode,id);
    }
    using(var c=await Open("rst","rst")){
        int id=roles["rst"][0].Id;await Enter(c,"rst",id);await Life(c,"rst",id,"rst-actual-death",40,new byte[6],false,true);
        var before=Capture();long now=Now();byte[] body=Target(id);
        Sql("CREATE TRIGGER life_actual_delay BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN DO SLEEP(2); END");
        try{
            using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));await c.Send(41,body,timeout.Token);
            bool blocked=false;
            for(int i=0;i<150;i++){using var conn=new MySqlConnection(connection);conn.Open();using var cmd=new MySqlCommand("SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE STATE='User sleep' AND DB=DATABASE()",conn);if(Convert.ToInt64(cmd.ExecuteScalar())>0){blocked=true;break;}await Task.Delay(10);}
            if(!blocked)throw new InvalidDataException("Actual source C41 SQL delay");
            c.Client.Client.LingerState=new LingerOption(true,0);c.Dispose();await Task.Delay(2500);
            for(int i=0;i<400&&online.ContainsKey(id);i++)await Task.Delay(10);
            var after=Capture();
            if(online.ContainsKey(id)||Coins(after,id)!=Coins(before,id)-1||!File.ReadAllText(Path.Combine(dir,"tutorial-life-host-source-log","log","server.log")).Contains("native-send-disconnected opcode=41 account=rst"))throw new InvalidDataException("Source real C41 durable debit before actual failed ACK");
            if(before.Globals!=after.Globals||!before.Accounts.SequenceEqual(after.Accounts)||!before.Documents.SequenceEqual(after.Documents))throw new InvalidDataException("Source RST asset scope");
            operations.Add(new{Kind="rst",Peer="rst",Selected=id,Now=now,Body=body,Before=before,After=after});
        }finally{Sql("DROP TRIGGER life_actual_delay");}
    }
    using(var c=await Open("rst","rst-reconnect")){
        int id=roles["rst"][0].Id;await Enter(c,"rst-reconnect",id);
        await Life(c,"rst-reconnect",id,"reconnect-no-repeat-debit",41,Target(id),false,false);
        await Life(c,"rst-reconnect",id,"new-real-death-after-reconnect",40,new byte[6],false,true);
        await Life(c,"rst-reconnect",id,"new-legitimate-second-coin-after-reconnect",41,Target(id),true,false);
        await End(c,"rst-reconnect",id);
    }
}finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
if(cases!=33)throw new InvalidDataException("Incomplete actual tutorial life cases "+cases);
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Initial=initial,Operations=operations,Cases=cases,SourceCommit=Pin,RustCommit=rust,Complete=true}));
Console.WriteLine($"CSHARP_TUTORIAL_LIFE_HOST_SOURCE_PASS cases={cases} rst=1 TCP=actual SQL=actual");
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
