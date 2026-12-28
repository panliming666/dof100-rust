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
    string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_guild_chat_source_[0-9]+$"))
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
foreach(var (account,name) in new[]{("speech_owner","SpeechOwner"),("speech_peer","SpeechPeer"),("speech_block","SpeechBlock"),("speech_other","SpeechOther"),("speech_guest","SpeechGuest"),("speech_muted","SpeechMuted")})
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


void Sql(string statement){using var conn=new MySqlConnection(connection);conn.Open();using var cmd=new MySqlCommand(statement,conn);cmd.ExecuteNonQuery();}
var now=DateTimeOffset.UtcNow;
CharRow Row(string account)=>store.FindCharacter(players[account].Id)!;
foreach(var (account,guild) in new[]{("speech_owner","青云Speech1"),("speech_other","苍月Speech2")}){
    if(!store.GuildDo(Row(account),GuildAction.Create,now,guild).Ok||!store.GuildDo(Row(account),GuildAction.Login,now).Ok)
        throw new InvalidDataException("Source guild fixture rejected");
}
foreach(var account in new[]{"speech_peer","speech_block","speech_muted"}){
    if(!store.JoinGuildInvitation(Row("speech_owner"),Row(account),1,now).Ok||!store.GuildDo(Row(account),GuildAction.Login,now).Ok)
        throw new InvalidDataException("Source membership fixture rejected");
}
if(store.UpdateBlockList(Row("speech_block"),118,Row("speech_owner").Name,99,"","",out _)==null)
    throw new InvalidDataException("Source block fixture rejected");
