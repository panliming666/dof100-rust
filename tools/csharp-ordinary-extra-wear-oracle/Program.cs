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
// Actual pinned source pure metadata gate, before any DB/socket/identity setup.
if(args[0]=="--rules-only"){
    Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
    var tradeable=typeof(GameServer).GetMethod("IsTradeableItem",BindingFlags.Static|BindingFlags.NonPublic)!;
    var raid=typeof(CharStore).GetMethod("RaidWeeklyItem",BindingFlags.Static|BindingFlags.NonPublic)!;
    var shared=typeof(CharStore).GetMethod("SharedStone",BindingFlags.Static|BindingFlags.NonPublic)!;
    var entries=new (long Item,int Slot,int Actor,int Level,int Rarity)[]{
        (440000,18,22,60,0),(440001,18,22,60,1),(440005,18,22,65,0),(440006,18,22,65,1),
        (440373,18,22,70,0),(440374,18,22,70,1),(450000,19,23,65,0),(450001,19,23,65,1),
        (450126,19,23,70,0),(450127,19,23,70,1)
    };
    foreach(var e in entries){
        if(!CharStore.IsKnownEquipment(e.Item)||!CharStore.SeparateCopies(e.Item)||
           CharStore.CategoryRange(e.Item)!=(9,64)||EquipmentMetadata.WornSlot(e.Item)!=e.Slot||
           CharStore.WornSlotForEquipment(e.Item)!=e.Slot||CharStore.ActorSlotForEquipSlot(e.Slot)!=e.Actor||
           CharStore.InternalSlotForActorSlot(e.Actor)!=e.Slot||EquipmentMetadata.Level(e.Item)!=e.Level||EquipmentMetadata.Rarity(e.Item)!=e.Rarity||
           RepairCatalog.MaxDurability((int)e.Item)!=0||AccountCargoPolicy.Binding(e.Item)!="[free]"||CharStore.VoucherDays(e.Item)!=0||
           (bool)raid.Invoke(null,[e.Item])!||(bool)shared.Invoke(null,[e.Item])!||
           !(bool)tradeable.Invoke(null,new object[]{e.Item,""})!||AdventureRules.Currency(e.Item)!=TeamCurrency.None||JadeInventory.IsJade(e.Item)||JadeInventory.IsCompass(e.Item)||
           CharStore.IsRune(e.Item)||CharStore.IsTalisman(e.Item)||PetProgress.Known(e.Item)||GiftCatalog.IsCreatureArtifact(e.Item)||
           GiftCatalog.IsCreatureConsumable(e.Item)||CharStore.AvatarWornSlot(e.Item)>=0||MedalDaphne.Dedicated(e.Item))
            throw new InvalidDataException("Original ordinary extra-slot metadata changed");
    }
    Console.WriteLine("CSHARP_ORDINARY_EXTRA_WEAR_RULES_PASS auxiliary=6 magic=4");
    return;
}
string connection=Required("CN100_MYSQL_CONNECTION");
var options=new MySqlConnectionStringBuilder(connection);
string sqlUser=Required("RUST_ORDINARY_EXTRA_WEAR_SQL_USER"),account=Required("RUST_ORDINARY_EXTRA_WEAR_ACCOUNT"),otherAccount=Required("RUST_ORDINARY_EXTRA_WEAR_OTHER_ACCOUNT");
string password=Required("RUST_ORDINARY_EXTRA_WEAR_PASSWORD"),otherPassword=Required("RUST_ORDINARY_EXTRA_WEAR_OTHER_PASSWORD");
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=sqlUser||!Temporary(sqlUser,"cn100_audit_",12)||
   !Temporary(options.Password,"",48)||!options.Database.StartsWith("dnf100_extra_wear_source_")||
   !options.Database["dnf100_extra_wear_source_".Length..].All(char.IsAsciiDigit)||
   !Temporary(account,"wear_",8)||!Temporary(otherAccount,"wearpeer_",8)||account==otherAccount||
   !Temporary(password,"",48)||!Temporary(otherPassword,"",48))
    throw new InvalidDataException("Dedicated isolated accounts required");
