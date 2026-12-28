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
    string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_party_source_[0-9]+$"))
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
var sessions=new List<GameSession>();
for(int player=0;player<5;player++)
{
    string account=$"party_player{player}",name=$"PartyRole{player}";
    if(!store.CreateAccount(account,(Environment.GetEnvironmentVariable("GAME_FIXTURE_PASSWORD")??throw new InvalidDataException("Fixture credential missing"))))throw new InvalidDataException("Source account creation rejected");
    var row=store.CreateCharacter(account,name,0,0,0)??throw new InvalidDataException("Source role creation rejected");
    var state=JsonNode.Parse(row.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();
    state["gold"]=12345;state["level"]=20;state["exp"]=CharStore.TotalExpForLevel(20);
    state["created"]=DateTimeOffset.UtcNow.AddDays(-40).ToUnixTimeSeconds();
    row=(CharRow?)commit.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString(),20])??
        throw new InvalidDataException("Source role state rejected");
    store.SetAdventureGroup(account,$"partyteam{player}");
    sessions.Add(new GameSession{Account=account,Selected=row,Phase="Town",Town=38,Area=0,X=622,Y=196});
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
var initial=Capture();
var server=new GameServer(cfg,store,log);
var parties=(PartyHub)typeof(GameServer).GetField("_parties",Hidden)!.GetValue(server)!;
var info=typeof(GameServer).GetMethod("NativePartyInfo",Hidden)!;
var removal=typeof(GameServer).GetMethod("NativePartyRemoval",Hidden)!;
byte[] View(int i)=>(byte[])info.Invoke(server,[sessions[i],false])!;
void Join(int leader,int applicant){
    var head=sessions[leader];var member=sessions[applicant];
    head.PartyId=parties.Join(head.PartyId,head.Account!,(uint)head.Selected!.Id).PartyId;
    member.PartyId=parties.Join(head.PartyId,member.Account!,(uint)member.Selected!.Id).PartyId;
}
byte[] Leave(int i){
    var member=sessions[i];uint old=member.PartyId;
    parties.Leave(old,member.Account!);member.PartyId=0;
    return (byte[])removal.Invoke(server,[member,old])!;
}
byte[] Realtime(int i){var s=sessions[i];return Packets.PartyRealtime(s.PartyId,parties.Members(s.PartyId).Select(m=>(m.Item2,s.X,s.Y)).ToList());}
var menus=new Dictionary<string,byte[]>();var menuRefresh=new Dictionary<string,byte[]>();
// Pinned HandlePlayerMenuAsync lawful response projection: actual source
// PartyHub IDs; same-party local refresh uses the real NativePartyInfo.
void Menu(string label,int from,int target){
    var s=sessions[from];var t=sessions[target];
    var reply=new List<byte>();Wire.PutU16(reply,(ushort)t.Selected!.Id);reply.Add(15);
    Wire.PutU32(reply,0);Wire.PutU16(reply,t.PartyId==0?ushort.MaxValue:(ushort)t.PartyId);
    menus[label]=reply.ToArray();
    if(s.PartyId!=0&&s.PartyId==t.PartyId)menuRefresh[label]=(byte[])info.Invoke(server,[s,true])!;
}
var realtime=new Dictionary<string,byte[]>();
void R(string label,int i)=>realtime[label]=Realtime(i);
var solo=View(0);R("Solo",0);Menu("SoloTarget",0,4);
sessions[0].PartyId=parties.Join(0,sessions[0].Account!,(uint)sessions[0].Selected!.Id).PartyId;
parties.SetCapacity(sessions[0].PartyId,4);
var created=View(0);R("Created",0);
Join(0,1);var pair=View(0);R("Pair",0);Menu("PairTarget",0,1);sessions[1].X=625;sessions[1].Y=200;R("PairMoved",1);
Join(0,2);var trio=View(0);
Join(0,3);var full=View(0);R("Full",0);Menu("PublicOther",4,0);
sessions[4].PartyId=parties.Join(0,sessions[4].Account!,(uint)sessions[4].Selected!.Id).PartyId;
parties.SetCapacity(sessions[4].PartyId,4);R("Other",4);R("FullAgainstOther",0);Menu("OtherParty",4,0);_=Leave(4);
var removedLeader=Leave(0);var promoted=View(1);R("AfterLeave",0);R("Promoted",1);
var removedPeer=Leave(3);var remaining=View(1);
_=Leave(2);var last=View(1);R("Last",1);R("Retired",2);Menu("Reentered",1,2);
var removedLast=Leave(1);
Join(4,0);var newPair=View(4);R("NewPair",4);Menu("CrossTownTarget",0,4);
File.WriteAllText(output,JsonSerializer.Serialize(new{Initial=initial,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),
    IDs=sessions.Select(s=>s.Selected!.Id).ToArray(),Solo=solo,Created=created,Pair=pair,Trio=trio,Full=full,
    RemovedLeader=removedLeader,Promoted=promoted,RemovedPeer=removedPeer,Remaining=remaining,
    Last=last,RemovedLast=removedLast,NewPair=newPair,Realtime=realtime,Menus=menus,MenuRefresh=menuRefresh},new JsonSerializerOptions{WriteIndented=true}));
Console.WriteLine("ORDINARY_PARTY_SOURCE_PASS views=12 realtime="+realtime.Count+" menus="+menus.Count);
record Physical(long Revision,string Globals,string[] Accounts,string[] Characters);
