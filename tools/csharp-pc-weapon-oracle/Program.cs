using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;
const string pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
if(args.Length!=1)throw new ArgumentException("explicit output path required");
string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??throw new InvalidOperationException("Isolated source database required");
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||!Regex.IsMatch(options.Database,"^dnf100_pc_weapon_source_[0-9]+$")||string.IsNullOrEmpty(options.Password))throw new InvalidOperationException("only isolated loopback fixture");
var dir=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"source-world"));
const string owner="synthetic_rental_owner";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"fixture-only"))throw new InvalidOperationException("empty fixture");
var commit=typeof(CharStore).GetMethod("CommitCharacterState",BindingFlags.Instance|BindingFlags.NonPublic,null,[typeof(CharRow),typeof(string)],null)!;
var now=DateTimeOffset.UtcNow;long seconds=now.ToUnixTimeSeconds(),end=PcRoomRental.Reset(now);
const int sword=401000096;
var catalog=new List<object>();
for(int job=0;job<=16;job++)for(int choice=0;choice<=5;choice++){
    var item=PcRoomRental.Weapon(job,choice);
    if(item!=0&&(EquipmentMetadata.Rarity(item)==7||RepairCatalog.MaxDurability(item)<=0))throw new InvalidOperationException("unexpected source item");
    catalog.Add(new{Job=job,Choice=choice,Item=item,Durability=RepairCatalog.MaxDurability(item)});
}
var roles=new Dictionary<string,int>();
void Seed(string label,Action<JsonObject>? configure=null){
    var role=store.CreateCharacter(owner,$"Rent{roles.Count}",0,roles.Count,0)!;roles[label]=role.Id;
    var state=JsonNode.Parse(role.StateJson)!.AsObject();
    state["inventory"]=new JsonArray(new JsonArray(65,8474,3));
    configure?.Invoke(state);
    if(commit.Invoke(store,[role,state.ToJsonString()])==null)throw new InvalidOperationException("fixture seed");
}
JsonNode Mark(long expiry,bool valid=true,byte privilege=0)=>JsonSerializer.SerializeToNode(new CharStore.CraftState(sword,Upgrade:7,Forge:3,NoDisassembly:valid,NoEpicExchange:valid,GrowthUntil:expiry,PrivilegeLease:privilege))!;
void Prior(JsonObject state,long expiry,int key=9,bool valid=true,byte privilege=0){
    if(key<65536)((JsonArray)state["inventory"]!).Add(new JsonArray(key,sword,1));
    else state["equipment"]=new JsonArray(new JsonArray(key-65536,sword));
    state["equipment_craft"]=new JsonObject{[key.ToString()]=Mark(expiry,valid,privilege)};
}
Seed("initial");
Seed("locked",s=>{Prior(s,end);s["equipment_lock"]=new JsonObject{["9"]=false};});
Seed("full",s=>{for(int slot=9;slot<=40;slot++)((JsonArray)s["inventory"]!).Add(new JsonArray(slot,401000097,1));});
Seed("ordinary",s=>((JsonArray)s["inventory"]!).Add(new JsonArray(9,sword,1)));
Seed("worn",s=>Prior(s,end,65547));
Seed("unmarked",s=>Prior(s,end,9,false));
Seed("different-lease",s=>Prior(s,end,9,true,1));
Seed("expired",s=>Prior(s,seconds-10));
Seed("fault");
using var sql=new MySqlConnection(connection);sql.Open();
string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
void Sql(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}
long Rev()=>long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1"));
object Capture()=>new{Revision=Rev(),Globals=JsonNode.Parse(Scalar("SELECT globals_json FROM cn100_world")),Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value").Select(s=>JsonNode.Parse(s)).ToArray(),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value").Select(s=>JsonNode.Parse(s)).ToArray()};
byte[] Decorate(CharRow row,byte[] body){
    int start=body[0]==0?5:3;
    int count=BitConverter.ToUInt16(body,start-2);
    var craft=CharStore.GetCraftState(row);var abilities=CharStore.GetChangeAbility(row);
    for(int i=0;i<count;i++){
        int at=start+153*i;int slot=BitConverter.ToUInt16(body,at);
        int key=body[0]==3?65536+CharStore.InternalSlotForActorSlot(slot):slot;
        Packets.ApplyCraftAttributes(body,at,key,craft,abilities);
    }
    return body;
}
var cases=new List<object>();
void Case(string label,string role,int choice,bool success,bool fault=false){
    var old=store.FindCharacter(roles[role])!;var before=Capture();long revision=Rev();var rows=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value");
    if(fault)Sql("CREATE TRIGGER pc_weapon_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated rental rollback'");
    CharRow? saved;string reason;
    try{saved=store.RentPcWeapon(old,choice,now,out reason);}finally{if(fault)Sql("DROP TRIGGER pc_weapon_fault");}
    if((saved!=null)!=success|| (success?Rev()!=revision+1:Rev()!=revision||!rows.SequenceEqual(Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value"))))throw new InvalidOperationException(label+" source mismatch");
    var row=store.FindCharacter(old.Id)!;
    var worn=Decorate(row,Packets.WornSnapshot13(row));
    var bag=Decorate(row,Packets.ItemMain13Town((uint)Math.Max(0,CharStore.GetGold(row)),CharStore.GetInventory(row),CharStore.GetExpansionExtraSlots(row),CharStore.GetUnsealed(row),CharStore.GetDurability(row)));
    cases.Add(new{Label=label,Role=old.Id,Choice=choice,Now=seconds,Reason=reason,Saved=success,Fault=fault,Before=before,After=Capture(),Worn=worn,Bag=bag});
}
Case("new","initial",0,true);
Case("same","initial",0,false);
Case("swap","initial",1,true);
Case("bad-option","initial",5,false);
Case("locked","locked",1,false);
Case("full","full",0,false);
Case("ordinary-copy","ordinary",0,true);
Case("worn-swap","worn",1,true);
Case("uncertain-marker","unmarked",1,false);
Case("different-lease","different-lease",1,false);
Case("expired-renew","expired",0,true);
Case("rollback","fault",0,false,true);
Case("retry","fault",0,true);
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=pin,Catalog=catalog,Cases=cases}));
Console.WriteLine($"CSHARP_PC_WEAPON_PASS cases={cases.Count} catalog={catalog.Count} real-sql=true");
