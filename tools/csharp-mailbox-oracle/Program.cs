using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

const BindingFlags Private = BindingFlags.Instance | BindingFlags.NonPublic;
if (args.Length != 1) throw new ArgumentException("Expected one output path.");
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
var connection = Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")
    ?? throw new InvalidOperationException("Isolated source schema required");
var options = new MySqlConnectionStringBuilder(connection);
if (options.Server != "127.0.0.1" || options.Port != 33360 || options.UserID != "cn100_audit" ||
    !options.Database.StartsWith("dnf100_mail_source_") || options.Database.Length <= "dnf100_mail_source_".Length ||
    !options.Database["dnf100_mail_source_".Length..].All(char.IsAsciiDigit))
    throw new InvalidOperationException("Dedicated mailbox fixture required");
var output = Path.GetFullPath(args[0]);
Directory.CreateDirectory(Path.GetDirectoryName(output)!);
var config = new AppConfig();
CharStore.InitializeMySql(config);
var log = new FileLog(Path.Combine(Path.GetDirectoryName(output)!, "source-log"));
var store = new CharStore(config, log, Path.Combine(Path.GetDirectoryName(output)!, "source-world"));
const string account = "mailbox_test";
if (store.Counts() != (0, 0) || !store.CreateAccount(account, "mailbox-test-only"))
    throw new InvalidOperationException("Empty fixture required");
var role = store.CreateCharacter(account, "邮箱测试", 0, 0, 0)!;
if(role == null) throw new InvalidOperationException("Source create failed");
long now = DateTimeOffset.UtcNow.ToUnixTimeSeconds();
JsonObject Letter(ulong id, int to, long created, long expiry, long gold=0, long cera=0, long item=0, bool claimed=false)
{
    var items = new JsonArray();
    if (item > 0) items.Add(JsonSerializer.SerializeToNode(new
        { RawItem=(byte[]?)null, Transfer=(object?)null, ItemId=item, Count=3L, Claimed=claimed }));
    return JsonSerializer.SerializeToNode(new {
        Id=id, ToCharId=to, ToAccount=account, Sender="邮箱测试", Title="验收",
        Body="正文", Gold=gold, Cera=cera, Items=items, CreatedAt=created, ExpiresAt=expiry,
        Read=false, Claimed=claimed, GoldClaimed=false, Saved=false
    })!.AsObject();
}
var mails = new JsonArray(
    Letter(1,role.Id,now-1,now+100000,10,0,101030782),
    Letter(2,role.Id,now-2,now+100000,0,20),
    Letter(3,role.Id,now-3,now+100000),
    Letter(4,role.Id,now-4,now+100000,item:63000),
    Letter(5,role.Id,now-5,now+100000,item:3030,claimed:true),
    Letter(6,role.Id+1,now-6,now+100000,10),
    Letter(7,role.Id,now-10,now-1,10)
);
for(ulong k=8;k<58;k++) mails.Add(Letter(k,role.Id,now-(long)k,now+100000));
var state = new JsonObject {["NextId"]=100,["Mails"]=mails,["BotGoldPool"]=5000000000L};
if (store.ReadNativeDocument("auction-mailbox") != null) throw new InvalidOperationException("Fresh source mailbox required");
store.SaveNativeDocument("auction-mailbox",JsonSerializer.SerializeToUtf8Bytes(state));
var game = new GameServer(config,store,log,new AuthPending());
using var stream=new MemoryStream();
var session=new GameSession { Authed=true,Account=account,Roster=store.ListCharacters(account),Phase="Roster",
    Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true };
var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
async Task<byte[][]> Call(ushort op,byte[] body)
{
    stream.SetLength(0);stream.Position=0;
    await (Task)dispatch.Invoke(game,[stream,session,"mailbox-source",op,body])!;
    stream.Position=0;var frames=new List<byte[]>();
    while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
    return frames.ToArray();
}
JsonElement Document()=>JsonSerializer.Deserialize<JsonElement>(store.ReadNativeDocument("auction-mailbox")!);
long Revision(){using var sql=new MySqlConnection(connection);sql.Open();using var cmd=new MySqlCommand("SELECT revision FROM cn100_documents WHERE document_key='auction-mailbox'",sql);return Convert.ToInt64(cmd.ExecuteScalar());}
void Fault(bool enable){using var sql=new MySqlConnection(connection);sql.Open();using var cmd=new MySqlCommand(enable?
    "CREATE TRIGGER mailbox_state_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='mailbox fixture rollback'"
    :"DROP TRIGGER IF EXISTS mailbox_state_fault",sql);cmd.ExecuteNonQuery();}
await Call(4,[0,0]);
if (!(bool)typeof(GameServer).GetMethod("CurrentPlayer",Private)!.Invoke(game,[session])!)
    throw new InvalidOperationException("C4 failed");
var initial = Document();
var initialRevision = Revision();
var cases = new List<object>();
byte[] State(ushort value,params ulong[] ids)
{
    var data=new List<byte>();data.AddRange(BitConverter.GetBytes((uint)ids.Length));
    foreach(var id in ids)data.AddRange(BitConverter.GetBytes(id));
    data.AddRange(BitConverter.GetBytes(value));return data.ToArray();
}
async Task Check(string name,ushort op,byte[] body,bool fault=false)
{
    long before=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    var oldRevision=Revision();
    if(fault)Fault(true);
    byte[][] frames;
    try{frames=await Call(op,body);}finally{if(fault)Fault(false);}
    long after=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    // Derive exact command clock from original expiry seconds in first
    // visible summary (the fixture's active letters all have same expiry).
    var page=frames.FirstOrDefault(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==97);
    long observed=before;
    if(page!=null&&page[16]>0){
        int offset=18+8+4;int len=checked((int)BitConverter.ToUInt32(page,offset));offset+=4+len+4+4+16+153;
        observed=(now+100000)-BitConverter.ToUInt32(page,offset);
        if(observed<before||observed>after)throw new InvalidOperationException("Source remaining seconds not within command clock");
    }
    cases.Add(new {Name=name,Opcode=op,Body=body,Now=observed,Frames=frames,Fault=fault,
        Document=Document(),BeforeRevision=oldRevision,AfterRevision=Revision()});
}
await Check("open",96,[]);
await Check("read-and-duplicate",134,State(2,1,1,2,6,999));
await Check("save-header-and-foreign",134,State(3,1,6));
await Check("delete-empty-only",134,State(0,1,2,3,5,6));
await Check("bad-state",134,State(9,1));
await Check("write-failure",134,State(2,4),fault:true);
await Check("retry",134,State(2,4));
await Check("open-after-edits",96,[]);
typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new {Role=role,Initial=initial,InitialRevision=initialRevision,Cases=cases}));
Console.WriteLine($"CSHARP_MAILBOX_SOURCE_PASS cases={cases.Count}");
