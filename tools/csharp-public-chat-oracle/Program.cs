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
    string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_public_chat_source_[0-9]+$"))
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
        Phase="Town",Town=38,Area=account=="chat_room"?1u:0u,Stream=wire,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
    sessions[account]=session;register.Invoke(server,[session]);
}
byte[] Request(byte mode,string text,int padding=0){
    var data=System.Text.Encoding.GetEncoding(54936).GetBytes(text);
    return [mode,0,0,0,0,0,0,..BitConverter.GetBytes(data.Length),..data,..new byte[padding]];
}
var cases=new List<object>();
async Task Case(string label,string account,byte[] body,bool rate=false,bool reserved=false,string transition=""){
    if(transition=="room-public")sessions["chat_room"].Area=0;
    if(transition=="roster"){sessions[account].Phase="CharacterList";sessions[account].Selected=null;}
    foreach(var wire in wires.Values){wire.SetLength(0);wire.Position=0;}
    var session=sessions[account];
    session.LastChatTick=rate?Environment.TickCount64:0;
    await(Task)dispatch.Invoke(server,[wires[account],session,"source-public-chat",(ushort)17,body,null,null])!;
    var expected=new Dictionary<string,object>();
    foreach(var (owner,wire) in wires){
        wire.Position=0;var rows=new List<object>();
        while(wire.Position<wire.Length){
            var frame=await Wire.ReadServerFrameAsync(wire,CancellationToken.None);
            ushort opcode=BitConverter.ToUInt16(frame,1);
            if(frame[0]==0&&(opcode==12||!reserved&&opcode==488))
                rows.Add(new{Opcode=opcode,Body=frame[16..]});
        }
        expected[owner]=rows;
    }
    cases.Add(new{Label=label,Account=account,Body=body,Rate=rate,Reserved=reserved,Transition=transition,Expected=expected});
}
await Case("public mode0","chat_origin",Request(0,"你好邻居"));
await Case("near mode3 and padding","chat_origin",Request(3,"附近消息",3));
await Case("recipient block directional","chat_near",Request(0,"方向校验"));
await Case("private source self only","chat_room",Request(3,"私人房间"));
await Case("standing muted","chat_muted",Request(0,"限制发言"));
await Case("blank text","chat_origin",Request(0," "));
await Case("bad encoding","chat_origin",[0,0,0,0,0,0,0,1,0,0,0,0xff]);
await Case("oversize","chat_origin",Request(3,new string('x',256)));
await Case("nonzero padding","chat_origin",[..Request(0,"不广播"),1]);
await Case("maximum","chat_origin",Request(0,new string('z',255),16));
await Case("rate first","chat_origin",Request(3,"第一条"));
await Case("rate immediate","chat_origin",Request(0,"不应过快"),rate:true);
await Case("reserved loop","chat_origin",Request(0,"循环商店"),reserved:true);
await Case("reserved guild","chat_origin",Request(3,"公会成员"),reserved:true);
await Case("room reenters public","chat_origin",Request(0,"再次同城"),transition:"room-public");
await Case("roster no identity","chat_origin",Request(3,"没有角色"),transition:"roster");
var after=Capture();
if(initial.Revision!=after.Revision||initial.Globals!=after.Globals||!initial.Accounts.SequenceEqual(after.Accounts)||!initial.Characters.SequenceEqual(after.Characters))
    throw new InvalidDataException("Source ordinary chat modified persistent state");
File.WriteAllText(output,JsonSerializer.Serialize(new{Initial=initial,Now=now.ToUnixTimeSeconds(),Cases=cases},new JsonSerializerOptions{WriteIndented=true}));
Console.WriteLine("PUBLIC_CHAT_SOURCE_PASS cases="+cases.Count);
record Physical(long Revision,string Globals,string[] Accounts,string[] Characters);
