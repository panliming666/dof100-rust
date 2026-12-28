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
    options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=Environment.GetEnvironmentVariable("RUST_AUTH_TEST_USER")||
    !Regex.IsMatch(options.UserID,"^audit_[0-9a-f]{16}$")||
    string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_guild_invite_source_[0-9]+$"))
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
foreach(var (account,name) in new[]{("guild_owner","GuildOwner"),("guild_other","GuildOther"),("guild_peer","GuildPeer"),("guild_third","GuildThird"),("guild_candidate","GuildCand"),("guild_guest","GuildGuest")})
{
    if(!store.CreateAccount(account,(Environment.GetEnvironmentVariable("GAME_FIXTURE_PASSWORD")??throw new InvalidDataException("Fixture credential missing"))))throw new InvalidDataException("Source account creation rejected");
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
if(!store.SubmitGuildApplication(Row("guild_peer"),"青云Guild1","正常申请",99,now).Ok||
    !store.DecideGuildApplication(Row("guild_owner"),Row("guild_peer").Id,99,true,now).Ok||
    !store.GuildDo(Row("guild_peer"),GuildAction.Login,now).Ok)
    throw new InvalidDataException("Source ordinary member setup rejected");
var initial=Capture();
byte[] Invite()=>GuildApplicationPackets.Invitation(store.GuildFor(Row("guild_owner"),now)!,Row("guild_owner").Name);
var firstInvitation=Invite();
var declineCandidate=GuildApplicationPackets.InvitationResult(false,Row("guild_candidate").Name);
var cases=new List<object>();
void Join(string account,bool success,bool fault=false){
    var invitation=Invite();var prior=Capture();
    if(fault)Sql("CREATE TRIGGER guild_invite_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated guild invitation fault'");
    GuildApplicationReply result;
    try{result=store.JoinGuildInvitation(Row("guild_owner"),Row(account),1,now);}
    finally{if(fault)Sql("DROP TRIGGER guild_invite_fault");}
    if(result.Ok!=success)throw new InvalidDataException("Source invitation join "+account);
    byte[]? entered=null,info=null;
    if(success){
        store.GuildDo(Row(account),GuildAction.Login,now);
        var view=store.GuildFor(Row(account),now)!;
        entered=Packets.GuildEntered(view.Group,Row(account));
        info=Packets.GuildInfo(view,99,_=>((byte)99,(byte)14));
    }
    cases.Add(new{Account=account,Success=success,Fault=fault,Before=prior,After=Capture(),Invite=invitation,
        Result=GuildApplicationPackets.InvitationResult(success,Row(account).Name),Ack=success?Packets.Ack():Packets.Fail(103),Entered=entered,Info=info});
}
Join("guild_candidate",false,true);
Join("guild_candidate",true);
Join("guild_third",true);
File.WriteAllText(output,JsonSerializer.Serialize(new{Initial=initial,Now=now.ToUnixTimeSeconds(),Cases=cases,FirstInvite=firstInvitation,
    DeclineCandidate=declineCandidate,OwnerId=Row("guild_owner").Id,CandidateId=Row("guild_candidate").Id,ThirdId=Row("guild_third").Id},new JsonSerializerOptions{WriteIndented=true}));
Console.WriteLine("GUILD_INVITE_SOURCE_PASS cases="+cases.Count);
record Physical(long Revision,string Globals,string[] Accounts,string[] Characters);
