using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

// Historical F057 remains exactly pinned. The separate first-contract
// regression opts into the complete current fd72 source.
string? mode=Environment.GetEnvironmentVariable("GUILD_FACILITY_SOURCE_MODE");
bool facilityMode=mode=="fd72";
bool hallMode=Environment.GetEnvironmentVariable("GUILD_HALL_SOURCE_MODE")=="1";
if(hallMode&&(!facilityMode||Environment.GetEnvironmentVariable("GUILD_CRYSTAL_SOURCE_MODE")!=null))throw new InvalidDataException("Hall proof requires original first-contract mode only");
if(mode!=null&&!facilityMode)throw new InvalidDataException("Unknown guild facility source mode");
string Pin=facilityMode?"fd72e69992bcdf9cf46257469944832420df8a28":"68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
string RustPin=facilityMode?Environment.GetEnvironmentVariable("RUST_COMMIT")??"":"";
string fixturePassword=facilityMode?Environment.GetEnvironmentVariable("GUILD_FACILITY_TEST_GAME_PASSWORD")??"":"social-test-only";
if(facilityMode&&(!Regex.IsMatch(RustPin,"^[a-f0-9]{40}$")||!Regex.IsMatch(fixturePassword,"^[a-f0-9]{48}$")))throw new InvalidDataException("Dedicated facility fixture identity required");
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
    if(!store.CreateAccount(account,fixturePassword))throw new InvalidDataException("Source account creation rejected");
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
if(facilityMode)
{
    // Both real source transactions run on the ordinary founder just
    // created above. No guild balance, facility or permission is seeded.
    var facilityCases=new List<object>();
    CharRow Role(string account)=>store.FindCharacter(players[account].Id)!;
    object[] ViewPackets(CharRow row,GuildView view,bool donation,long at)
    {
        var list=new List<object>();
        if(donation)list.Add(new{Opcode=14,Body=Packets.GoldWallet14((uint)CharStore.GetGold(row))});
        else list.Add(new{Opcode=127,Body=new byte[]{GuildExtensionRules.Grade(view.Group,row.Id)}});
        list.AddRange(new object[]{
            new{Opcode=70,Body=Packets.GuildInfo(view,99,id=>id==row.Id?((byte)99,(byte)14):null)},
            new{Opcode=283,Body=GuildExtensionPackets.Actor(view)},
            new{Opcode=1819,Body=GuildExtensionPackets.Facilities(view.Group)},
            new{Opcode=1821,Body=GuildExtensionPackets.Benefits(view.Group,row.Id,at)},
            new{Opcode=1822,Body=new byte[16]},
            new{Opcode=1912,Body=GuildExtensionPackets.Circles(view,99)},
            new{Opcode=1914,Body=GuildExtensionPackets.CircleMembers(view,99)}
        });
        return list.ToArray();
    }
    byte[] Body(bool padded=false)
    {
        var body=new byte[padded?26:25];
        BitConverter.GetBytes(2u).CopyTo(body,13);
        BitConverter.GetBytes(400001064u).CopyTo(body,17);
        return body;
    }
    void Donation(string label,int amount,bool success,bool fault=false)
    {
        var at=DateTimeOffset.UtcNow;
        var prior=Capture();
        var row=Role("guild_owner");
        if(fault)Sql("CREATE TRIGGER guild_facility_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated donation fault'");
        GuildReply result;
        try{result=store.GuildDo(row,GuildAction.Donate,at,amount.ToString(),amount);}
        finally{if(fault)Sql("DROP TRIGGER guild_facility_fault");}
        if(result.Ok!=success)throw new InvalidDataException("Source donation result");
        var after=Capture();
        var current=Role("guild_owner");
        var view=store.GuildFor(current,now)!;
        if(success&&(CharStore.GetGold(current)!=CharStore.GetGold(row)-amount||view.Group.Funds!=60000))
            throw new InvalidDataException("Source actual donation conservation");
        if(!success&&(prior.Revision!=after.Revision||prior.Globals!=after.Globals||!prior.Characters.SequenceEqual(after.Characters)))
            throw new InvalidDataException("Source donation rejection changed persistence");
        facilityCases.Add(new{Label=label,Account="guild_owner",Opcode=17,Amount=amount,Success=success,Fault=fault,Before=prior,After=after,Now=at.ToUnixTimeSeconds(),Gold=CharStore.GetGold(current),MessageBytes=System.Text.Encoding.GetEncoding(54936).GetBytes(result.Message),Packets=success?ViewPackets(current,view,true,at.ToUnixTimeSeconds()):Array.Empty<object>()});
    }
    void Contract(string label,string account,string receipt,bool success,bool fault=false,bool replay=false,bool changed=false)
    {
        var prior=Capture();
        var row=Role(account);
        var body=Body(changed);
        if(fault)Sql("CREATE TRIGGER guild_facility_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated contract fault'");
        GuildExtensionResult result;
        try{result=store.GuildFacilityAction(row,receipt,Convert.ToHexString(body),400001064,2,0);}
        finally{if(fault)Sql("DROP TRIGGER guild_facility_fault");}
        if(result.Ok!=success||result.Replayed!=replay)throw new InvalidDataException("Source contract result");
        var after=Capture();var current=Role(account);
        var view=store.GuildFor(current,DateTimeOffset.UtcNow)!;
        long at=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        if(success)
        {
            if(view.Group.Funds!=57000||CharStore.GetGold(current)!=140000||current!=row)
                throw new InvalidDataException("Source actual contract conservation");
            if(!replay)at=GuildExtensionRules.Facility(view.Group,400001064).Contract-86400;
        }
        if((!success||replay)&&(prior.Revision!=after.Revision||prior.Globals!=after.Globals||!prior.Characters.SequenceEqual(after.Characters)))
            throw new InvalidDataException("Source contract rejection/replay changed persistence");
        facilityCases.Add(new{Label=label,Account=account,Opcode=1762,Body=body,Receipt=receipt,Success=success,Fault=fault,Replay=replay,Changed=changed,Before=prior,After=after,Now=at,Gold=CharStore.GetGold(current),Ack=GuildExtensionPackets.Action(2,result.Ok?0u:14u),MessageBytes=success?null:System.Text.Encoding.GetEncoding(54936).GetBytes(result.Message),Packets=success?ViewPackets(current,view,false,at):Array.Empty<object>(),Applications=success?GuildApplicationPackets.Applications(store.GuildApplications(current)!):null,GuildId=view.Group.Id});
    }
    Contract("unfunded", "guild_owner","unfunded",false);
    Donation("invalid donation",0,false);
    Donation("donation rollback",60000,false,true);
    Donation("actual donation",60000,true);
    Contract("other guild unfunded","guild_peer","other",false);
    Contract("contract rollback","guild_owner","fault",false,true);
    Contract("actual contract","guild_owner","own-contract",true);
    Contract("contract replay","guild_owner","own-contract",true,replay:true);
    Contract("contract changed replay","guild_owner","own-contract",false,changed:true);
    if(Environment.GetEnvironmentVariable("GUILD_CRYSTAL_SOURCE_MODE")=="1")
    {
        void Work(string label,string account,string receipt,uint action,bool success,bool fault=false,bool replay=false,bool changed=false)
        {
            var prior=Capture();var row=Role(account);var body=new byte[changed?26:25];
            BitConverter.GetBytes(action).CopyTo(body,13);BitConverter.GetBytes(400001060u).CopyTo(body,17);BitConverter.GetBytes(1004u).CopyTo(body,21);
            if(fault)Sql("CREATE TRIGGER guild_facility_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated crystal work fault'");
            GuildExtensionResult result;
            try{result=store.GuildBenefitAction(row,receipt,Convert.ToHexString(body),action,400001060,1004);}
            finally{if(fault)Sql("DROP TRIGGER guild_facility_fault");}
            if(result.Ok!=success||result.Replayed!=replay)throw new InvalidDataException("Source crystal work result");
            var after=Capture();var current=Role(account);var view=store.GuildFor(current,DateTimeOffset.UtcNow)!;
            long at=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            if(success){
                if(view.Group.Funds!=47000||view.Group.Crystals!=0||CharStore.GetGold(current)!=140000||current!=row)throw new InvalidDataException("Source crystal work conservation");
                if(action==4){var work=view.Group.Extension.Benefits.Single();if(work.Id!=1004||work.Character!=0||!work.Craft||work.Value!=1)throw new InvalidDataException("Source crystal work record");if(!replay)at=work.Ends-86400;}
                else if(view.Group.Extension.Benefits.Count!=0)throw new InvalidDataException("Source crystal work cancellation");
            }
            if((!success||replay)&&(prior.Revision!=after.Revision||prior.Globals!=after.Globals||!prior.Characters.SequenceEqual(after.Characters)))throw new InvalidDataException("Source crystal work rejection changed persistence");
            facilityCases.Add(new{Label=label,Account=account,Opcode=1762,Body=body,Receipt=receipt,Success=success,Fault=fault,Replay=replay,Changed=changed,Before=prior,After=after,Now=at,Gold=CharStore.GetGold(current),Ack=GuildExtensionPackets.Action(action,result.Ok?0u:14u),MessageBytes=success?null:System.Text.Encoding.GetEncoding(54936).GetBytes(result.Message),Packets=success?ViewPackets(current,view,false,at):Array.Empty<object>(),Applications=success?GuildApplicationPackets.Applications(store.GuildApplications(current)!):null,GuildId=view.Group.Id});
        }
        Work("crystal cancel missing","guild_owner","missing",5,false);
        Work("crystal start rollback","guild_owner","work-fault",4,false,true);
        Work("crystal starts","guild_owner","own-work",4,true);
        Work("crystal start repeat","guild_owner","duplicate-work",4,false);
        Work("crystal start replay","guild_owner","own-work",4,true,replay:true);
        Work("crystal start changed replay","guild_owner","own-work",4,false,changed:true);
        Work("crystal cancel rollback","guild_owner","cancel-fault",5,false,true);
        Work("crystal cancels","guild_owner","own-cancel",5,true);
        Work("crystal cancel replay","guild_owner","own-cancel",5,true,replay:true);
        Work("crystal cancel repeat","guild_owner","duplicate-cancel",5,false);
    }
    if(hallMode)
    {
        var hall=await GuildHallEvidence.Read(cfg,store,log,connection,Role("guild_owner"),fixturePassword);
        File.WriteAllText(output,JsonSerializer.Serialize(new{SourceCommit=Pin,RustCommit=RustPin,Initial=initial,Now=now.ToUnixTimeSeconds(),Cases=cases,FacilityCases=facilityCases,Hall=hall},new JsonSerializerOptions{WriteIndented=true}));
        Console.WriteLine("CSHARP_GUILD_HALL_PASS actual-owner=true C1418=true precheck=2 C36=2 hall=8/0 safe-return=true no-promotion=true no-write=true");
    }
    else File.WriteAllText(output,JsonSerializer.Serialize(new{SourceCommit=Pin,RustCommit=RustPin,Initial=initial,Now=now.ToUnixTimeSeconds(),Cases=cases,FacilityCases=facilityCases},new JsonSerializerOptions{WriteIndented=true}));
    Console.WriteLine("GUILD_FIRST_CONTRACT_SOURCE_PASS cases="+facilityCases.Count);
}
else File.WriteAllText(output,JsonSerializer.Serialize(new{Initial=initial,Now=now.ToUnixTimeSeconds(),Cases=cases},
    new JsonSerializerOptions{WriteIndented=true}));
Console.WriteLine("GUILD_CREATE_SOURCE_PASS cases="+cases.Count);
record Physical(long Revision,string Globals,string[] Accounts,string[] Characters);
