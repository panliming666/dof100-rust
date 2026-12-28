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
    string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_guild_app_source_[0-9]+$"))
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
string gamePassword=Environment.GetEnvironmentVariable("GAME_FIXTURE_PASSWORD")??throw new InvalidDataException("Fixture credential missing");
void AddAccount(string account){
    if(!store.CreateAccount(account,gamePassword))throw new InvalidDataException("Source account creation rejected");
}
CharRow AddRole(string account,string name,int slot=0){
    var row=store.CreateCharacter(account,name,0,slot,0)??throw new InvalidDataException("Source role creation rejected");
    var state=JsonNode.Parse(row.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();
    state["gold"]=500000;state["level"]=20;state["exp"]=CharStore.TotalExpForLevel(20);
    state["created"]=DateTimeOffset.UtcNow.AddDays(-40).ToUnixTimeSeconds();
    row=(CharRow?)commit.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString(),20])??
        throw new InvalidDataException("Source role state rejected");
    return row;
}
foreach(var (account,name) in new[]{("guild_owner","GuildOwner"),("guild_other","GuildOther"),("guild_peer","GuildPeer"),("guild_third","GuildThird"),("guild_guest","GuildGuest"),("guild_full","GuildFull")})
{
    AddAccount(account);players[account]=AddRole(account,name);
}
players["guild_alt"]=AddRole("guild_owner","GuildAlt",1);
players["guild_cooldown"]=AddRole("guild_owner","GuildCool",2);
players["guild_full_alt"]=AddRole("guild_full","GuildFullAlt",1);
var fullMembers=new List<CharRow>();
for(int i=0;i<299;i++){
    string account="guild_fill_"+(i/16).ToString("00");
    if(i%16==0)AddAccount(account);
    fullMembers.Add(AddRole(account,"Fill"+i.ToString("000"),i%16));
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
foreach(var (account,name) in new[]{("guild_owner","青云Guild1"),("guild_other","苍月Guild2"),("guild_full","FullGuild3")}){
    if(!store.GuildDo(Row(account),GuildAction.Create,now,name).Ok||!store.GuildDo(Row(account),GuildAction.Login,now).Ok)
        throw new InvalidDataException("Source guild setup rejected");
}
// Existing isolated guild state, prepared entirely with normal source
// membership operations. The third independent guild really has 300 members.
var fullId=store.GuildFor(Row("guild_full"),now)!.Group.Id;
foreach(var filler in fullMembers)
    if(!store.JoinGuildInvitation(Row("guild_full"),store.FindCharacter(filler.Id)!,fullId,now).Ok)
        throw new InvalidDataException("Source full guild fixture rejected");
if(store.GuildFor(Row("guild_full"),now)!.Members.Length!=300)throw new InvalidDataException("Source full guild count");
if(!store.GuildDo(Row("guild_cooldown"),GuildAction.Join,now,"青云Guild1").Ok||
   !store.GuildDo(Row("guild_cooldown"),GuildAction.Leave,now).Ok)
    throw new InvalidDataException("Source cooldown fixture rejected");
foreach(var name in new[]{"青云Guild1","苍月Guild2"}){
    var result=store.SubmitGuildApplication(Row("guild_alt"),name,"分身正常申请",99,now);
    if(!result.Ok||result.Joined)throw new InvalidDataException("Source pending fixture rejected");
}
var initial=Capture();
var cases=new List<object>();
byte[]? List(string account)=>store.GuildApplications(Row(account)) is {} entries?GuildApplicationPackets.Applications(entries):null;
byte[] Pending(string account)=>GuildApplicationPackets.Pending(store.PendingGuildApplication(Row(account),now));
object Fields(string label,string account,string target,string name,string message,bool success,Physical before,Physical after,byte[] ack,byte[]? targetPending,byte[]? leaderList,byte[]? entered=null,byte[]? info=null,string? feedback=null)=>new{
    Label=label,Account=account,Target=target,Name=name,Message=message,Success=success,Before=before,After=after,
    Ack=ack,Pending=targetPending,List=leaderList,Entered=entered,Info=info,Feedback=feedback==null?null:System.Text.Encoding.GetEncoding(54936).GetBytes(feedback)
};
void Apply(string label,string account,string name,string message,bool success,string leader,bool login=false){
    var prior=Capture();var result=store.SubmitGuildApplication(Row(account),name,message,99,now);
    if(result.Ok!=success)throw new InvalidDataException("Source apply "+label);
    if(result.Joined&&login)store.GuildDo(Row(account),GuildAction.Login,now);
    var after=Capture();
    var ack=result.Ok?GuildApplicationPackets.Applied(result.Guild!):Packets.Fail(23);
    cases.Add(Fields(label,account,account,name,message,success,prior,after,ack,result.Ok?Pending(account):null,result.Ok?List(leader):null,feedback:result.Ok?null:result.Message));
}
void Cancel(string account,int guild,bool success){
    var prior=Capture();bool result=store.CancelGuildApplication(Row(account),guild);
    if(result!=success)throw new InvalidDataException("Source cancel");
    cases.Add(Fields("cancel",account,account,guild.ToString(),"",success,prior,Capture(),result?Packets.Ack():Packets.Fail(23),result?Pending(account):null,null));
}
void Decide(string label,string leader,string target,bool approve,bool success,bool live,bool fault=false){
    var prior=Capture();var targetRow=Row(target);
    var request=approve?new byte[5]:new byte[8];BitConverter.GetBytes(targetRow.Id).CopyTo(request,0);request[4]=99;
    if(fault)Sql("CREATE TRIGGER guild_app_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated guild application fault'");
    GuildApplicationReply result;
    try{result=store.DecideGuildApplication(Row(leader),targetRow.Id,99,approve,now);}
    finally{if(fault)Sql("DROP TRIGGER guild_app_fault");}
    if(result.Ok!=success)throw new InvalidDataException("Source decision "+label);
    byte[]? entered=null,info=null;
    if(success&&approve&&live){
        store.GuildDo(Row(target),GuildAction.Login,now);
        var view=store.GuildFor(Row(target),now)!;
        entered=Packets.GuildEntered(view.Group,Row(target));
        info=Packets.GuildInfo(view,99,_=>((byte)99,(byte)14));
    }
    var ack=result.Ok?new byte[]{1}.Concat(request).ToArray():approve?Packets.Fail(23).Concat(request).ToArray():Packets.Fail(23);
    cases.Add(Fields(label,leader,target,"",result.Message,success,prior,Capture(),ack,success&&live?Pending(target):null,success?List(leader):null,entered,info,success?null:result.Message));
}
Apply("apply first","guild_peer","青云Guild1","申请加入",true,"guild_owner");
Apply("duplicate","guild_peer","青云Guild1","不同留言",true,"guild_owner");
Apply("second pending","guild_peer","苍月Guild2","第二申请",true,"guild_other");
Decide("unauthorized","guild_peer","guild_third",true,false,true);
Cancel("guild_peer",2,true);
Decide("reject","guild_owner","guild_peer",false,true,true);
Apply("third applies","guild_third","青云Guild1","第三申请",true,"guild_owner");
Decide("sql fault","guild_owner","guild_third",true,false,true,true);
Decide("approve online","guild_owner","guild_third",true,true,true);
Apply("peer reapplies","guild_peer","青云Guild1","重新申请",true,"guild_owner");
Decide("ordinary member denied","guild_third","guild_peer",true,false,true);
Decide("approve offline","guild_owner","guild_peer",true,true,false);
var beforeLogin=Capture();store.GuildDo(Row("guild_peer"),GuildAction.Login,now);var afterLogin=Capture();
Apply("same guild","guild_peer","青云Guild1","",true,"guild_owner",true);
Apply("other guild rejected","guild_peer","苍月Guild2","",false,"guild_other");
Apply("guest pending","guild_guest","青云Guild1","普通申请",true,"guild_owner");
var directCases=new List<object>();
void Direct(string label,string actor,string name,bool success,bool fault=false){
    var prior=Capture();var row=Row(actor);
    if(fault)Sql("CREATE TRIGGER guild_alt_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated guild account join fault'");
    GuildReply result;
    try{result=store.GuildDo(row,GuildAction.Join,now,name);}
    finally{if(fault)Sql("DROP TRIGGER guild_alt_fault");}
    if(result.Ok!=success)throw new InvalidDataException("Source direct join "+label);
    var after=Capture();
    if(!prior.Accounts.SequenceEqual(after.Accounts)||!prior.Characters.SequenceEqual(after.Characters))
        throw new InvalidDataException("Direct join changed assets or role records");
    var view=success?store.GuildFor(Row(actor),now):null;
    (byte Group,byte Channel)? Presence(int id)=>id==Row("guild_alt").Id||id==Row("guild_peer").Id||id==Row("guild_third").Id?((byte)99,(byte)14):null;
    directCases.Add(new{Label=label,Actor=actor,Name=name,Success=success,Fault=fault,Before=prior,After=after,
        Feedback=System.Text.Encoding.GetEncoding(54936).GetBytes(result.Message),
        Entered=view==null?null:Packets.GuildEntered(view.Group,row),
        Info=view==null?null:Packets.GuildInfo(view,99,Presence),
        PeerInfo=view==null?null:Packets.GuildInfo(store.GuildFor(Row("guild_peer"),now)!,99,Presence),
        ThirdInfo=view==null?null:Packets.GuildInfo(store.GuildFor(Row("guild_third"),now)!,99,Presence),
        Grade=view==null?(byte)0:GuildExtensionRules.Grade(view.Group,row.Id)});
}
Direct("cross-account pending","guild_guest","青云Guild1",false);
Direct("existing guild","guild_owner","青云Guild1",false);
Direct("invalid name","guild_alt","!",false);
Direct("missing guild","guild_alt","MissingGuild",false);
Direct("foreign guild","guild_alt","苍月Guild2",false);
Direct("same-day cooldown","guild_cooldown","青云Guild1",false);
Direct("full guild","guild_full_alt","FullGuild3",false);
Direct("storage fault","guild_alt","青云Guild1",false,true);
Direct("same-account join","guild_alt","青云Guild1",true);
Direct("duplicate join","guild_alt","青云Guild1",false);
// Existing re-login behavior is independently compared, not invoked by join.
var beforeAltLogin=Capture();
if(!store.GuildDo(Row("guild_alt"),GuildAction.Login,now).Ok)throw new InvalidDataException("Source relog rejected");
var afterAltLogin=Capture();
File.WriteAllText(output,JsonSerializer.Serialize(new{Initial=initial,Now=now.ToUnixTimeSeconds(),Cases=cases,DirectCases=directCases,BeforeAltLogin=beforeAltLogin,AfterAltLogin=afterAltLogin,
    PeerId=Row("guild_peer").Id,GuestId=Row("guild_guest").Id,ThirdId=Row("guild_third").Id,BeforeLogin=beforeLogin,AfterLogin=afterLogin,
    InitialDirectory=GuildApplicationPackets.Check(store.FindGuild("苍月Guild2",now)!),
    Detail=GuildApplicationPackets.Details(store.FindGuild("苍月Guild2",now)!)},new JsonSerializerOptions{WriteIndented=true}));
Console.WriteLine("GUILD_APP_SOURCE_PASS cases="+cases.Count+" direct_cases="+directCases.Count+" full=300");
record Physical(long Revision,string Globals,string[] Accounts,string[] Characters);
