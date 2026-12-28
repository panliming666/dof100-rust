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
string circleCode=Environment.GetEnvironmentVariable("GUILD_FIXTURE_CIRCLE_CODE")??throw new InvalidDataException("Dedicated synthetic circle code required");
if(args.Length!=1||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=Pin||
    options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=user||!Regex.IsMatch(user,"^audit_[a-f0-9]{16}$")||!Regex.IsMatch(gamePassword,"^[a-f0-9]{48}$")||!Regex.IsMatch(circleCode,"^[a-f0-9]{4}$")||
    string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_guild_readonly_source_[0-9]+$"))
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
foreach(var (account,name) in new[]{("view_owner","ViewOwner"),("view_member","ViewMember"),("view_other","ViewOther"),("view_guest","ViewGuest"),("view_safe","ViewSafe")})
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

var now=DateTimeOffset.UtcNow;long unix=now.ToUnixTimeSeconds();int day=GuildCN.Period(now).Day;
CharRow Row(string account)=>store.FindCharacter(players[account].Id)!;
foreach(var (account,name) in new[]{("view_owner","青云View1"),("view_other","苍月View2"),("view_safe","青云View3")}){
    if(!store.GuildDo(Row(account),GuildAction.Create,now,name).Ok||!store.GuildDo(Row(account),GuildAction.Login,now).Ok)
        throw new InvalidDataException("Source guild setup rejected");
}
if(!store.JoinGuildInvitation(Row("view_owner"),Row("view_member"),1,now).Ok||
    !store.GuildDo(Row("view_member"),GuildAction.Login,now).Ok)
    throw new InvalidDataException("Source member setup rejected");
// This non-default hall contract is existing legitimate source state:
// the isolated owner's already held test gold is actually debited by the
// normal source donation, then the source contract actually charges funds.
// Rust only reads the resulting stored state: no donation or contract route.
var safeBefore=Row("view_safe");int donationAmount=60000;
var donation=store.GuildDo(safeBefore,GuildAction.Donate,now,value:donationAmount);
if(!donation.Ok||CharStore.GetGold(Row("view_safe"))!=CharStore.GetGold(safeBefore)-donationAmount)
    throw new InvalidDataException("Source existing donation precondition rejected");
var donated=store.GuildFor(Row("view_safe"),now)!.Group;
if(donated.Funds!=donationAmount)throw new InvalidDataException("Source funds not conserved");
var beforeContract=Row("view_safe");
var contracted=store.GuildFacilityAction(beforeContract,"fixture-existing-hall-contract","fixture",400001064,2,0);
var contractView=store.GuildFor(Row("view_safe"),now)!;
var contractEnds=GuildExtensionRules.Facility(contractView.Group,400001064).Contract;
if(!contracted.Ok||contractView.Group.Funds!=donated.Funds-3000||Row("view_safe")!=beforeContract||contractEnds<=unix)
    throw new InvalidDataException("Source existing contract precondition rejected");
// Install only pre-existing synthetic read-only ledger rows in the dedicated fixture.
// Do not invoke GuildEnvelopeAction, issue items, claim, debit, credit, or change balances.
var beforeSeed=Capture();
var globals=JsonNode.Parse(beforeSeed.Globals)!.AsObject();
var guilds=globals["Guilds"]!.AsObject();
JsonObject Extension(int id)=>guilds["Groups"]![id.ToString()]!["Extension"]!.AsObject();
GuildEnvelopeTake Take(string account,int amount,long at)=>new(account,Row(account).Name,amount,at);
var first=new List<GuildEnvelope>{
    new(1,490003263,Row("view_owner").Name,5,50000,unix+3600,[Take("view_owner",120,unix),Take("view_member",130,unix)]),
    new(2,490003264,Row("view_member").Name,5,19000,unix-3600,[Take("view_owner",111,unix-3700)]),
    new(3,490003265,Row("view_owner").Name,5,9000,unix-172800,[Take("view_member",112,unix-180000)]),
    new(4,490003266,Row("view_member").Name,5,4000,unix+3600,[
        Take("view_owner",800,unix),Take("view_member",800,unix),Take("view_other",800,unix),Take("view_guest",800,unix),
        new("past_fixture","OldMember",800,unix)])
};
for(uint id=10;id<515;id++)first.Add(new(id,490003266,Row("view_owner").Name,5,4000,unix+7200,[]));
Extension(1)["Envelopes"]=JsonSerializer.SerializeToNode(first);
Extension(1)["NextEnvelope"]=516;
Extension(2)["Envelopes"]=JsonSerializer.SerializeToNode(new[]{new GuildEnvelope(901,490003266,Row("view_other").Name,5,4000,unix+3600,[Take("view_owner",90,unix)])});
Extension(2)["NextEnvelope"]=902;
Extension(1)["Circles"]=JsonSerializer.SerializeToNode(new Dictionary<uint,GuildCircle>{
    [1]=new(1,"OpenGroup","合法本会公开小组","",Row("view_owner").Id,[Row("view_owner").Id]),
    [2]=new(2,"PrivateGroup","仅显示口令状态",circleCode,Row("view_member").Id,[Row("view_member").Id])
});
Extension(1)["NextCircle"]=3;
Extension(2)["Circles"]=JsonSerializer.SerializeToNode(new Dictionary<uint,GuildCircle>{
    [99]=new(99,"OtherGroup","他会小组",circleCode,Row("view_other").Id,[Row("view_other").Id])
});
Extension(2)["NextCircle"]=100;
// Negative-only pending craft records, using known source structures and
// explicitly not invoking crafting, completion, reward planning or delivery.
// Group1's due personal craft belongs to its owner; group2 has a global due
// craft. They must never be acknowledged as a completed hall read.
var personal=GuildBenefits.All[2001];var common=GuildBenefits.All[1004];
if(!personal.Craft||personal.Common||!common.Craft||!common.Common)
    throw new InvalidDataException("Unexpected source negative craft fixture");
Extension(1)["Benefits"]=JsonSerializer.SerializeToNode(new[]{new GuildBenefit(personal.Id,Row("view_owner").Id,unix-1,personal.Value,true)});
Extension(2)["Benefits"]=JsonSerializer.SerializeToNode(new[]{new GuildBenefit(common.Id,0,unix-1,common.Value,true)});
guilds["EnvelopeAccounts"]=JsonSerializer.SerializeToNode(new Dictionary<string,GuildAccountDay>{
    ["view_owner"]=new(day,1234,1),["view_member"]=new(day,5678,4),["view_other"]=new(day-1,111,5)
});
using(var conn=new MySqlConnection(connection)){
    conn.Open();using var cmd=new MySqlCommand("UPDATE cn100_world SET revision=revision+1, globals_json=@globals WHERE singleton=1",conn);
    cmd.Parameters.AddWithValue("@globals",globals.ToJsonString());if(cmd.ExecuteNonQuery()!=1)throw new InvalidDataException("Source fixture seeding rejected");
}
store=new CharStore(cfg,log,root);
var initial=Capture();
if(!beforeSeed.Accounts.SequenceEqual(initial.Accounts)||!beforeSeed.Characters.SequenceEqual(initial.Characters))
    throw new InvalidDataException("Source read-only fixture changed balances or roles");
object Panel(string account){
    var row=Row(account);var view=store.GuildFor(row,now)!;
    return new{
        Circles=new uint[]{1,2,99,123}.Select(id=>new{Id=id,Body=GuildExtensionPackets.CircleInfo(view,id,99)}).ToArray(),
        Envelopes=GuildExtensionPackets.Envelopes(view,unix,store.GuildTakenToday(account),store.GuildEnvelopeSpent(account)),
        History=new uint[]{1,2,3,4,901,9999}.Select(id=>new{Id=id,Body=GuildExtensionPackets.EnvelopeHistory(view.Group.Extension.Envelopes.FirstOrDefault(e=>e.Id==id))}).ToArray()
    };
}
var panels=new Dictionary<string,object>{{"view_owner",Panel("view_owner")},{"view_member",Panel("view_member")},{"view_other",Panel("view_other")}};
// Pure source hall projection on the safe branch only. The actual source
// dispatch would complete due crafts; those negative cases are deliberately
// not executed and are marked forbidden for the Rust read-only route.
object Hall(string account,long at){
    var row=Row(account);var view=store.GuildFor(row,DateTimeOffset.FromUnixTimeSeconds(at));
    if(view==null||view.Group.Extension.Benefits.Any(b=>b.Craft&&b.Ends<=at&&(b.Character==0||b.Character==row.Id)))
        return new{Ready=false};
    var trainer=view.Group.Extension.Trainer.GetValueOrDefault(row.Id,new byte[16]);
    if(GuildExtensionRules.Facility(view.Group,400001064).Contract<=at)
        trainer=trainer.Select(b=>b==3?(byte)2:b).ToArray();
    return new{Ready=true,Packets=new[]{
        new{Opcode=(ushort)283,Body=GuildExtensionPackets.Actor(view)},
        new{Opcode=(ushort)1819,Body=GuildExtensionPackets.Facilities(view.Group)},
        new{Opcode=(ushort)1821,Body=GuildExtensionPackets.Benefits(view.Group,view.Character,at)},
        new{Opcode=(ushort)1822,Body=trainer},
        new{Opcode=(ushort)1912,Body=GuildExtensionPackets.Circles(view,99)},
        new{Opcode=(ushort)1914,Body=GuildExtensionPackets.CircleMembers(view,99)}
    }};
}
var halls=new Dictionary<string,object>();
foreach(string account in new[]{"view_owner","view_member","view_other","view_guest","view_safe"})
    halls[account]=Hall(account,unix);
var expiredAt=contractEnds+1;
var expiredHall=Hall("view_safe",expiredAt);
var after=Capture();
if(initial.Revision!=after.Revision||initial.Globals!=after.Globals||!initial.Accounts.SequenceEqual(after.Accounts)||!initial.Characters.SequenceEqual(after.Characters))
    throw new InvalidDataException("Source query modified persistence");
File.WriteAllText(output,JsonSerializer.Serialize(new{Initial=initial,Now=unix,Panels=panels,Halls=halls,ExpiredAt=expiredAt,ExpiredHall=expiredHall},new JsonSerializerOptions{WriteIndented=true}));
Console.WriteLine("GUILD_READONLY_SOURCE_PASS panels=3 capped=500 read-only=true hall_views=6");
record Physical(long Revision,string Globals,string[] Accounts,string[] Characters);
