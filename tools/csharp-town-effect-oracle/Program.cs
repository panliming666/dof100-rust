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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||!Regex.IsMatch(options.Database,"^dnf100_town_effect_source_[0-9]+$")||string.IsNullOrEmpty(options.Password))throw new InvalidOperationException("only isolated loopback fixture");
var dir=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"source-world"));
const string owner="synthetic_effect_owner";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"fixture-only"))throw new InvalidOperationException("empty fixture");
var commit=typeof(CharStore).GetMethod("CommitCharacterState",BindingFlags.Instance|BindingFlags.NonPublic,null,[typeof(CharRow),typeof(string)],null)!;
var cooldown=typeof(GameServer).GetMethod("TownEffectCooldown",BindingFlags.Static|BindingFlags.NonPublic)!;
int Delay(long id)=>(int)cooldown.Invoke(null,[id])!;
long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
var roles=new Dictionary<string,int>();
void Seed(string label,long item,int slot=65,int count=2,bool locked=false,bool doubled=false){
    var role=store.CreateCharacter(owner,$"Effect{roles.Count}",0,roles.Count,0)!;roles[label]=role.Id;
    var state=JsonNode.Parse(role.StateJson)!.AsObject();
    state["inventory"]=new JsonArray(new JsonArray(slot,item,count),new JsonArray(66,8474,3));
    if(count==1)state["durability"]=new JsonObject{[slot.ToString()]=1};
    if(locked)state["inventory_locks"]=new JsonObject{[slot.ToString()]=false};
    if(doubled)((JsonArray)state["inventory"]!).Add(new JsonArray(slot,10000113,1));
    if(commit.Invoke(store,[role,state.ToJsonString()])==null)throw new InvalidOperationException("fixture seed");
}
long[] items=[2680401,2680415,7576,10000113,10000114,10002625];
foreach(var item in items)Seed(item.ToString(),item,item==7576?3:65,item==10000114?1:2);
Seed("locked",2680401,65,2,true);
Seed("missing",2680401);
Seed("wrong-tab",2680401,121);
Seed("unsupported",490009180); // reward-bearing item is never consumed here
Seed("fault",10000113);
var map=items.Append(490009180).Append(2749112).Append(0).Select(item=>{
    var range=CharStore.CategoryRange(item);
    return new{Item=item,Delay=Delay(item),Start=range.Start,End=range.End};
}).ToArray();
if(map.Take(6).Any(x=>x.Start!=65||x.End!=120||x.Delay<=0)||map.Skip(6).Any(x=>x.Delay!=0))throw new InvalidOperationException("source pure-effect table");
using var sql=new MySqlConnection(connection);sql.Open();
string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
void Sql(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}
long Rev()=>long.Parse(Scalar("SELECT revision FROM cn100_world"));
object Capture()=>new{Revision=Rev(),Globals=JsonNode.Parse(Scalar("SELECT globals_json FROM cn100_world")),Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value").Select(s=>JsonNode.Parse(s)).ToArray(),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value").Select(s=>JsonNode.Parse(s)).ToArray()};
var cases=new List<object>();
void Case(string label,string role,long item,ushort slot,bool success,bool fault=false){
    var old=store.FindCharacter(roles[role])!;var before=Capture();long revision=Rev();var rows=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value");
    if(fault)Sql("CREATE TRIGGER town_effect_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated rollback'");
    CharRow? saved;
    try{
        bool allowed=Delay(item)>0&&CharStore.GetInventory(old).Any(t=>t.Slot==slot&&t.ItemId==item&&t.Count>0)&&CharStore.AllowedBagPosition(old,item,slot)&&!CharStore.LockedInBag(old,slot);
        saved=allowed?store.DeleteBagItems(old,[(0u,slot,item,1L)]):null;
    }finally{if(fault)Sql("DROP TRIGGER town_effect_fault");}
    if((saved!=null)!=success||(success?Rev()!=revision+1:Rev()!=revision||!rows.SequenceEqual(Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value"))))throw new InvalidOperationException("source effect result "+label);
    var current=store.FindCharacter(old.Id)!;
    var diffs=new List<byte[]>();
    if(saved!=null){
        var oldRows=CharStore.GetInventory(old);var next=CharStore.GetInventory(current);
        foreach(int pos in oldRows.Select(x=>x.Slot).Union(next.Select(x=>x.Slot)).Order()){
            var a=oldRows.FirstOrDefault(x=>x.Slot==pos);var b=next.FirstOrDefault(x=>x.Slot==pos);
            if(a==b)continue;
            diffs.Add(Packets.UpdateItem14(pos,b.ItemId>0?b.ItemId:uint.MaxValue,b.Count,CharStore.GetUnsealed(current),CharStore.GetDurability(current)));
        }
    }
    cases.Add(new{Label=label,Role=old.Id,Item=item,Slot=slot,Now=now,Saved=success,Fault=fault,Before=before,After=Capture(),Diffs=diffs});
}
foreach(var item in items)Case("pure-"+item,item.ToString(),item,item==7576?(ushort)3:(ushort)65,true);
Case("locked","locked",2680401,65,false);
Case("missing","missing",2680401,67,false);
Case("wrong-tab","wrong-tab",2680401,121,false);
Case("reward-bearing-refusal","unsupported",490009180,65,false);
Case("rollback","fault",10000113,65,false,true);
Case("retry","fault",10000113,65,true);
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=pin,Catalog=map,Cases=cases}));
Console.WriteLine($"CSHARP_TOWN_EFFECT_PASS cases={cases.Count} pure=6 real-sql=true");
