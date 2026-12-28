using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
System.Text.Encoding.RegisterProvider(System.Text.CodePagesEncodingProvider.Instance);
string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??throw new InvalidDataException("Dedicated fixture required");
var options=new MySqlConnectionStringBuilder(connection);
if(args.Length!=1||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=Pin||
    options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||
    string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_live_activity_source_[0-9]+$"))
    throw new InvalidDataException("Dedicated local source fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"source-log"));
var root=Path.Combine(dir,"source-world");
Directory.CreateDirectory(root);
var store=new CharStore(cfg,log,root);
const BindingFlags Hidden=BindingFlags.Instance|BindingFlags.NonPublic;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
var roles=new Dictionary<string,CharRow>();
foreach(var (account,group,names) in new[]{
    ("privacy_owner","ownergroup",new[]{"OwnerOne","OwnerTwo"})
})
{
    if(!store.CreateAccount(account,"social-test-only"))throw new InvalidDataException("Source account creation rejected");
    for(int slot=0;slot<names.Length;slot++)
    {
        var row=store.CreateCharacter(account,names[slot],0,slot,0)??throw new InvalidDataException("Source role creation rejected");
        var state=JsonNode.Parse(row.StateJson)!.AsObject();
        state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();
        state["gold"]=12345;state["level"]=20;state["exp"]=CharStore.TotalExpForLevel(20);
        state["created"]=DateTimeOffset.UtcNow.AddDays(-40).ToUnixTimeSeconds();
        roles[names[slot]]=(CharRow?)commit.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString(),20])??
            throw new InvalidDataException("Source role state rejected");
    }
    if(group.Length>0)store.SetAdventureGroup(account,group);
}
Physical Capture()
{
    using var sql=new MySqlConnection(connection);sql.Open();
    string[] Rows(string query){using var cmd=new MySqlCommand(query,sql);using var reader=cmd.ExecuteReader();var values=new List<string>();while(reader.Read())values.Add(reader.GetString(0));return values.ToArray();}
    var accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id");
    var characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id");
    using var world=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql);
    using var reader=world.ExecuteReader();
    if(!reader.Read())throw new InvalidDataException("Source world unavailable");
    return new(reader.GetInt64(0),reader.GetString(1),accounts,characters);
}
void Sql(string statement){using var conn=new MySqlConnection(connection);conn.Open();using var cmd=new MySqlCommand(statement,conn);cmd.ExecuteNonQuery();}
var initial=Capture();
string path=Path.Combine(root,"state","activities.json");
var baseline=new ActivityControl.Snapshot(17,false,new ActivityControl.Entry[]{
    new(389,"与土罐携手·阿拉德流浪之旅",false),
    new(2208,"累计签到",false,DateTimeOffset.UtcNow.AddDays(-7),null),
    new(2403,"黄金之沙 神秘之瞳",false)
});
File.WriteAllText(path,JsonSerializer.Serialize(baseline));
var control=new ActivityControl(Path.GetDirectoryName(path)!);
var cases=new List<object>();
void CaptureDisplay(string label){
    cases.Add(new{Label=label,Settings=control.Read(),Visibility=control.VisibilityPacket()});
}
CaptureDisplay("initial-disabled");
control.Update(17,true,[new(389,"与土罐携手·阿拉德流浪之旅",true)]);
CaptureDisplay("journey-enabled");
control.Update(18,true,[new(389,"流浪之旅 保留修订",true)]);
CaptureDisplay("same-visibility-revision");
control.Update(19,false,[new(389,"流浪之旅 保留修订",false)]);
CaptureDisplay("journey-disabled");
control.Update(20,true,[new(2208,"累计签到",true)]);
CaptureDisplay("weekly-enabled");
control.Update(21,false,[new(2208,"累计签到",false)]);
CaptureDisplay("weekly-disabled");
control.Update(22,true,[new(389,"流浪之旅 保留修订",true)]);
CaptureDisplay("journey-reopened");
File.WriteAllText(output,JsonSerializer.Serialize(new{Initial=initial,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Cases=cases},new JsonSerializerOptions{WriteIndented=true}));
Console.WriteLine("LIVE_ACTIVITY_SOURCE_PASS cases="+cases.Count);
record Physical(long Revision,string Globals,string[] Accounts,string[] Characters);
