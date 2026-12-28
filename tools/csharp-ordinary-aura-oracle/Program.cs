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
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
const uint firstAura=42700,secondAura=42701,coupon=490700411;
var probe=new CharRow(1,"synthetic-aura-rule",0,"AuraRule",1,0,"{}");
foreach(uint id in new[]{firstAura,secondAura}){
    if(CharStore.AvatarWornSlot(id)!=9||!AvatarOptionRules.CanWear(probe,id,0)||
       Packets.AvatarExpiry(3,101,DateTimeOffset.UtcNow.ToUnixTimeSeconds()).AvatarValue==uint.MaxValue||
       ModCatalog.Data.Avatars.ContainsKey(id)||FestivalSupplies.EventOf(id)!=0)
        throw new InvalidDataException("Original ordinary aura template");
}
if(CharStore.CategoryRange(coupon).Start!=121||CharStore.VoucherDays(coupon)!=0||FestivalSupplies.EventOf(coupon)!=0)
    throw new InvalidDataException("Original ordinary aura coupon");
if(args[0]=="--aura-rules-only"){Console.WriteLine("CSHARP_ORDINARY_AURA_RULE_PASS templates=2 job=0 part=9 coupon=1 target=11");return;}
string connection=Required("CN100_MYSQL_CONNECTION");
var options=new MySqlConnectionStringBuilder(connection);
string sqlUser=Required("RUST_ORDINARY_AURA_SQL_USER"),account=Required("RUST_ORDINARY_AURA_ACCOUNT");
string password=Required("RUST_ORDINARY_AURA_PASSWORD");
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=sqlUser||!Temporary(sqlUser,"cn100_audit_",12)||
   !Temporary(options.Password,"",48)||!options.Database.StartsWith("dnf100_aura_source_")||
   !options.Database["dnf100_aura_source_".Length..].All(char.IsAsciiDigit)||
   !Temporary(account,"aura_",8)||!Temporary(password,"",48))
    throw new InvalidDataException("Dedicated isolated accounts required");
string[] macs=[Required("RUST_ORDINARY_AURA_OWNER_MAC"),Required("RUST_ORDINARY_AURA_RECONNECT_MAC")];
if(macs.Any(mac=>!Temporary(mac,"",12))||macs.Distinct().Count()!=2)throw new InvalidDataException("Temporary distinct devices required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"source-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount(account,password))
    throw new InvalidDataException("Fresh source accounts required");
var owner=store.CreateCharacter(account,"光环本人",0,0,0)!;
var sibling=store.CreateCharacter(account,"光环同户",0,1,0)!;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",BindingFlags.Instance|BindingFlags.NonPublic,null,[typeof(CharRow),typeof(string)],null)!;
// Fresh source normal role, two already-held permanent originals and the
// one already-held ordinary coupon. No claim of acquisition, no slot bit seeded.
var original=store.FindCharacter(owner.Id)!;
var state=JsonNode.Parse(original.StateJson)!.AsObject();
if((CharStore.GetEquipSlotStat(original)&8)!=0||CharStore.GetAvatarInventory(original).Count!=0||
   CharStore.GetInventory(original).Any(v=>v.Slot==121)||!CharStore.AllowedBagPosition(original,coupon,121)||
   CharStore.LockedInBag(original,121)||!AvatarOptionRules.CanWear(original,firstAura,0)||!AvatarOptionRules.CanWear(original,secondAura,0))
    throw new InvalidDataException("Original fresh aura prerequisites");