string[] macs=[Required("RUST_ORDINARY_EXTRA_WEAR_OWNER_MAC"),Required("RUST_ORDINARY_EXTRA_WEAR_SIBLING_MAC"),Required("RUST_ORDINARY_EXTRA_WEAR_PEER_MAC"),Required("RUST_ORDINARY_EXTRA_WEAR_RECONNECT_MAC")];
if(macs.Any(mac=>!Temporary(mac,"",12))||macs.Distinct().Count()!=4)throw new InvalidDataException("Temporary distinct devices required");
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"source-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount(account,password)||!store.CreateAccount(otherAccount,otherPassword))
    throw new InvalidDataException("Fresh source accounts required");
var owner=store.CreateCharacter(account,"辅魔本人",0,0,0)!;
var sibling=store.CreateCharacter(account,"辅魔同户",0,1,0)!;
var peer=store.CreateCharacter(otherAccount,"辅魔异户",0,0,0)!;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",BindingFlags.Instance|BindingFlags.NonPublic,null,[typeof(CharRow),typeof(string)],null)!;
foreach(var (role,id,level,mode) in new[]{(owner,account,65,0),(sibling,account,70,1),(peer,otherAccount,65,2)}){
    var current=store.SetLevel(id,role.Id,level)??throw new InvalidDataException("Source ordinary fixture role level");
    var state=JsonNode.Parse(current.StateJson)!.AsObject();
    state["tutorial_finished"]=true;
    state["accepted_quests"]=new JsonArray();
    state["completed_quests"]=new JsonArray();
    state["grow_type"]=1;
    // Existing legal ordinary fixture only: no command here opens a slot,
    // creates a quest completion, or obtains any equipment.
    state["ex_equip_slot_stat"]=mode==2?1:3;
    var worn=state["equipment"]!.AsArray();
    for(int i=worn.Count-1;i>=0;i--)if(worn[i]![0]!.GetValue<int>() is 18 or 19)worn.RemoveAt(i);
    state["durability"]=new JsonObject();
    state["unsealed"]=new JsonObject();
    state["change_ability"]=new JsonObject();
    if(mode==0){
        state["inventory"]=new JsonArray(new JsonArray(9,440000,1),new JsonArray(10,440000,1),new JsonArray(11,450000,1),new JsonArray(12,450001,1),new JsonArray(13,440373,1),new JsonArray(14,450126,1),new JsonArray(15,440005,1));
        state["inventory_locks"]=new JsonObject{["15"]=true};
        state["equipment_craft"]=new JsonObject{
            ["9"]=new JsonObject{["Item"]=440000,["Upgrade"]=1},
            ["10"]=new JsonObject{["Item"]=440000,["Upgrade"]=2},
            ["11"]=new JsonObject{["Item"]=450000,["Upgrade"]=1},
            ["12"]=new JsonObject{["Item"]=450001,["Upgrade"]=2}
        };
        state["skill_switch_cn"]=JsonSerializer.SerializeToNode(new{Skill=0,Parts=new[]{new{Target=22,List=0,Slot=9,Item=440000,Mark=0L,Period=0,Ability=0}}});
    }else{
        state["inventory"]=mode==1?new JsonArray(new JsonArray(9,440373,1),new JsonArray(10,450126,1)):new JsonArray(new JsonArray(9,440001,1));
        state["equipment_craft"]=new JsonObject();
    }
    if(commit.Invoke(store,[store.FindCharacter(current.Id)!,state.ToJsonString()])==null)
        throw new InvalidDataException("Source persisted original ordinary extra-slot fixture");
    if(CharStore.GetEquipSlotStat(store.FindCharacter(current.Id))!=(mode==2?1:3))
        throw new InvalidDataException("Source fixture must already have original slot flag");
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
static byte[][] WearFrames(byte[][] frames,bool setup)=>setup?
    frames.Where(f=>f[0]==0&&Opcode(f)==13&&f[16] is 0 or 3).ToArray():frames;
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
byte[] Wear(byte firstList,ushort first,uint item,byte secondList,ushort second,uint target,uint count=1){
    var b=new byte[28];b[0]=firstList;b[11]=secondList;BitConverter.GetBytes(first).CopyTo(b,1);BitConverter.GetBytes(item).CopyTo(b,3);
    BitConverter.GetBytes(count).CopyTo(b,7);BitConverter.GetBytes(second).CopyTo(b,12);BitConverter.GetBytes(target).CopyTo(b,14);return b;
}
(string Item,long Count)[] Totals(CharRow row)=>CharStore.GetInventory(row).Select(i=>(Item:i.ItemId.ToString(),Count:i.Count)).
    Concat(CharStore.GetEquipment(row).Select(i=>(Item:i.ItemId.ToString(),Count:1L))).GroupBy(x=>x.Item).Select(g=>(g.Key,g.Sum(x=>x.Count))).OrderBy(x=>x.Key).ToArray();
string activeCase="setup";bool diagnosed=false;
void WearDiagnostic(string name,string phase,Exception ex){
    string category=ex switch{InvalidDataException=>"InvalidData",MySqlException=>"MySql",SocketException=>"Socket",IOException=>"IO",OperationCanceledException=>"Cancelled",_=>"Other"};
    int line=new System.Diagnostics.StackTrace(ex,true).GetFrames()?.FirstOrDefault(f=>Path.GetFileName(f.GetFileName())=="Program.cs")?.GetFileLineNumber()??0;
    Console.WriteLine($"EXTRA_WEAR_DIAG case={name} phase={phase} category={category} line={line}");
}
async Task Step(string label,string name,ushort op,byte[] body,bool? success=null,int roleId=0,bool setup=false,bool sqlFault=false){
    activeCase=name;string phase="capture-before";
    try{
    Console.WriteLine("EXTRA_WEAR_CASE "+name);
    var now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var before=Capture();
    void Sql(string command){using var sql=new MySqlConnection(connection);sql.Open();using var cmd=new MySqlCommand(command,sql);cmd.ExecuteNonQuery();}
    phase="sql-fault-inject";
    if(sqlFault)Sql("CREATE TRIGGER ordinary_extra_wear_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated ordinary wear failure'");
    phase="source-exchange";
    byte[][] own;
    try{own=WearFrames(await clients[label].Exchange(op,body),setup);}
    finally{if(sqlFault){var prior=phase;phase="sql-fault-cleanup";Sql("DROP TRIGGER ordinary_extra_wear_fault");phase=prior;}}
    phase="peer-probe";
    var notifications=new Dictionary<string,byte[][]>();
    foreach(var (key,c) in clients){
        if(key==label)continue;
        var received=WearFrames(await c.Probe(),true);
        notifications.Add(key,received);
        if(received.Length!=0)throw new InvalidDataException("Source private equipment viewer boundary "+name);
    }
    phase="capture-after";
    var after=Capture();
    if(success.HasValue){
        phase="ack";
        if(own.Length==0||own[0][0]!=1||Opcode(own[0])!=19||own[0][16]!=(success.Value?1:0))
            {phase=own.Length==0?"ack-empty":own[0][0]!=1||Opcode(own[0])!=19?"ack-order":"ack-result";throw new InvalidDataException("Source ordinary wear ACK "+name);}
        phase="rejected-physical";
        if(!success.Value&&JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after))
            throw new InvalidDataException("Source rejected wear changed durable state "+name);
        phase="source-original-assets";
        if(success.Value){
            var previous=before.Characters.Select(raw=>JsonSerializer.Deserialize<CharRow>(raw)!).Single(r=>r.Id==roleId);
            var current=store.FindCharacter(roleId)!;
            if(!Totals(previous).SequenceEqual(Totals(current))||CharStore.GetEquipSlotStat(previous)!=CharStore.GetEquipSlotStat(current)||
               !before.Accounts.SequenceEqual(after.Accounts)||
               !before.Characters.Where(raw=>JsonSerializer.Deserialize<CharRow>(raw)!.Id!=roleId).SequenceEqual(after.Characters.Where(raw=>JsonSerializer.Deserialize<CharRow>(raw)!.Id!=roleId)))
                {phase=!Totals(previous).SequenceEqual(Totals(current))?"asset-totals":CharStore.GetEquipSlotStat(previous)!=CharStore.GetEquipSlotStat(current)?"slot-flags":!before.Accounts.SequenceEqual(after.Accounts)?"account-rows":"other-role-rows";throw new InvalidDataException("Source original instances or ownership changed "+name);}
            phase="source-unrelated-physical";
            var oldState=JsonNode.Parse(previous.StateJson)!.AsObject();
            var newState=JsonNode.Parse(current.StateJson)!.AsObject();
            foreach(string key in new[]{"inventory","equipment","equipment_craft","unsealed","durability","change_ability","skill_switch_cn"}){
                oldState.Remove(key);newState.Remove(key);
            }
            if(!JsonNode.DeepEquals(oldState,newState)||after.Revision!=before.Revision+1||after.Globals!=before.Globals
               ||!before.Documents.SequenceEqual(after.Documents))
                {phase=!JsonNode.DeepEquals(oldState,newState)?"non-wear-state":after.Revision!=before.Revision+1?"revision":after.Globals!=before.Globals?"globals":"documents";throw new InvalidDataException("Source unrelated physical state changed "+name);}

        }
    }
    phase="capture-receipt";
    cases.Add(new{Name=name,Label=label,Opcode=op,Body=body,Now=now,Setup=setup,Own=own,Peers=notifications,Before=before,After=after,Success=success,SqlFault=sqlFault});
    }catch(Exception ex){diagnosed=true;WearDiagnostic(name,phase,ex);throw;}
}
try{
    await Open("owner",0,account,password);await Open("sibling",1,account,password);await Open("peer",2,otherAccount,otherPassword);
    await Step("owner","owner-select",4,[0,0],setup:true);
    await Step("sibling","sibling-select",4,[1,0],setup:true);
    await Step("peer","peer-select",4,[0,0],setup:true);
    await Step("owner","wrong-original-slot-reject",19,Wear(0,9,440000,3,23,0),false);
    await Step("owner","higher-level-aux-reject",19,Wear(0,13,440373,3,22,0),false);
    await Step("owner","higher-level-magic-reject",19,Wear(0,14,450126,3,23,0),false);
    await Step("owner","locked-copy-reject",19,Wear(0,15,440005,3,22,0),false);
    await Step("owner","quantity-reject",19,Wear(0,9,440000,3,22,0,2),false);
    await Step("owner","ordinary-aux-auto-wear",19,Wear(0,9,440000,3,ushort.MaxValue,0),true,owner.Id);
    await Step("owner","ordinary-aux-distinct-equal-copy-swap",19,Wear(0,10,440000,3,22,440000),true,owner.Id);
    var check=JsonNode.Parse(store.FindCharacter(owner.Id)!.StateJson)!;
    if(check["equipment_craft"]?["65554"]?["Upgrade"]?.GetValue<int>()!=2||check["equipment_craft"]?["10"]?["Upgrade"]?.GetValue<int>()!=1)
        throw new InvalidDataException("Source original equal-copy attributes not preserved");
    await Step("owner","ordinary-magic-wear",19,Wear(0,11,450000,3,23,0),true,owner.Id);
    await Step("owner","transaction-failure-original",19,Wear(3,22,440000,0,9,0),false,sqlFault:true);
    await Step("owner","transaction-retry-unequip",19,Wear(3,22,440000,0,9,0),true,owner.Id);
    await Step("owner","ordinary-magic-original-swap",19,Wear(0,12,450001,3,23,450000),true,owner.Id);
    await Step("owner","owner-roster",7,[],setup:true);
    await Step("owner","owner-reselect",4,[0,0],setup:true);
    await Step("owner","magic-reverse-unequip",19,Wear(0,11,0,3,23,450001),true,owner.Id);
    await Step("sibling","higher-level-own-aux",19,Wear(0,9,440373,3,22,0),true,sibling.Id);
    await Step("sibling","higher-level-own-magic",19,Wear(0,10,450126,3,23,0),true,sibling.Id);
    await Step("peer","other-account-own-aux",19,Wear(0,9,440001,3,22,0),true,peer.Id);
    await Step("owner","stale-original-location-reject",19,Wear(3,23,450001,0,11,0),false);
}catch(Exception ex){if(!diagnosed)WearDiagnostic(activeCase,"post-case-or-session",ex);throw;}
finally{
    foreach(var c in clients.Values)c.Dispose();
    auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;
}
if(cases.Count!=21)throw new InvalidDataException("Incomplete isolated extra wear source cases");
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,Initial=initial,Cases=cases}));
Console.WriteLine($"CSHARP_ORDINARY_EXTRA_WEAR_PASS cases={cases.Count}");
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
