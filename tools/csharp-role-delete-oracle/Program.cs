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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||!Regex.IsMatch(options.Database,"^dnf100_role_delete_source_[0-9]+$")||string.IsNullOrEmpty(options.Password))throw new InvalidOperationException("only isolated loopback fixture");
var dir=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"source-world"));
const string owner="synthetic_delete_owner",foreign="synthetic_delete_other";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"fixture-only")||!store.CreateAccount(foreign,"fixture-only"))throw new InvalidOperationException("empty fixture");
var commit=typeof(CharStore).GetMethod("CommitCharacterState",BindingFlags.Instance|BindingFlags.NonPublic,null,[typeof(CharRow),typeof(string)],null)!;
CharRow Seed(string account,string name,int slot){
    var row=store.CreateCharacter(account,name,0,slot,0)!;
    var state=JsonNode.Parse(row.StateJson)!.AsObject();
    state["exp"]=1234;
    state["completed_quests"]=new JsonArray(9758,9758,8892,17000);
    return (CharRow)(commit.Invoke(store,[row,state.ToJsonString()])??throw new InvalidOperationException("fixture seed"));
}
var a=Seed(owner,"DeleteA",0);var b=Seed(owner,"DeleteB",1);var sibling=Seed(owner,"KeepC",2);var other=Seed(foreign,"OtherD",0);
var optionsBody=new byte[516];BitConverter.GetBytes(512).CopyTo(optionsBody,0);
foreach(var role in new[]{a,b,sibling})if(!store.SaveNativeOptions(owner,role.Id,439,optionsBody))throw new InvalidOperationException("fixture options");
using var sql=new MySqlConnection(connection);sql.Open();
string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}
long Rev()=>long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1"));
object Capture()=>new{Revision=Rev(),Globals=JsonNode.Parse(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1")),Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value").Select(s=>JsonNode.Parse(s)).ToArray(),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value").Select(s=>JsonNode.Parse(s)).ToArray()};
var cases=new List<object>();
void Case(string label,int id,string name,bool success){
    var before=Capture();long revision=Rev();long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    var removed=store.DeleteCharacterByIdentity(owner,id,name);
    if((removed==id)!=success || (success?Rev()!=revision+1:Rev()!=revision))throw new InvalidOperationException("source removal result "+label);
    cases.Add(new{Label=label,Owner=owner,Id=id,Name=name,Now=now,Saved=success,Before=before,After=Capture()});
}
Case("wrong-name",a.Id,"wrong",false);
Case("other-owner",other.Id,other.Name,false);
Case("exact-delete",a.Id,a.Name,true);
Case("repeat",a.Id,a.Name,false);
Case("second-delete",b.Id,b.Name,true);
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=pin,Cases=cases}));
Console.WriteLine($"CSHARP_ROLE_DELETE_PASS cases={cases.Count} real-sql=true");
