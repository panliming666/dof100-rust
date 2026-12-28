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
    string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_guild_grade_source_[0-9]+$"))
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
foreach(var (account,name) in new[]{("rank_owner","RankOwner"),("rank_other","RankOther"),("rank_deputy","RankDeputy"),("rank_peer","RankPeer"),("rank_member","RankMember")})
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
foreach(var (account,name) in new[]{("rank_owner","青云Rank1"),("rank_other","苍月Rank2")}){
    if(!store.GuildDo(Row(account),GuildAction.Create,now,name).Ok||!store.GuildDo(Row(account),GuildAction.Login,now).Ok)
        throw new InvalidDataException("Source guild setup rejected");
}
foreach(var account in new[]{"rank_deputy","rank_peer","rank_member"}){
    if(!store.JoinGuildInvitation(Row("rank_owner"),Row(account),1,now).Ok||!store.GuildDo(Row(account),GuildAction.Login,now).Ok)
        throw new InvalidDataException("Source member setup rejected");
}
if(!store.GuildGrade(Row("rank_owner"),"fixture-peer-grade","fixture",2,null,null,Row("rank_peer").Id).Ok)
    throw new InvalidDataException("Source peer grade setup rejected");
if(!store.GuildCircleAction(Row("rank_member"),"fixture-public-circle","fixture",0,1,"RankCircle","","",0,false).Ok)
    throw new InvalidDataException("Source public circle setup rejected");
var initial=Capture();
uint defaultMask=GuildExtensionRules.Permissions(store.GuildFor(Row("rank_owner"),now)!.Group,2);
uint appointed=defaultMask|GuildExtensionRules.Appoint;
var cases=new List<object>();
byte[] Text(string text){var raw=System.Text.Encoding.GetEncoding(54936).GetBytes(text);return [..BitConverter.GetBytes(raw.Length),..raw];}
byte[] Assignment(string account,byte grade)=>[99,..Text(Row(account).Name),grade];
byte[] Mask(byte grade,uint mask)=>[grade,..BitConverter.GetBytes(mask)];
byte[] Label(byte grade,string name)=>[grade,..Text(name)];
object Views(){
    var result=new Dictionary<string,object>();
    foreach(var account in new[]{"rank_owner","rank_deputy","rank_peer","rank_member"}){
        var current=Row(account);var view=store.GuildFor(current,now)!;
        result[account]=new{Rank=GuildExtensionRules.Grade(view.Group,current.Id),Circle=GuildExtensionRules.Group(view.Group,current.Id),
            Info=Packets.GuildInfo(view,99,_=>((byte)99,(byte)14))};
    }
    return result;
}
void Change(string label,string account,ushort opcode,byte[] body,byte grade,bool success,uint? mask=null,string? gradeName=null,string? target=null,bool fault=false,string? receiptOverride=null){
    var prior=Capture();
    string receipt=receiptOverride??"source-rank-"+cases.Count;
    if(fault)Sql("CREATE TRIGGER guild_grade_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated guild grade fault'");
    GuildExtensionResult result;
    try{result=store.GuildGrade(Row(account),receipt,Convert.ToHexString(body),grade,mask,gradeName,target is null?0:Row(target).Id);}
    finally{if(fault)Sql("DROP TRIGGER guild_grade_fault");}
    if(result.Ok!=success)throw new InvalidDataException("Source grade "+label);
    byte[] ack=success?(opcode==126?[1,0,..body]:Packets.Ack()):Packets.Fail(34);
    cases.Add(new{Label=label,Account=account,Opcode=opcode,Body=body,Success=success,Fault=fault,Before=prior,After=Capture(),Ack=ack,
        Feedback=success?null:System.Text.Encoding.GetEncoding(54936).GetBytes(result.Message),Views=success?Views():null});
}
Change("ordinary cannot appoint","rank_member",126,Assignment("rank_deputy",3),3,false,target:"rank_deputy");
Change("invalid grade one","rank_owner",126,Assignment("rank_deputy",1),1,false,target:"rank_deputy");
Change("cannot appoint self","rank_owner",126,Assignment("rank_owner",2),2,false,target:"rank_owner");
Change("owner assigns deputy","rank_owner",126,Assignment("rank_deputy",2),2,true,target:"rank_deputy");
Change("deputy default cannot appoint","rank_deputy",126,Assignment("rank_member",3),3,false,target:"rank_member");
Change("deputy cannot edit rank mask","rank_deputy",740,Mask(2,appointed),2,false,mask:appointed);
Change("immutable permission denied","rank_owner",740,Mask(2,defaultMask^4),2,false,mask:defaultMask^4);
Change("owner grants source appoint permission","rank_owner",740,Mask(2,appointed),2,true,mask:appointed);
Change("requested equal grade denied","rank_deputy",126,Assignment("rank_member",2),2,false,target:"rank_member");
Change("target equal grade denied","rank_deputy",126,Assignment("rank_peer",3),3,false,target:"rank_peer");
Change("storage fault preserves circle","rank_deputy",126,Assignment("rank_member",3),3,false,target:"rank_member",fault:true);
Change("authorized lower grade removes circle","rank_deputy",126,Assignment("rank_member",3),3,true,target:"rank_member",receiptOverride:"source-replay");
Change("exact replay","rank_deputy",126,Assignment("rank_member",3),3,true,target:"rank_member",receiptOverride:"source-replay");
Change("different input same receipt denied","rank_deputy",126,Assignment("rank_member",4),4,false,target:"rank_member",receiptOverride:"source-replay");
Change("duplicate grade name denied","rank_owner",741,Label(2,"会长"),2,false,gradeName:"会长");
Change("owner renames grade","rank_owner",741,Label(2,"小队长"),2,true,gradeName:"小队长");
Change("deputy cannot rename grade","rank_deputy",741,Label(2,"另一名"),2,false,gradeName:"另一名");
Change("owner removes notice permission","rank_owner",740,Mask(2,appointed&~GuildExtensionRules.Notice),2,true,mask:appointed&~GuildExtensionRules.Notice);
{
    var prior=Capture();var result=store.GuildDo(Row("rank_deputy"),GuildAction.Announce,now,"不应变更");
    if(result.Ok)throw new InvalidDataException("Source notice permission not enforced");
    cases.Add(new{Label="revoked notice denied",Account="rank_deputy",Opcode=(ushort)154,Body=Text("不应变更"),Success=false,Fault=false,Before=prior,After=Capture(),
        Ack=Packets.Fail(106),Feedback=System.Text.Encoding.GetEncoding(54936).GetBytes(result.Message),Views=(object?)null});
}
Change("invalid grade six","rank_owner",741,Label(6,"无效"),6,false,gradeName:"无效");
// Inputs proven legitimate by the actual source owner grade transaction after
// the ordinary 20-case state. Native sends these only in a genuine non-Town
// context and must refuse before creating any receipt or mutation.
Change("town-authorized assignment","rank_owner",126,Assignment("rank_member",4),4,true,target:"rank_member");
Change("town-authorized mask","rank_owner",740,Mask(2,appointed),2,true,mask:appointed);
Change("town-authorized label","rank_owner",741,Label(2,"普通职级"),2,true,gradeName:"普通职级");
File.WriteAllText(output,JsonSerializer.Serialize(new{Initial=initial,Now=now.ToUnixTimeSeconds(),Cases=cases.Take(20),GuardInputs=cases.Skip(20)},new JsonSerializerOptions{WriteIndented=true}));
Console.WriteLine("GUILD_GRADE_SOURCE_PASS cases=20 guard_inputs="+(cases.Count-20));
record Physical(long Revision,string Globals,string[] Accounts,string[] Characters);
