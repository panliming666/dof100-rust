using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
if(args.Length!=1)throw new ArgumentException("Explicit isolated fixture output");
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
string Required(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Isolated fixture environment");
bool RandomSuffix(string value,string prefix,int n)=>value.StartsWith(prefix)&&value.Length==prefix.Length+n&&value[prefix.Length..].All(c=>c is >= '0' and <= '9' or >= 'a' and <= 'f');
var connection=Required("CN100_MYSQL_CONNECTION");
var options=new MySqlConnectionStringBuilder(connection);
var sqlUser=Required("RUST_CARGO_LIVE_SQL_USER");
var owner=Required("RUST_CARGO_LIVE_ACCOUNT");
var foreign=Required("RUST_CARGO_LIVE_OTHER_ACCOUNT");
var login=Required("RUST_CARGO_LIVE_LOGIN_PASSWORD");
var otherLogin=Required("RUST_CARGO_LIVE_OTHER_PASSWORD");
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=sqlUser||
    !options.Database.StartsWith("dnf100_cargolive_source_")||options.Database.Length<= "dnf100_cargolive_source_".Length||
    !options.Database["dnf100_cargolive_source_".Length..].All(char.IsAsciiDigit)||
    !RandomSuffix(sqlUser,"cn100_audit_",12)||!RandomSuffix(owner,"cargo_",8)||!RandomSuffix(foreign,"peer_",8)||
    !RandomSuffix(login,"",48)||!RandomSuffix(otherLogin,"",48)||!RandomSuffix(options.Password,"",48))
    throw new InvalidOperationException("Dedicated loopback fixture required");
var output=Path.GetFullPath(args[0]);var dir=Path.GetDirectoryName(output)!;Directory.CreateDirectory(dir);
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"source-log"));var stateDir=Path.Combine(dir,"source-world");
var seedStore=new CharStore(config,log,stateDir);
if(seedStore.Counts()!=(0,0)||!seedStore.CreateAccount(owner,login)||!seedStore.CreateAccount(foreign,otherLogin))
    throw new InvalidOperationException("Fresh source schema required");
var actor=seedStore.CreateCharacter(owner,"仓库甲",0,0,0)!;
var sibling=seedStore.CreateCharacter(owner,"仓库乙",0,1,0)!;
var outsider=seedStore.CreateCharacter(foreign,"仓库丙",0,0,0)!;
const long item=14000;
if(!CharStore.IsKnownEquipment(item)||!CharStore.SeparateCopies(item)||CharStore.CategoryRange(item).Start!=9||
    EquipmentMetadata.Rarity(item)!=0||AccountCargoPolicy.Binding(item)!="[free]"||
    !AccountCargoPolicy.Allows(item,false)||CharStore.VoucherDays(item)!=0)
    throw new InvalidOperationException("Source ordinary instance fixture");
