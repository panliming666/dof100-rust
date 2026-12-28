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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||!Regex.IsMatch(options.Database,"^dnf100_rename_activation_source_[0-9]+$")||string.IsNullOrEmpty(options.Password))throw new InvalidOperationException("only isolated loopback fixture");
var dir=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"source-world"));
const string owner="activation_owner";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"fixture-only"))throw new InvalidOperationException("empty fixture");
long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
var commit=typeof(CharStore).GetMethod("CommitCharacterState",BindingFlags.Instance|BindingFlags.NonPublic,null,[typeof(CharRow),typeof(string)],null)!;
var roles=new Dictionary<string,int>();
void Seed(string label,long item,long count,bool locked=false,long cooldown=0){
    var row=store.CreateCharacter(owner,$"Rename{roles.Count}",0,roles.Count,0)!;
    roles[label]=row.Id;
    var state=JsonNode.Parse(row.StateJson)!.AsObject();
    state["inventory"]=new JsonArray(new JsonArray(65,item,count),new JsonArray(66,8474,4));
    if(locked)state["inventory_locks"]=new JsonObject{["65"]=false};
    if(cooldown!=0)state["character_rename"]=JsonSerializer.SerializeToNode(new RenameEntitlement(0,0,cooldown,new(){{"OldName",now+3600}}));
    if(commit.Invoke(store,[row,state.ToJsonString()])==null)throw new InvalidOperationException("fixture seed failed");
}
Seed("stack",2660698,2);Seed("single",2660698,1);Seed("locked",2660698,2,true);Seed("wrong",8474,1);
Seed("missing",2660698,1);Seed("cooldown",2660698,2,false,now+5);Seed("elapsed",2660698,1,false,now-5);
Seed("zero",2660698,0);Seed("fault",2660698,1);
using var sql=new MySqlConnection(connection);sql.Open();
string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
void Sql(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}
long Rev()=>long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1"));
object Capture()=>new{Revision=Rev(),Globals=JsonNode.Parse(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1")),Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value").Select(s=>JsonNode.Parse(s)).ToArray(),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value").Select(s=>JsonNode.Parse(s)).ToArray()};
var cases=new List<object>();
void Case(string name,string label,ushort slot,long at,bool success,bool fault=false){
    var old=store.FindCharacter(roles[label])!;var snapshot=Capture();long revision=Rev();
    var physical=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value");
    if(fault)Sql("CREATE TRIGGER rename_activation_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='local activation test failure'");
    CharRow? saved;
    try{saved=store.ActivateCharacterRename(old,slot,0,at);}finally{if(fault)Sql("DROP TRIGGER rename_activation_fault");}
    if((saved!=null)!=success)throw new InvalidOperationException("source activation result "+name);
    if(success&&Rev()!=revision+1||!success&&(Rev()!=revision||!physical.SequenceEqual(Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value"))))throw new InvalidOperationException("source persistence result "+name);
    var after=store.FindCharacter(roles[label])!;
    var packets=new List<byte[]>();
    if(saved!=null){
       var original=CharStore.GetInventory(old);var next=CharStore.GetInventory(after);var durability=CharStore.GetDurability(after);var unsealed=CharStore.GetUnsealed(after);
       foreach(int pos in original.Select(i=>i.Slot).Union(next.Select(i=>i.Slot)).Order()){
          var item=next.FirstOrDefault(i=>i.Slot==pos);if(original.FirstOrDefault(i=>i.Slot==pos)==item)continue;
          packets.Add(Packets.UpdateItem14(pos,item.ItemId>0?item.ItemId:uint.MaxValue,item.Count,unsealed,durability));
       }
    }
    cases.Add(new{Name=name,Slot=slot,Now=at,Before=old,After=after,Saved=success,Fault=fault,BeforeSnapshot=snapshot,AfterSnapshot=Capture(),InventoryNotices=packets});
}
Case("owned-stack-debit","stack",65,now,true);
Case("already-active","stack",65,now,false);
Case("owned-single-debit","single",65,now,true);
Case("locked-slot","locked",65,now,false);
Case("unrelated-item","wrong",65,now,false);
Case("missing-slot","missing",67,now,false);
Case("cooldown-not-reached","cooldown",65,now,false);
Case("cooldown-boundary","cooldown",65,now+5,true);
Case("invalid-time","elapsed",65,0,false);
Case("elapsed-cooldown","elapsed",65,now,true);
Case("invisible-zero-stock","zero",65,now,false);
Case("storage-failure","fault",65,now,false,true);
Case("storage-retry","fault",65,now,true);
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=pin,Cases=cases}));
Console.WriteLine($"CSHARP_RENAME_ACTIVATION_PASS cases={cases.Count} real-sql=true owned-ticket-only=true");
