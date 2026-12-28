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
    string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_party_chat_source_[0-9]+$"))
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
foreach(var (account,name) in new[]{("chat_origin","ChatOrigin"),("chat_near","ChatNear"),("chat_block","ChatBlock"),("chat_room","ChatRoom"),("chat_muted","ChatMuted")})
{
    if(!store.CreateAccount(account,gamePassword))throw new InvalidDataException("Source account creation rejected");
    var row=store.CreateCharacter(account,name,0,0,0)??throw new InvalidDataException("Source role creation rejected");
    var state=JsonNode.Parse(row.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();
    state["gold"]=500000;state["level"]=20;state["exp"]=CharStore.TotalExpForLevel(20);
    state["created"]=DateTimeOffset.UtcNow.AddDays(-40).ToUnixTimeSeconds();
    row=(CharRow?)commit.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString(),20])??
        throw new InvalidDataException("Source role state rejected");
    store.SetAdventureGroup(account,"chatteam"+players.Count);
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

var now=DateTimeOffset.UtcNow;
CharRow Row(string account)=>store.FindCharacter(players[account].Id)!;
if(store.UpdateBlockList(Row("chat_block"),118,Row("chat_origin").Name,99,"","",out _)==null)
    throw new InvalidDataException("Source block fixture rejected");
var beforeSeed=Capture();
var globals=JsonNode.Parse(beforeSeed.Globals)!.AsObject();
globals["SocialAccounts"]!["chat_muted"]=new JsonObject{
    ["Blocks"]=new JsonArray(),["Standing"]=new JsonObject{[Row("chat_muted").Id.ToString()]=300}
};
using(var sql=new MySqlConnection(connection)){
    sql.Open();using var cmd=new MySqlCommand("UPDATE cn100_world SET revision=revision+1,globals_json=@globals WHERE singleton=1",sql);
    cmd.Parameters.AddWithValue("@globals",globals.ToJsonString());
    if(cmd.ExecuteNonQuery()!=1)throw new InvalidDataException("Source synthetic standing fixture rejected");
}
store=new CharStore(cfg,log,root);
if(store.SpeechStanding(Row("chat_muted"))!=300||!store.BlocksSpeaker(Row("chat_block"),Row("chat_origin")))
    throw new InvalidDataException("Source authority fixture mismatch");
var initial=Capture();
var server=new GameServer(cfg,store,log,new AuthPending());
var register=typeof(GameServer).GetMethod("RegisterOnline",Hidden)!;
var dispatch=typeof(GameServer).GetMethod("DispatchCoreAsync",Hidden)!;
var wires=new Dictionary<string,MemoryStream>();
var sessions=new Dictionary<string,GameSession>();
foreach(var account in players.Keys){
    var wire=new MemoryStream();wires[account]=wire;
    var session=new GameSession{Authed=true,Account=account,Selected=Row(account),Roster=store.ListCharacters(account),
        Phase="Town",Town=38,Area=0,Stream=wire,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
    sessions[account]=session;register.Invoke(server,[session]);
}

var parties=(PartyHub)typeof(GameServer).GetField("_parties",Hidden)!.GetValue(server)!;
void JoinParty(){
    var leader=sessions["chat_origin"];
    leader.PartyId=parties.Join(0,leader.Account!,(uint)leader.Selected!.Id).PartyId;
    parties.SetCapacity(leader.PartyId,4);
    foreach(var account in new[]{"chat_near","chat_block","chat_room"}){
        var member=sessions[account];
        member.PartyId=parties.Join(leader.PartyId,member.Account!,(uint)member.Selected!.Id).PartyId;
    }
}
void LeaveParty(string account){
    var session=sessions[account];
    parties.Leave(session.PartyId,session.Account!);
    session.PartyId=0;
}
byte[] Request(byte mode,string text,bool forged=false){
    var data=System.Text.Encoding.GetEncoding(54936).GetBytes(text);
    return [mode,..(forged?new byte[]{99,0xff,0xff,0x44,0x55,0x66}:new byte[6]),..BitConverter.GetBytes(data.Length),..data];
}
var cases=new List<object>();
async Task Case(string label,string account,byte[] body,bool rate=false,string transition=""){
    if(transition=="join")JoinParty();
    if(transition=="room-private")sessions["chat_room"].Area=1;
    if(transition=="room-leave")LeaveParty("chat_room");
    if(transition=="leader-leave")LeaveParty("chat_origin");
    if(transition=="block-reentry")LeaveParty("chat_block");
    if(transition=="roster"){sessions[account].Phase="CharacterList";sessions[account].Selected=null;}
    foreach(var wire in wires.Values){wire.SetLength(0);wire.Position=0;}
    var session=sessions[account];
    session.LastChatTick=rate?Environment.TickCount64:0;
    await(Task)dispatch.Invoke(server,[wires[account],session,"source-party-chat",(ushort)17,body,null,null])!;
    var expected=new Dictionary<string,object>();
    foreach(var (owner,wire) in wires){
        wire.Position=0;var rows=new List<object>();
        while(wire.Position<wire.Length){
            var frame=await Wire.ReadServerFrameAsync(wire,CancellationToken.None);
            ushort opcode=BitConverter.ToUInt16(frame,1);
            if(frame[0]==0&&(opcode==12||opcode==488))rows.Add(new{Opcode=opcode,Body=frame[16..]});
        }
        expected[owner]=rows;
    }
    cases.Add(new{Label=label,Account=account,Body=body,Rate=rate,Reserved=false,Transition=transition,Expected=expected});
}
await Case("party solo self","chat_origin",Request(2,"没有队伍"));
await Case("authorized party recipients","chat_origin",Request(2,"队伍初建"),transition:"join");
await Case("private room public check","chat_room",Request(3,"单人房间"),transition:"room-private");
await Case("party across private room","chat_origin",Request(2,"队伍跨区域"));
await Case("server party ignores forged header","chat_near",Request(2,"真实队员",forged:true));
await Case("left party no delivery","chat_origin",Request(2,"已退出不发送"),transition:"room-leave");
await Case("former member solo","chat_room",Request(2,"退队后"));
await Case("leader left solo","chat_origin",Request(2,"队长离队"),transition:"leader-leave");
await Case("new leader existing member","chat_near",Request(2,"新队伍关系"));
await Case("reentry removed stale member","chat_near",Request(2,"重新登录无旧队伍"),transition:"block-reentry");
await Case("reentered member solo","chat_block",Request(2,"个人回显"));
await Case("muted party","chat_muted",Request(2,"限制发言"));
await Case("malformed party","chat_origin",[2,0,0,0,0,0,0,1,0,0,0,0xff]);
await Case("public before shared rate","chat_origin",Request(0,"公开先发"));
await Case("party immediate rate","chat_origin",Request(2,"同一限速"),rate:true);
await Case("party recovered","chat_origin",Request(2,"恢复发言"));
await Case("roster no current member","chat_origin",Request(2,"没有角色"),transition:"roster");
var after=Capture();
if(initial.Revision!=after.Revision||initial.Globals!=after.Globals||!initial.Accounts.SequenceEqual(after.Accounts)||!initial.Characters.SequenceEqual(after.Characters))
    throw new InvalidDataException("Source party chat modified persistent state");
File.WriteAllText(output,JsonSerializer.Serialize(new{Initial=initial,Now=now.ToUnixTimeSeconds(),Cases=cases},new JsonSerializerOptions{WriteIndented=true}));
Console.WriteLine("PARTY_CHAT_SOURCE_PASS cases="+cases.Count);
record Physical(long Revision,string Globals,string[] Accounts,string[] Characters);