var beforeSeed=Capture();var globals=JsonNode.Parse(beforeSeed.Globals)!.AsObject();
globals["SocialAccounts"]!["speech_muted"]=new JsonObject{["Blocks"]=new JsonArray(),["Standing"]=new JsonObject{[Row("speech_muted").Id.ToString()]=300}};
using(var sql=new MySqlConnection(connection)){
    sql.Open();using var cmd=new MySqlCommand("UPDATE cn100_world SET revision=revision+1,globals_json=@globals WHERE singleton=1",sql);
    cmd.Parameters.AddWithValue("@globals",globals.ToJsonString());if(cmd.ExecuteNonQuery()!=1)throw new InvalidDataException("Source synthetic standing fixture rejected");
}
store=new CharStore(cfg,log,root);
var initial=Capture();
var server=new GameServer(cfg,store,log,new AuthPending());
var register=typeof(GameServer).GetMethod("RegisterOnline",Hidden)!;
var dispatch=typeof(GameServer).GetMethod("DispatchCoreAsync",Hidden)!;
var wires=new Dictionary<string,MemoryStream>();
var sessions=new Dictionary<string,GameSession>();
foreach(var account in players.Keys){
    var wire=new MemoryStream();wires[account]=wire;
    var session=new GameSession{Authed=true,Account=account,Selected=Row(account),Roster=store.ListCharacters(account),
        Phase="Town",Town=38,Area=account=="speech_peer"?1u:0u,Stream=wire,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
    sessions[account]=session;register.Invoke(server,[session]);
}
byte[] Text(string text){var raw=System.Text.Encoding.GetEncoding(54936).GetBytes(text);return [..BitConverter.GetBytes(raw.Length),..raw];}
byte[] Request(byte mode,string text)=>[mode,0,0,0,0,0,0,..Text(text)];
var cases=new List<object>();
async Task Case(string label,string account,byte[] body,bool rate=false,bool fault=false,string transition=""){
    if(transition=="leave"){
        if(!store.GuildDo(Row(account),GuildAction.Leave,now).Ok)throw new InvalidDataException("Source legitimate leave fixture rejected");
        sessions[account].Selected=Row(account);
    }
    if(transition=="reentry")sessions[account].Selected=Row(account);
    foreach(var wire in wires.Values){wire.SetLength(0);wire.Position=0;}
    var session=sessions[account];session.LastChatTick=rate?Environment.TickCount64:0;
    var prior=Capture();
    if(fault)Sql("CREATE TRIGGER guild_chat_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated guild speech fault'");
    try{await(Task)dispatch.Invoke(server,[wires[account],session,"source-guild-chat",(ushort)17,body,null,null])!;}
    finally{if(fault)Sql("DROP TRIGGER guild_chat_fault");}
    var expected=new Dictionary<string,object>();
    foreach(var (owner,wire) in wires){
        wire.Position=0;var rows=new List<object>();
        while(wire.Position<wire.Length){
            var frame=await Wire.ReadServerFrameAsync(wire,CancellationToken.None);
            ushort opcode=BitConverter.ToUInt16(frame,1);
            if(frame[0]==0&&opcode is 12 or 70 or 488)rows.Add(new{Opcode=opcode,Body=frame[16..]});
        }
        expected[owner]=rows;
    }
    var after=Capture();
    if(!prior.Accounts.SequenceEqual(after.Accounts)||!prior.Characters.SequenceEqual(after.Characters))throw new InvalidDataException("Source chat changed account or inventory state");
    cases.Add(new{Label=label,Account=account,Body=body,Rate=rate,Fault=fault,Transition=transition,Expected=expected,Before=prior,After=after});
}
await Case("no membership","speech_guest",Request(6,"没有公会"));
await Case("standing muted","speech_muted",Request(6,"限制发言"));
await Case("malformed source","speech_owner",[6,0,0,0,0,0,0,1,0,0,0,0xff]);
await Case("first valid but store fault","speech_owner",Request(6,"故障前合法发言"),fault:true);
await Case("first valid retry","speech_owner",Request(6,"真实公会发言"));
await Case("same day repeat","speech_owner",Request(6,"当日重复"));
await Case("same day alias","speech_owner",Request(3,"公会发言 再次发言"));
await Case("private room member alias first","speech_peer",Request(2,"公会发言 跨区域真实成员"));
await Case("shared alias rate","speech_peer",Request(6,"不能过快"),rate:true);
await Case("same day peer repeat","speech_peer",Request(6,"重复发言"));
await Case("muted alias silent","speech_muted",Request(3,"公会发言 禁言"));
await Case("block direction member","speech_block",Request(6,"黑名单方向"));
await Case("separate actual guild","speech_other",Request(6,"另一公会"));
await Case("left actual guild","speech_peer",Request(6,"已经退出"),transition:"leave");
await Case("same day reentry","speech_owner",Request(6,"重新登录不重复"),transition:"reentry");
// Source uses its real business method at a trusted next service date; native
// executes the same legitimate event through TCP and its controlled host clock.
void NextDay(string text,bool success,string transition){
    var at=now.AddDays(1);var row=Row("speech_owner");var prior=Capture();
    var result=store.GuildDo(row,GuildAction.Speech,at,text);
    if(result.Ok!=success)throw new InvalidDataException("Source next-day speech mismatch");
    var rows=new List<object>{new{Opcode=(ushort)12,Body=NativeChat.Ordinary(6,(ushort)row.Id,99,row.Name,text)!}};
    if(success){
        var view=store.GuildFor(row,at)!;
        rows.Add(new{Opcode=(ushort)70,Body=Packets.GuildInfo(view,99,id=>id==row.Id?((byte)99,(byte)14):null)});
        rows.Add(new{Opcode=(ushort)488,Body=(byte[])[2,..Text(result.Message)]});
    }
    var expected=new Dictionary<string,object>{{"speech_owner",rows}};var after=Capture();
    if(!prior.Accounts.SequenceEqual(after.Accounts)||!prior.Characters.SequenceEqual(after.Characters))throw new InvalidDataException("Source next-day chat changed account or inventory");
    cases.Add(new{Label=success?"next service day once":"next day duplicate",Account="speech_owner",Body=Request(6,text),Rate=false,Fault=false,Transition=transition,Expected=expected,Before=prior,After=after});
}
NextDay("次日真实发言",true,"next-day");
NextDay("次日重复发言",false,"");
File.WriteAllText(output,JsonSerializer.Serialize(new{Initial=initial,Now=now.ToUnixTimeSeconds(),Cases=cases},new JsonSerializerOptions{WriteIndented=true}));
Console.WriteLine("GUILD_CHAT_SOURCE_PASS cases="+cases.Count);
record Physical(long Revision,string Globals,string[] Accounts,string[] Characters);
