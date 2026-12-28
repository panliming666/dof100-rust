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
    string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_guild_create_source_[0-9]+$"))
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
var players=new Dictionary<string,CharRow>();
foreach(var (account,name,level,gold) in new[]{
    ("guild_owner","GuildOwner",20,500000),("guild_peer","GuildPeer",20,500000),
    ("guild_low","GuildLow",9,500000),("guild_short","GuildShort",20,100000)})
{
    if(!store.CreateAccount(account,"social-test-only"))throw new InvalidDataException("Source account creation rejected");
    var row=store.CreateCharacter(account,name,0,0,0)??throw new InvalidDataException("Source role creation rejected");
    var state=JsonNode.Parse(row.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();
    state["gold"]=gold;state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);
    state["created"]=DateTimeOffset.UtcNow.AddDays(-40).ToUnixTimeSeconds();
    row=(CharRow?)commit.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString(),level])??
        throw new InvalidDataException("Source role state rejected");
    players[account]=row;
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
var now=DateTimeOffset.UtcNow;
var cases=new List<object>();
object[] CreatePackets(CharRow row,GuildView view){
    var g=view.Group;
    return [
        new {Opcode=14,Body=Packets.GoldWallet14((uint)CharStore.GetGold(row))},
        new {Opcode=71,Body=Packets.GuildCreated(g)},
        new {Opcode=127,Body=new byte[]{GuildExtensionRules.Grade(g,row.Id)}},
        new {Opcode=70,Body=Packets.GuildInfo(view,99,id=>id==row.Id?((byte)99,(byte)14):null)},
        new {Opcode=283,Body=GuildExtensionPackets.Actor(view)},
        new {Opcode=1819,Body=GuildExtensionPackets.Facilities(g)},
        new {Opcode=1821,Body=GuildExtensionPackets.Benefits(g,row.Id,now.ToUnixTimeSeconds())},
        new {Opcode=1822,Body=new byte[16]},
        new {Opcode=1912,Body=GuildExtensionPackets.Circles(view,99)},
        new {Opcode=1914,Body=GuildExtensionPackets.CircleMembers(view,99)}
    ];
}
void Case(string label,string account,string name,GuildAction action,bool success,bool fault=false){
    var prior=Capture();
    var row=store.FindCharacter(players[account].Id)!;
    if(fault)Sql("CREATE TRIGGER guild_create_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated guild creation fault'");
    GuildReply result;
    try{result=store.GuildDo(row,action,now,name);}
    finally{if(fault)Sql("DROP TRIGGER guild_create_fault");}
    if(result.Ok!=success)throw new InvalidDataException("Unexpected source guild case "+label);
    var after=Capture();
    var packets=result.Ok&&action==GuildAction.Create?CreatePackets(result.Row,store.GuildFor(result.Row,now)!):Array.Empty<object>();
    cases.Add(new{Label=label,Account=account,Name=name,Action=action.ToString(),Success=success,Fault=fault,
        Message=result.Message,MessageBytes=System.Text.Encoding.GetEncoding(54936).GetBytes(result.Message),Gold=CharStore.GetGold(result.Row),Before=prior,After=after,Packets=packets});
}
Case("short name","guild_owner","A",GuildAction.Check,false);
Case("fraction","guild_owner","A½",GuildAction.Check,false);
Case("space","guild_owner","AB CD",GuildAction.Check,false);
Case("level","guild_low","青云Guild1",GuildAction.Check,false);
Case("funds","guild_short","青云Guild1",GuildAction.Check,false);
Case("owner check","guild_owner","青云Guild1",GuildAction.Check,true);
Case("peer check","guild_peer","青云guild1",GuildAction.Check,true);
Case("owner creates","guild_owner","青云Guild1",GuildAction.Create,true);
Case("duplicate name","guild_peer","青云guild1",GuildAction.Create,false);
Case("already member","guild_owner","另一公会",GuildAction.Check,false);
Case("second check","guild_peer","苍月Guild2",GuildAction.Check,true);
Case("sql fault","guild_peer","苍月Guild2",GuildAction.Create,false,true);
Case("second creates","guild_peer","苍月Guild2",GuildAction.Create,true);
File.WriteAllText(output,JsonSerializer.Serialize(new{Initial=initial,Now=now.ToUnixTimeSeconds(),Cases=cases},
    new JsonSerializerOptions{WriteIndented=true}));
Console.WriteLine("GUILD_CREATE_SOURCE_PASS cases="+cases.Count);
record Physical(long Revision,string Globals,string[] Accounts,string[] Characters);
