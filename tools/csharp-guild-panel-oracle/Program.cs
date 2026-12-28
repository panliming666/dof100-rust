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
    string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_guild_panel_source_[0-9]+$"))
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

var rows=new List<CharRow>();
CharRow Create(string account,string name,int slot,int job=0,byte growth=0){
    var row=store.CreateCharacter(account,name,job,slot,growth)??throw new InvalidDataException("Source role creation rejected");
    var state=JsonNode.Parse(row.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();
    state["gold"]=500000;state["level"]=20+slot;state["exp"]=CharStore.TotalExpForLevel(20+slot);
    state["created"]=DateTimeOffset.UtcNow.AddDays(-40).ToUnixTimeSeconds();
    row=(CharRow?)commit.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString(),20+slot])??
        throw new InvalidDataException("Source role state rejected");
    return row;
}
void Account(string account){
    if(!store.CreateAccount(account,gamePassword))throw new InvalidDataException("Source account creation rejected");
}
foreach(var account in new[]{"panel_owner","panel_member","panel_other","panel_guest","panel_bulk0","panel_bulk1","panel_bulk2","panel_bulk3"})Account(account);
var owner=Create("panel_owner","PanelOwner",0);
var member=Create("panel_member","PanelMember",0,1,0);
rows.Add(member);var alt=Create("panel_owner","PanelAlt",1);rows.Add(alt);
for(int i=0;i<4;i++)for(int j=0;j<16;j++)rows.Add(Create("panel_bulk"+i,"Panel"+i+j.ToString("00"),j,0,0));
var other=Create("panel_other","PanelOther",0);var guest=Create("panel_guest","PanelGuest",0);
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
CharRow Current(CharRow row)=>store.FindCharacter(row.Id)!;
foreach(var (row,name) in new[]{(owner,"青云Panel1"),(other,"苍月Panel2")}){
    if(!store.GuildDo(Current(row),GuildAction.Create,now,name).Ok||!store.GuildDo(Current(row),GuildAction.Login,now).Ok)
        throw new InvalidDataException("Source guild setup rejected");
}
foreach(var row in rows){
    bool joined=row.AccountId==owner.AccountId?store.GuildDo(Current(row),GuildAction.Join,now,"青云Panel1").Ok:store.JoinGuildInvitation(Current(owner),Current(row),1,now).Ok;
    if(!joined||!store.GuildDo(Current(row),GuildAction.Login,now).Ok)
        throw new InvalidDataException("Source guild member setup rejected");
}
if(!store.GuildGrade(Current(owner),"source-panel-grade","fixture",2,null,null,member.Id).Ok)
    throw new InvalidDataException("Source grade setup rejected");
if(!store.GuildDo(Current(member),GuildAction.Memo,now,"测试留言").Ok||
   !store.GuildDo(Current(owner),GuildAction.Announce,now,"欢迎成员").Ok)
    throw new InvalidDataException("Source management setup rejected");
var initial=Capture();
object Panel(CharRow row,bool memberOnline){
    var view=store.GuildFor(Current(row),now)!;
    (byte Group,byte Channel)? Presence(int id)=>id==owner.Id||memberOnline&&id==member.Id?((byte)99,(byte)14):null;
    return new{
        Info=Packets.GuildInfo(view,99,Presence),
        Pages=Packets.GuildMemberPages(view,0xa1b2c3d4,99,Presence).Select(p=>new{p.Opcode,p.Body}).ToArray(),
        Legacy=new ushort[]{67,139,141,1447,1448}.Select(op=>new{Opcode=op,Body=op is 1447 or 1448?Packets.GuildGrades(view,row.Id,99,op,Presence):Packets.GuildMembers(view,row.Id,99,op,Presence)}).ToArray()
    };
}
var online=Panel(owner,true);var memberPanel=Panel(member,true);var offline=Panel(owner,false);
// Exercise the actual source Status action (read-only) and exact source
// GuildChatAsync member text using only synthetic current guild records.
byte[] Text(string value)=>System.Text.Encoding.GetEncoding(54936).GetBytes(value);
object ChatView(CharRow row,bool altOnline=false){
    var current=Current(row);var view=store.GuildFor(current,now);
    var status=store.GuildDo(current,GuildAction.Status,now);
    if(status.Ok!=(view!=null))throw new InvalidDataException("Source status authorization mismatch");
    (byte Group,byte Channel)? Presence(int id)=>id==member.Id||id==other.Id||(!altOnline&&id==owner.Id)||(altOnline&&id==alt.Id)?((byte)99,(byte)14):null;
    var lines=view==null?new[]{"请先加入公会。"}:view.Members.Select(m=>$"{(m.Row.Id==view.Group.Leader?"会长":"会员")} {m.Row.Name}，{m.Row.Level} 级，本周贡献 {m.Member.Points}。{m.Member.Memo}").ToArray();
    return new{Status=Text(status.Message),Members=lines.Select(Text).ToArray(),
        Info=view==null?null:Packets.GuildInfo(view,99,Presence)};
}
var chatViews=new Dictionary<string,object>{{"Owner",ChatView(owner)},{"Member",ChatView(member)},{"Other",ChatView(other)},{"Guest",ChatView(guest)},{"Alt",ChatView(alt,true)}};
var after=Capture();
if(initial.Revision!=after.Revision||initial.Globals!=after.Globals||!initial.Accounts.SequenceEqual(after.Accounts)||!initial.Characters.SequenceEqual(after.Characters))throw new InvalidDataException("Panel modified source persistence");
File.WriteAllText(output,JsonSerializer.Serialize(new{Initial=initial,Now=now.ToUnixTimeSeconds(),Guild=1,Other=2,Online=online,Member=memberPanel,Offline=offline,ChatViews=chatViews},new JsonSerializerOptions{WriteIndented=true}));
Console.WriteLine("GUILD_PANEL_SOURCE_PASS members="+(rows.Count+1)+" pages=2 chat_views="+chatViews.Count);
record Physical(long Revision,string Globals,string[] Accounts,string[] Characters);