using var sql=new MySqlConnection(connection);sql.Open();
JsonNode Read(string command){using var q=new MySqlCommand(command,sql);return JsonNode.Parse((string)q.ExecuteScalar()!)!;}
long Rev(){using var q=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",sql);return Convert.ToInt64(q.ExecuteScalar());}
JsonNode World()=>Read("SELECT globals_json FROM cn100_world WHERE singleton=1");
JsonNode Physical(int id)=>Read("SELECT snapshot_json FROM cn100_characters WHERE character_id="+id);
JsonObject State(JsonNode row)=>JsonNode.Parse(row["StateJson"]!.GetValue<string>())!.AsObject();
void Role(int id,JsonNode row){using var q=new MySqlCommand("UPDATE cn100_characters SET snapshot_json=@row WHERE character_id=@id",sql);q.Parameters.AddWithValue("row",row.ToJsonString());q.Parameters.AddWithValue("id",id);q.ExecuteNonQuery();}
void Exec(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
foreach(var who in new[]{actor,sibling,outsider}){
    var row=Physical(who.Id);var st=State(row);
    var inv=st["inventory"]!.AsArray();
    for(int i=inv.Count-1;i>=0;i--)if(inv[i]![0]!.GetValue<int>() is 25 or 26)inv.RemoveAt(i);
    if(who.Id==actor.Id){
        inv.Add(new JsonArray(25,item,1));
        st["durability"]=new JsonObject{["25"]=11};
        st["equipment_craft"]=new JsonObject{["25"]=new JsonObject{["Item"]=item,["Upgrade"]=2}};
    }
    st["personal_cargo_items"]=new JsonArray(new JsonArray(0,3151,who.Id==actor.Id?7:3));
    row["StateJson"]=st.ToJsonString();Role(who.Id,row);
}
var globals=World().AsObject();
globals["AccountCargoCapacity"]??=new JsonObject();globals["AccountCargoCapacity"]![owner]=8;globals["AccountCargoCapacity"]![foreign]=8;
globals["AccountCargoItems"]??=new JsonObject();
globals["AccountCargoItems"]![owner]=new JsonObject{["Capacity"]=8,["Gold"]=101,["Items"]=new JsonArray()}.ToJsonString();
globals["AccountCargoItems"]![foreign]=new JsonObject{["Capacity"]=8,["Gold"]=202,["Items"]=new JsonArray(new JsonArray(3,3030,2))}.ToJsonString();
using(var write=new MySqlCommand("UPDATE cn100_world SET globals_json=@root WHERE singleton=1",sql)){
    write.Parameters.AddWithValue("root",globals.ToJsonString());write.ExecuteNonQuery();
}
var store=new CharStore(config,log,stateDir);
var game=new GameServer(config,store,log,new AuthPending());
using var actorWire=new MemoryStream();using var siblingWire=new MemoryStream();using var otherWire=new MemoryStream();
GameSession Session(string account,MemoryStream wire)=>new(){Authed=true,Account=account,Roster=store.ListCharacters(account),Phase="Roster",Stream=wire,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
var sessions=new[]{Session(owner,actorWire),Session(owner,siblingWire),Session(foreign,otherWire)};
var wires=new[]{actorWire,siblingWire,otherWire};
var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;
var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
void Clear(){foreach(var wire in wires){wire.SetLength(0);wire.Position=0;}}
async Task<byte[][]> Frames(MemoryStream wire){using var read=new MemoryStream(wire.ToArray(),writable:false);var frames=new List<byte[]>();while(read.Position<read.Length)frames.Add(await Wire.ReadServerFrameAsync(read,CancellationToken.None));return frames.ToArray();}
async Task Call(int peer,ushort op,byte[] body){await(Task)dispatch.Invoke(game,[wires[peer],sessions[peer],"account-cargo-live-source",op,body])!;}
async Task Select(int peer,int slot){
    Clear();await Call(peer,4,[(byte)slot,0]);
    if(!(bool)current.Invoke(game,[sessions[peer]])!||sessions[peer].Phase!="Town")throw new InvalidOperationException("Source legitimate selected Town owner required");
}
await Select(0,0);await Select(1,1);await Select(2,0);
if(sessions.Any(s=>!(bool)current.Invoke(game,[s])!))throw new InvalidOperationException("Two distinct same-account current sessions required");
JsonNode Account(string id){using var q=new MySqlCommand("SELECT snapshot_json FROM cn100_accounts WHERE account_id=@owner",sql);q.Parameters.AddWithValue("@owner",id);return JsonNode.Parse((string)q.ExecuteScalar()!)!;}
object Snapshot()=>new{Revision=Rev(),Globals=World(),Roles=new[]{Physical(actor.Id),Physical(sibling.Id),Physical(outsider.Id)}};
var initial=new{Accounts=new[]{Account(owner),Account(foreign)},State=Snapshot()};
var cases=new List<object>();int committed=0,peerViews=0;
bool Shared(byte[] f)=>f.Length>=17&&f[0]==0&&BitConverter.ToUInt16(f,1)==13&&f[16]==12;
byte[] Move(byte from,ushort slot,uint template,uint count,byte to,ushort target){
    var b=new byte[28];b[0]=from;BitConverter.GetBytes(slot).CopyTo(b,1);BitConverter.GetBytes(template).CopyTo(b,3);BitConverter.GetBytes(count).CopyTo(b,7);b[11]=to;BitConverter.GetBytes(target).CopyTo(b,12);return b;
}
async Task Check(string name,int peer,byte[] body,bool success,bool notify,bool fault=false,bool leave=false,bool reselect=false){
    Console.WriteLine("ACCOUNT_CARGO_LIVE_CASE "+name);
    byte[][] selectedFrames=[];
    byte[][][] setupShared=[[],[],[]];
    if(leave){Clear();await Call(1,7,[]);if(sessions[1].Selected!=null)throw new InvalidOperationException("Source returned to roster");}
    if(reselect)await Select(1,1);
    if(leave||reselect){
        setupShared=[(await Frames(actorWire)).Where(Shared).ToArray(),(await Frames(siblingWire)).Where(Shared).ToArray(),(await Frames(otherWire)).Where(Shared).ToArray()];
        selectedFrames=reselect?setupShared[1]:[];
        if(setupShared[0].Length!=0||setupShared[2].Length!=0||setupShared[1].Length!=(reselect?1:0))
            throw new InvalidOperationException("Source setup warehouse visibility");
    }
    Clear();
    long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();long rev=Rev();
    var before=Snapshot();
    if(fault)Exec("CREATE TRIGGER cargo_live_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='cargo live isolated rollback'");
    try{await Call(peer,19,body);}finally{if(fault)Exec("DROP TRIGGER cargo_live_fault");}
    var frames=new[]{await Frames(actorWire),await Frames(siblingWire),await Frames(otherWire)};
    if(frames[peer].Length!=(success?3:1)||frames[peer][0][16]!=(success?1:0)||
        Rev()!=rev+(success?1:0))throw new InvalidOperationException("Source actor ordinary transfer result");
    for(int i=0;i<3;i++){
        if(i==peer)continue;
        bool expected=notify&&peer!=2&&i!=2;
        if(frames[i].Length!=(expected?1:0)||(expected&&!Shared(frames[i][0])))
            throw new InvalidOperationException("Source same-account Town fanout boundary");
        if(expected)peerViews++;
    }
    if(success)committed++;
    cases.Add(new{Name=name,Peer=peer,Body=body,Success=success,Fault=fault,Leave=leave,Reselect=reselect,SelectedFrames=selectedFrames,SetupSharedFrames=setupShared,Now=now,Before=before,After=Snapshot(),Frames=frames});
}
await Check("deposit-same-account",0,Move(0,25,(uint)item,1,12,3),true,true);
await Check("repeat-source-empty",0,Move(0,25,(uint)item,1,12,3),false,false);
await Check("sibling-withdraw",1,Move(12,3,(uint)item,1,0,26),true,true);
await Check("world-fault-no-fanout",1,Move(0,26,(uint)item,1,12,4),false,false,fault:true);
await Check("sibling-deposit",1,Move(0,26,(uint)item,1,12,4),true,true);
await Check("roster-peer-not-notified",0,Move(12,4,(uint)item,1,0,25),true,false,leave:true);
await Check("reselected-peer-notified",0,Move(0,25,(uint)item,1,12,3),true,true,reselect:true);
await Check("foreign-owner-isolated",2,Move(12,3,(uint)item,1,0,25),false,false);
foreach(var s in sessions){s.Stream=null;unregister.Invoke(game,[s]);}
if(cases.Count!=8||committed!=5||peerViews!=4)throw new InvalidOperationException("Source live warehouse case counts");
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Initial=initial,Cases=cases}));
Console.WriteLine("CSHARP_ACCOUNT_CARGO_LIVE_PASS cases=8 committed=5 peerViews=4");
