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
string user=Environment.GetEnvironmentVariable("RUST_AUTH_TEST_USER")??throw new InvalidDataException("Dedicated fixture user required");
string gamePassword=Environment.GetEnvironmentVariable("GAME_FIXTURE_PASSWORD")??throw new InvalidDataException("Dedicated game fixture password required");
if(args.Length!=1||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=Pin||
    options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=user||!Regex.IsMatch(user,"^audit_[a-f0-9]{16}$")||!Regex.IsMatch(gamePassword,"^[a-f0-9]{48}$")||
    string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_guild_exit_source_[0-9]+$"))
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
foreach(var (account,name) in new[]{("guild_owner","GuildOwner"),("guild_other","GuildOther"),("guild_deputy","GuildDeputy"),("guild_peer","GuildPeer"),("guild_member","GuildMember"),("guild_leave","GuildLeave"),("guild_chat","GuildChat")})
{
    if(!store.CreateAccount(account,gamePassword))throw new InvalidDataException("Source account creation rejected");
    var row=store.CreateCharacter(account,name,0,0,0)??throw new InvalidDataException("Source role creation rejected");
    var state=JsonNode.Parse(row.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();
    state["gold"]=500000;state["level"]=20;state["exp"]=CharStore.TotalExpForLevel(20);
    state["created"]=DateTimeOffset.UtcNow.AddDays(-40).ToUnixTimeSeconds();
    row=(CharRow?)commit.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString(),20])??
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
var now=DateTimeOffset.UtcNow;
CharRow Row(string account)=>store.FindCharacter(players[account].Id)!;
foreach(var (account,name) in new[]{("guild_owner","青云Guild1"),("guild_other","苍月Guild2")}){
    if(!store.GuildDo(Row(account),GuildAction.Create,now,name).Ok||!store.GuildDo(Row(account),GuildAction.Login,now).Ok)
        throw new InvalidDataException("Source guild setup rejected");
}
foreach(var account in new[]{"guild_deputy","guild_peer","guild_member","guild_leave","guild_chat"}){
    if(!store.JoinGuildInvitation(Row("guild_owner"),Row(account),1,now).Ok||!store.GuildDo(Row(account),GuildAction.Login,now).Ok)
        throw new InvalidDataException("Source guild member setup rejected");
}
foreach(var account in new[]{"guild_deputy","guild_peer"}){
    if(!store.GuildGrade(Row("guild_owner"),"source-grade-"+account,"fixture",2,null,null,Row(account).Id).Ok)
        throw new InvalidDataException("Source legitimate grade setup rejected");
}
var initial=Capture();
var cases=new List<object>();
void Exit(string label,string account,string target,GuildAction action,bool success,bool fault=false){
    var prior=Capture();var row=Row(account);var priorGuild=store.GuildFor(row,now)!;
    if(fault)Sql("CREATE TRIGGER guild_exit_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated guild exit fault'");
    GuildReply result;
    try{result=store.GuildDo(row,action,now,action==GuildAction.Leave?"":Row(target).Name);}
    finally{if(fault)Sql("DROP TRIGGER guild_exit_fault");}
    if(result.Ok!=success)throw new InvalidDataException("Source exit "+label);
    byte[] ack=success?Packets.GuildExit(priorGuild.Group.Name,action==GuildAction.Leave?row.Name:Row(target).Name,99):Packets.Fail(106);
    byte[]? info=null;
    if(success){
        var owner=store.GuildFor(Row("guild_owner"),now)!;info=Packets.GuildInfo(owner,99,_=>((byte)99,(byte)14));
    }
    cases.Add(new{Label=label,Account=account,Target=target,Success=success,Fault=fault,Before=prior,After=Capture(),
        Ack=ack,Feedback=System.Text.Encoding.GetEncoding(54936).GetBytes(result.Message),Info=info});
}
void Apply(string label,string account,bool success,DateTimeOffset at){
    var prior=Capture();var result=store.SubmitGuildApplication(Row(account),"青云Guild1","",99,at);
    if(result.Ok!=success)throw new InvalidDataException("Source reapplication "+label);
    cases.Add(new{Label=label,Account=account,Target=account,Success=success,Fault=false,Before=prior,After=Capture(),
        Ack=success?GuildApplicationPackets.Applied(result.Guild!):Packets.Fail(23),
        Feedback=success?null:System.Text.Encoding.GetEncoding(54936).GetBytes(result.Message),Info=(byte[]?)null});
}
Exit("owner cannot leave","guild_owner","guild_owner",GuildAction.Leave,false);
Exit("regular cannot expel","guild_member","guild_owner",GuildAction.Expel,false);
Exit("equal grade","guild_deputy","guild_peer",GuildAction.Expel,false);
Exit("higher grade","guild_deputy","guild_owner",GuildAction.Expel,false);
Exit("different guild","guild_deputy","guild_other",GuildAction.Expel,false);
Exit("sql fault","guild_deputy","guild_member",GuildAction.Expel,false,true);
Exit("lower grade expelled","guild_deputy","guild_member",GuildAction.Expel,true);
Apply("expelled same day","guild_member",true,now);
Exit("voluntary native","guild_leave","guild_leave",GuildAction.Leave,true);
Apply("voluntary cooldown","guild_leave",false,now);
Exit("voluntary chat","guild_chat","guild_chat",GuildAction.Leave,true);
Apply("voluntary next service day","guild_leave",true,now.AddDays(1));
File.WriteAllText(output,JsonSerializer.Serialize(new{Initial=initial,Now=now.ToUnixTimeSeconds(),Cases=cases},
    new JsonSerializerOptions{WriteIndented=true}));
Console.WriteLine("GUILD_EXIT_SOURCE_PASS cases="+cases.Count);
record Physical(long Revision,string Globals,string[] Accounts,string[] Characters);
