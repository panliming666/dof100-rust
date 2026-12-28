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
    string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_guild_circle_source_[0-9]+$"))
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
foreach(var (account,name) in new[]{("circle_owner","CircleOwner"),("circle_lead","CircleLead"),("circle_member","CircleMem"),("circle_peer","CirclePeer"),("circle_invite","CircleInv"),("circle_rate","CircleRate"),("circle_other","CircleOther"),("circle_guest","CircleGuest")}.Concat(Enumerable.Range(0,10).Select(i=>($"circle_cap{i}",$"CircleCap{i}"))))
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


string Code(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidDataException("Dedicated synthetic circle credential required");
string legacy=Code("GUILD_FIXTURE_LEGACY_CODE"),first=Code("GUILD_FIXTURE_FIRST_CODE"),changed=Code("GUILD_FIXTURE_CHANGED_CODE"),wrong=Code("GUILD_FIXTURE_WRONG_CODE");
if(new[]{legacy,first,changed,wrong}.Any(code=>!Regex.IsMatch(code,"^[A-Za-z0-9]{4}$"))||
   new[]{legacy,first,changed,wrong}.Distinct().Count()!=4)throw new InvalidDataException("Dedicated synthetic codes required");
var now=DateTimeOffset.UtcNow;
CharRow Row(string account)=>store.FindCharacter(players[account].Id)!;
foreach(var (account,guild) in new[]{("circle_owner","青云Circle1"),("circle_other","苍月Circle2")}){
    if(!store.GuildDo(Row(account),GuildAction.Create,now,guild).Ok||!store.GuildDo(Row(account),GuildAction.Login,now).Ok)
        throw new InvalidDataException("Source guild fixture rejected");
}
foreach(var account in new[]{"circle_lead","circle_member","circle_peer","circle_invite","circle_rate"}){
    if(!store.JoinGuildInvitation(Row("circle_owner"),Row(account),1,now).Ok||!store.GuildDo(Row(account),GuildAction.Login,now).Ok)
        throw new InvalidDataException("Source membership fixture rejected");
}
for(int i=0;i<10;i++){
    string account=$"circle_cap{i}";
    if(!store.JoinGuildInvitation(Row("circle_other"),Row(account),2,now).Ok||
       !store.GuildDo(Row(account),GuildAction.Login,now).Ok||
       !store.GuildCircleAction(Row(account),$"fixture-cap-{i}","fixture",0,1,$"CapGroup{i}","","",0,false).Ok)
        throw new InvalidDataException("Source capacity fixture rejected");
}
if(!store.GuildCircleAction(Row("circle_lead"),"fixture-legacy-circle","fixture",0,1,"LegacyGroup","",legacy,0,true).Ok)
    throw new InvalidDataException("Source synthetic legacy group fixture rejected");
var initial=Capture();
var cases=new List<object>();
byte[] Request(uint id,uint action,string name="",string description="",string code="",int target=0,bool secret=false){
    var body=new byte[118];BitConverter.GetBytes(id).CopyTo(body,13);body[18]=(byte)(secret?1:0);
    void Fixed(int offset,int size,string text){var bytes=System.Text.Encoding.GetEncoding(54936).GetBytes(text);if(bytes.Length>size)throw new InvalidDataException("Synthetic text width");bytes.CopyTo(body,offset);}
    Fixed(23,30,name);Fixed(53,51,description);Fixed(104,5,code);
    BitConverter.GetBytes((uint)target).CopyTo(body,109);BitConverter.GetBytes(action).CopyTo(body,114);return body;
}
object Views(string account){
    var guild=store.GuildFor(Row(account),now)!;
    var result=new Dictionary<string,object>();
    var online=new[]{"circle_owner","circle_lead","circle_member","circle_peer","circle_invite","circle_rate","circle_other"};
    var onlineIds=online.Select(a=>Row(a).Id).ToHashSet();
    foreach(var name in online){
        var row=Row(name);var view=store.GuildFor(row,now)!;
        if(view.Group.Id!=guild.Group.Id)continue;
        result[name]=new{Rank=GuildExtensionRules.Grade(view.Group,row.Id),Circle=GuildExtensionRules.Group(view.Group,row.Id),
            Info=Packets.GuildInfo(view,99,id=>onlineIds.Contains(id)?((byte)99,(byte)14):null),
            Circles=GuildExtensionPackets.Circles(view,99),Members=GuildExtensionPackets.CircleMembers(view,99)};
    }
    return result;
}
void Change(string label,string account,uint id,uint action,bool success,string name="",string description="",string code="",string? target=null,bool secret=false,bool fault=false,string? receiptOverride=null,string transition=""){
    var body=Request(id,action,name,description,code,target is null?0:Row(target).Id,secret);
    var prior=Capture();string receipt=receiptOverride??"source-circle-"+cases.Count;
    if(fault)Sql("CREATE TRIGGER guild_circle_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated guild circle fault'");
    GuildExtensionResult result;
    try{result=store.GuildCircleAction(Row(account),receipt,Convert.ToHexString(body),id,action,name,description,code,target is null?0:Row(target).Id,secret);}
    finally{if(fault)Sql("DROP TRIGGER guild_circle_fault");}
    if(result.Ok!=success)throw new InvalidDataException("Source circle "+label);
    var after=Capture();
    if(!prior.Accounts.SequenceEqual(after.Accounts)||!prior.Characters.SequenceEqual(after.Characters))throw new InvalidDataException("Source circle changed account/role assets");
    cases.Add(new{Label=label,Account=account,Action=action,Body=body,Success=success,Fault=fault,Transition=transition,Before=prior,After=after,
        Ack=GuildExtensionPackets.Action(action,success?0u:1u),
        Feedback=success?null:System.Text.Encoding.GetEncoding(54936).GetBytes(result.Message),Views=success?Views(account):null});
}
Change("missing own-circle cannot delete","circle_other",99,2,false);
Change("member create public","circle_member",0,1,true,name:"OpenGroup",description:"公开");
Change("already in group","circle_member",0,1,false,name:"Duplicate");
Change("ordinary cannot rename other group","circle_peer",2,4,false,name:"Rejected");
Change("guild owner joins public","circle_owner",2,7,true);
Change("leader transfers","circle_member",2,3,true,target:"circle_owner");
Change("former group leader denied","circle_member",2,4,false,name:"Rejected");
Change("new group leader rename","circle_owner",2,4,true,name:"Renamed");
Change("leader description","circle_owner",2,5,true,description:"说明");
Change("foreign role cannot lead","circle_owner",2,3,false,target:"circle_other");
Change("leader invites actual member","circle_owner",2,9,true,target:"circle_invite");
Change("ordinary cannot remove","circle_invite",2,10,false,target:"circle_member");
Change("leader removes member","circle_owner",2,10,true,target:"circle_invite");
Change("leader with members cannot leave","circle_owner",2,8,false);
Change("member voluntary leave","circle_member",2,8,true);
Change("singleton leader leave deletes","circle_owner",2,8,true);
Change("private create save fault","circle_member",0,1,false,name:"PrivateGroup",code:first,secret:true,fault:true);
Change("private create succeeds","circle_member",0,1,true,name:"PrivateGroup",code:first,secret:true);
Change("wrong synthetic private code","circle_peer",3,7,false,code:wrong);
Change("matching private code","circle_peer",3,7,true,code:first,receiptOverride:"source-replay");
Change("exact join replay","circle_peer",3,7,true,code:first,receiptOverride:"source-replay",transition:"replay");
Change("conflicting join replay","circle_peer",3,7,false,code:wrong,receiptOverride:"source-replay",transition:"replay");
Change("legitimate private code change","circle_member",3,6,true,code:changed,secret:true);
Change("old private code denied","circle_invite",3,7,false,code:first);
Change("changed private code works","circle_invite",3,7,true,code:changed);
Change("leader changes to public","circle_member",3,6,true);
Change("member leaves public","circle_peer",3,8,true);
Change("leader deletes group","circle_member",3,2,true);
Change("legacy wrong code denied","circle_owner",1,7,false,code:wrong);
Change("legacy matching code verified","circle_owner",1,7,true,code:legacy);
Change("legacy leader transfers","circle_lead",1,3,true,target:"circle_owner");
Change("explicit legacy code change","circle_owner",1,6,true,code:first,secret:true);
Change("legacy former leader leaves","circle_lead",1,8,true);
Change("guild owner deletes legacy group","circle_owner",1,2,true);
Change("new private group for limiter","circle_member",0,1,true,name:"RateGroup",code:first,secret:true);
for(int i=0;i<5;i++)Change("bounded wrong code","circle_rate",4,7,false,code:wrong);
Change("legitimate join after recovery","circle_rate",4,7,true,code:first,transition:"rate-recovery");
Change("source ten-group capacity","circle_other",0,1,false,name:"Eleventh");
{
    var prior=Capture();var view=store.GuildFor(Row("circle_member"),now)!;
    cases.Add(new{Label="read-only groups list",Account="circle_member",Action=11u,Body=Request(0,11),Success=true,Fault=false,Transition="list",Before=prior,After=Capture(),
        Ack=GuildExtensionPackets.Action(11),Feedback=(byte[]?)null,Views=Views("circle_member")});
}
Change("unknown action rejected","circle_member",4,99,false);
Change("overlong name denied","circle_owner",0,1,false,name:new string('x',30));
Change("cross-guild target denied","circle_member",4,9,false,target:"circle_other");
File.WriteAllText(output,JsonSerializer.Serialize(new{Initial=initial,Now=now.ToUnixTimeSeconds(),Cases=cases},new JsonSerializerOptions{WriteIndented=true}));
Console.WriteLine("GUILD_CIRCLE_SOURCE_PASS cases="+cases.Count);
record Physical(long Revision,string Globals,string[] Accounts,string[] Characters);