state["inventory"]!.AsArray().Add(new JsonArray(121,coupon,1));
state["avatar_inventory"]=new JsonArray(new JsonArray(0,firstAura,3,101,1,0),new JsonArray(1,secondAura,3,102,1,0));
if(commit.Invoke(store,[original,state.ToJsonString()])==null)throw new InvalidDataException("Controlled original held aura fixture");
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
static byte[][] SelectedInventory(byte[][] frames)=>frames.Where(f=>f[0]==0&&Opcode(f)==13&&f.Length>=19&&f[16] is 1 or 3).ToArray();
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
byte[] Move(byte from,ushort first,uint item,byte to,ushort second,uint other){
    var body=new byte[28];body[0]=from;BitConverter.GetBytes(first).CopyTo(body,1);BitConverter.GetBytes(item).CopyTo(body,3);BitConverter.GetBytes(1u).CopyTo(body,7);
    body[11]=to;BitConverter.GetBytes(second).CopyTo(body,12);BitConverter.GetBytes(other).CopyTo(body,14);return body;
}
byte[] Unlock(ushort target)=>BitConverter.GetBytes((ushort)121).Concat(BitConverter.GetBytes(target)).ToArray();
CharRow Current()=>store.FindCharacter(owner.Id)!;
void CheckAuras(int main,int secondary,int bagFirst,int bagSecond,bool unlocked,string? phase=null){
    void Mark(string item){if(phase!=null)Console.WriteLine("AURA_CASE "+phase+"-"+item);}
    Mark("physical-current");
    var r=Current();var bag=CharStore.GetAvatarInventory(r);var worn=CharStore.GetWornAvatars(r);var equipment=CharStore.GetEquipment(r);
    if(r.Id!=owner.Id||r.AccountId!=owner.AccountId)
        throw new InvalidDataException("Original actual current owner");
    Mark("physical-slotbit");
    if(((CharStore.GetEquipSlotStat(r)&8)!=0)!=unlocked)
        throw new InvalidDataException("Original aura slot bit");
    Mark("physical-primary");
    if(equipment.FirstOrDefault(v=>v.EquipSlot==9).ItemId!=main)
        throw new InvalidDataException("Original primary aura");
    Mark("physical-secondary");
    if(equipment.FirstOrDefault(v=>v.EquipSlot==24).ItemId!=secondary)
        throw new InvalidDataException("Original secondary aura");
    Mark("physical-coupon");
    if(CharStore.GetInventory(r).Where(v=>v.ItemId==coupon).Sum(v=>v.Count)!=(unlocked?0:1))
        throw new InvalidDataException("Original aura coupon conservation");
    Mark("physical-instance-count");
    if(bag.Count+worn.Count!=2)
        throw new InvalidDataException("Original aura instance count");
    foreach(var (id,start,slot,part) in new (uint,long,int,int)[]{
        (firstAura,101,bagFirst,main==firstAura?9:secondary==firstAura?24:-1),
        (secondAura,102,bagSecond,main==secondAura?9:secondary==secondAura?24:-1)}){
        Mark(id==firstAura?"physical-first-instance":"physical-second-instance");
        if(part>=0){
            var item=worn.Single(v=>v.ItemId==id);
            if(slot!=-1||item.Slot!=part||item.Period!=3||item.PurchasedAt!=start||item.Ability!=0)
                throw new InvalidDataException("Original worn aura instance");
        }else{
            var item=bag.Single(v=>v.ItemId==id);
            if(slot<0||item.Slot!=slot||item.Period!=3||item.PurchasedAt!=start||item.Count!=1||item.Ability!=0)
                throw new InvalidDataException("Original bag aura instance");
        }
    }
}
int commits=0,rollbacks=0;
async Task Select(string label,string name,int index){
    Console.WriteLine("AURA_CASE "+name);
    Console.WriteLine("AURA_CASE "+name+"-before");
    var before=Capture();
    Console.WriteLine("AURA_CASE "+name+"-exchange");
    var frames=await clients[label].Exchange(4,[(byte)index,0]);
    Console.WriteLine("AURA_CASE "+name+"-ack-count");
    var ack=frames.Single(f=>f[0]==1&&Opcode(f)==4);
    Console.WriteLine("AURA_CASE "+name+"-ack-status");
    if(ack.Length<=16||ack[16]!=1)throw new InvalidDataException("Original select status");
    Console.WriteLine("AURA_CASE "+name+"-ack-owner");
    if(ack.Length<27||BitConverter.ToUInt16(ack,25)!=(ushort)(index==0?owner.Id:sibling.Id))
        throw new InvalidDataException("Original actual selected role");
    var inventory=SelectedInventory(frames);
    Console.WriteLine("AURA_CASE "+name+"-inventory-avatar");
    // Original TownBurst first emits the empty list-1 inventory head,
    // then its actual avatar bag snapshot, then the worn list. On an empty
    // sibling bag the first two bodies can be identical; keep both frames.
    if(inventory.Count(f=>f[16]==1)!=2)
        throw new InvalidDataException("Original inventory head and avatar view");
    Console.WriteLine("AURA_CASE "+name+"-inventory-worn");
    if(inventory.Count(f=>f[16]==3)!=1)
        throw new InvalidDataException("Original worn view");
    Console.WriteLine("AURA_CASE "+name+"-inventory-order");
    if(!inventory.Select(f=>f[16]).SequenceEqual(new byte[]{1,1,3})||
       !inventory[0].AsSpan(16).SequenceEqual(Packets.ItemHead13()))
        throw new InvalidDataException("Original inventory head/avatar/worn ordering");
    Console.WriteLine("AURA_CASE "+name+"-capture");
    cases.Add(new{Name=name,Label=label,Opcode=(ushort)4,Body=new byte[]{(byte)index,0},Frames=inventory,Before=before,After=Capture(),Selection=true,Fault=false,Saved=false});
}
async Task Action(string name,ushort opcode,byte[] body,bool saved,int main,int secondary,int bagFirst,int bagSecond,bool unlocked,bool fault=false){
    Console.WriteLine("AURA_CASE "+name);
    var before=Capture();
    void Sql(string command){using var sql=new MySqlConnection(connection);sql.Open();using var cmd=new MySqlCommand(command,sql);cmd.ExecuteNonQuery();}
    if(fault){
        Sql("CREATE TABLE aura_attempts(marker INT NOT NULL) ENGINE=MyISAM");
        Sql("CREATE TRIGGER aura_fault BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN INSERT INTO aura_attempts VALUES(1); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated aura failure'; END");
    }
    byte[][] frames;
    try{frames=await clients["owner"].Exchange(opcode,body);}
    finally{
        if(fault){
            Sql("DROP TRIGGER aura_fault");
            using var connectionCheck=new MySqlConnection(connection);connectionCheck.Open();
            using var check=new MySqlCommand("SELECT COUNT(*) FROM aura_attempts",connectionCheck);
            if(Convert.ToInt32(check.ExecuteScalar())!=1)throw new InvalidDataException("Actual source aura write attempted");
            Sql("DROP TABLE aura_attempts");rollbacks++;
        }
    }
    var matchAck=frames.Single(f=>f[0]==1&&Opcode(f)==opcode);
    if(matchAck[16]!=(saved?1:0))throw new InvalidDataException("Original aura action status");
    var after=Capture();CheckAuras(main,secondary,bagFirst,bagSecond,unlocked);
    if(saved){
        if(after.Revision!=before.Revision+1||before.Globals!=after.Globals||!before.Accounts.SequenceEqual(after.Accounts)||
           !before.Documents.SequenceEqual(after.Documents)||
           !before.Characters.Where(raw=>JsonSerializer.Deserialize<CharRow>(raw)!.Id!=owner.Id)
            .SequenceEqual(after.Characters.Where(raw=>JsonSerializer.Deserialize<CharRow>(raw)!.Id!=owner.Id)))
            throw new InvalidDataException("Original unrelated physical rows unchanged");
        var prior=before.Characters.Select(raw=>JsonSerializer.Deserialize<CharRow>(raw)!).Single(r=>r.Id==owner.Id);
        var next=after.Characters.Select(raw=>JsonSerializer.Deserialize<CharRow>(raw)!).Single(r=>r.Id==owner.Id);
        var oldState=JsonNode.Parse(prior.StateJson)!.AsObject();var newState=JsonNode.Parse(next.StateJson)!.AsObject();
        foreach(string key in opcode==857?new[]{"inventory","ex_equip_slot_stat"}:new[]{"equipment","avatar_inventory","worn_avatars","avatar_dyes"}){
            oldState.Remove(key);newState.Remove(key);
        }
        if(!JsonNode.DeepEquals(oldState,newState)||prior!=(next with{StateJson=prior.StateJson}))
            throw new InvalidDataException("Original aura other role attributes unchanged");
        commits++;
    }else if(JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after))
        throw new InvalidDataException("Original rejection/failed save physically unchanged");
    cases.Add(new{Name=name,Label="owner",Opcode=opcode,Body=body,Frames=frames,Before=before,After=after,Selection=false,Fault=fault,Saved=saved});
}
async Task Roster(string name){
    Console.WriteLine("AURA_CASE "+name);
    var before=Capture();var frames=await clients["owner"].Exchange(7,[]);
    if(!frames.Any(f=>f[0]==1&&Opcode(f)==7&&f[16]==1))throw new InvalidDataException("Original C7");
    cases.Add(new{Name=name,Label="owner",Opcode=(ushort)7,Body=Array.Empty<byte>(),Frames=Array.Empty<byte[]>(),Before=before,After=Capture(),Selection=false,Fault=false,Saved=false});
}
try{
    await Open("owner",0,account,password);
    await Select("owner","owner-select",0);CheckAuras(0,0,0,1,false,phase:"owner-select");
    await Action("second-before-unlock",19,Move(1,0,firstAura,3,11,0),false,0,0,0,1,false);
    await Action("wrong-unlock-target",857,Unlock(33),false,0,0,0,1,false);
    await Action("ordinary-coupon-unlock",857,Unlock(11),true,0,0,0,1,true);
    await Action("repeat-coupon-denied",857,Unlock(11),false,0,0,0,1,true);
    await Action("wrong-aura-part",19,Move(1,0,firstAura,3,0,0),false,0,0,0,1,true);
    await Action("primary-aura-wear",19,Move(1,0,firstAura,3,9,0),true,(int)firstAura,0,-1,1,true);
    await Action("secondary-aura-wear",19,Move(1,1,secondAura,3,11,0),true,(int)firstAura,(int)secondAura,-1,-1,true);
    await Action("primary-remove-rollback",19,Move(3,9,firstAura,1,2,0),false,(int)firstAura,(int)secondAura,-1,-1,true,fault:true);
    await Action("primary-remove",19,Move(3,9,firstAura,1,2,0),true,0,(int)secondAura,2,-1,true);
    await Action("secondary-swap",19,Move(1,2,firstAura,3,11,secondAura),true,0,(int)firstAura,-1,2,true);
    await Action("primary-rewear",19,Move(1,2,secondAura,3,9,0),true,(int)secondAura,(int)firstAura,-1,-1,true);
    await Roster("owner-roster-dual");await Select("owner","owner-reselect-dual",0);
    CheckAuras((int)secondAura,(int)firstAura,-1,-1,true);
    await Roster("owner-roster-sibling");await Select("owner","sibling-select",1);
    var other=store.FindCharacter(sibling.Id)!;
    if((CharStore.GetEquipSlotStat(other)&8)!=0||CharStore.GetAvatarInventory(other).Count!=0||
       CharStore.GetWornAvatars(other).Count!=0)
        throw new InvalidDataException("Sibling has no aura or unlocked slot");
    await Roster("sibling-roster");await Select("owner","owner-reselect-after-sibling",0);
    CheckAuras((int)secondAura,(int)firstAura,-1,-1,true);
    await Action("secondary-remove",19,Move(3,11,firstAura,1,3,0),true,(int)secondAura,0,3,-1,true);
    clients["owner"].Dispose();clients.Remove("owner");
    for(int i=0;i<60&&game.IsOnline(owner.Id);i++)await Task.Delay(50);
    if(game.IsOnline(owner.Id))throw new InvalidDataException("Source owner still online");
    cases.Add(new{Name="disconnect",Label="owner",Opcode=(ushort)0,Body=Array.Empty<byte>(),Frames=Array.Empty<byte[]>(),Selection=false,Fault=false,Saved=false});
    await Open("reconnect",1,account,password);await Select("reconnect","owner-relogin",0);
    CheckAuras((int)secondAura,0,3,-1,true);
}finally{
    foreach(var c in clients.Values)c.Dispose();auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;
}
if(cases.Count!=21||commits!=7||rollbacks!=1)throw new InvalidDataException("Original aura operation coverage");
string rust=Required("RUST_COMMIT");
if(!Temporary(rust,"",40))throw new InvalidDataException("Exact Rust commit");
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Cases=cases,OwnerId=owner.Id,SiblingId=sibling.Id,Commits=commits}));
Console.WriteLine("CSHARP_ORDINARY_AURA_PASS cases=21 commits=7 rollback=1 instances=2 coupon=1");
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
