using FreshRoot;
using MySqlConnector;
using System.Collections.Concurrent;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
if(args.Length!=1)throw new ArgumentException("Explicit evidence output");
var source=Environment.GetEnvironmentVariable("SOURCE_COMMIT")!;
var rust=Environment.GetEnvironmentVariable("RUST_COMMIT")!;
if(source!="68d38fbd5e2a26e6cbef6a500325a27299ddac1f"||!Regex.IsMatch(rust,"^[a-f0-9]{40}$"))throw new InvalidOperationException("Pinned source and rust commits");
var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")!;
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||
    !Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$"))throw new InvalidOperationException("Dedicated source DB");
var dir=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;Directory.CreateDirectory(dir);
var config=new AppConfig();if(config.Market.Enabled)throw new InvalidOperationException("Source market default not closed");
CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(config,log,Path.Combine(dir,"source-world"));
const string owner="market_closed";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"economy-test-only"))throw new InvalidOperationException("Fresh source DB");
var role=store.CreateCharacter(owner,"闭市角色",0,0,0)!;
var sibling=store.CreateCharacter(owner,"旁源角色",0,1,0)!;
var state=JsonNode.Parse(role.StateJson)!.AsObject();
state["gold"]=100000;state["inventory"]=new JsonArray(new JsonArray(9,20195,1),new JsonArray(65,490703887,20));
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
var seeded=(CharRow?)commit.Invoke(store,[role,state.ToJsonString()])??throw new InvalidOperationException("Source seed");
long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
var auctionType=typeof(GameServer).GetNestedType("AuctionState",BindingFlags.NonPublic)!;
var doc=JsonSerializer.SerializeToUtf8Bytes(new{NextId=9,Listings=new[]{new{Id=1,SellerCharId=sibling.Id,SellerAccount=owner,SellerName=sibling.Name,ItemId=20195,Count=1,UnitPrice=1234,TotalPrice=1234,ListedAt=now,ExpiresAt=now+86400}},Mails=new[]{new{Id=2,ToCharId=role.Id,ToAccount=owner,Sender="保留来源",Title="已有邮件",Gold=123,Items=new[]{new{ItemId=3037,Count=3}},CreatedAt=now,ExpiresAt=now+86400}},Bids=Array.Empty<object>(),History=Array.Empty<object>()});
store.ReadNativeDocument("auction-mailbox");
store.SaveNativeDocument("auction-mailbox",JsonSerializer.SerializeToUtf8Bytes(JsonSerializer.Deserialize(doc,auctionType),auctionType));
var game=new GameServer(config,store,log,new AuthPending());
var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;
var register=typeof(GameServer).GetMethod("RegisterOnline",Private)!;
var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
using var sql=new MySqlConnection(connection);sql.Open();
string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}
object Snapshot()=>new{
    Account=JsonNode.Parse(Scalar("SELECT snapshot_json FROM cn100_accounts WHERE account_id='market_closed'")),
    Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value").Select(x=>JsonNode.Parse(x)).ToArray(),
    Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),
    Globals=JsonNode.Parse(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1")),
    DocRevision=long.Parse(Scalar("SELECT revision FROM cn100_documents WHERE document_key='auction-mailbox'")),
    DocRaw=Scalar("SELECT payload FROM cn100_documents WHERE document_key='auction-mailbox'")
};
string Physical()=>JsonSerializer.Serialize(new{
    Account=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value"),
    Roles=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value"),
    World=Rows("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),
    Documents=Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")
});
GameSession Session(Stream stream,string phase,bool authed,CharRow? selected)=>new(){Authed=authed,Account=authed?owner:null,Selected=selected,Roster=authed?store.ListCharacters(owner):[],Phase=phase,Town=38,Area=1,Stream=stream,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
using var wire=new MemoryStream();
var old=Session(wire,"Town",true,seeded);var active=Session(wire,"Town",true,seeded);
register.Invoke(game,[old]);if(!online.TryRemove(role.Id,out var retired)||retired!=old)throw new InvalidOperationException("Retired fixture");
register.Invoke(game,[active]);if(!ReferenceEquals(online[role.Id],active)||old.Selected?.Id!=role.Id)throw new InvalidOperationException("Active fixture");
var initial=Snapshot();
var phases=new[]{("PreAuth",Session(wire,"Connect",false,null)),("Roster",Session(wire,"CharacterList",true,null)),("Town",active),("Dungeon",active),("Retired",old)};
var cases=new List<object>();
ushort[] opcodes=[182,183,184,185,186,187,188,189,190,334];
ulong key=NativeAuction.Key(1,now+86400);
byte[] Normal(ushort op){
    byte[] body;
    switch(op){
        case 182:return [0,..BitConverter.GetBytes(20195u)];
        case 183:
            body=new byte[40];BitConverter.GetBytes((ushort)9).CopyTo(body,2);
            BitConverter.GetBytes(20195).CopyTo(body,4);BitConverter.GetBytes(1).CopyTo(body,8);
            BitConverter.GetBytes(1000).CopyTo(body,12);BitConverter.GetBytes(1234).CopyTo(body,16);
            BitConverter.GetBytes(1234).CopyTo(body,20);BitConverter.GetBytes(24).CopyTo(body,24);return body;
        case 184:return [0,..BitConverter.GetBytes(key)];
        case 185:return [0,..BitConverter.GetBytes(1000u),..BitConverter.GetBytes(key),..BitConverter.GetBytes(20195u)];
        case 186:body=new byte[191];body[7]=1;BitConverter.GetBytes(20195).CopyTo(body,10);return body;
        case 187:body=new byte[185];BitConverter.GetBytes((ushort)50031).CopyTo(body,5);body[7]=8;body[9]=31;body[11]=100;return body;
        case 188:case 189:return [0];
        case 190:return [];
        case 334:return [..BitConverter.GetBytes(1234u),..BitConverter.GetBytes(1u),..BitConverter.GetBytes(key),..BitConverter.GetBytes(20195u)];
        default:throw new InvalidOperationException("Market opcode");
    }
}
async Task<byte[][]> Dispatch(GameServer host,GameSession session,MemoryStream stream,ushort op,byte[] body){
    stream.SetLength(0);stream.Position=0;
    await(Task)core.Invoke(host,[stream,session,"closed-market-source",op,body,null,null])!;
    stream.Position=0;var result=new List<byte[]>();
    while(stream.Position<stream.Length)result.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
    return result.ToArray();
}
foreach(var (name,session) in phases){
    if(name=="Dungeon")session.Phase="Dungeon";else if(name=="Town")session.Phase="Town";
    foreach(ushort op in opcodes)foreach(byte[] body in new byte[][]{[],[0],[1],[2],[255],Normal(op),[1,5,4,3,2,1]}){
        session.AuctionSearchRequest=[9,8,7];session.AuctionSearchOpcode=186;
        string before=Physical();
        byte[][] frames=await Dispatch(game,session,wire,op,body);
        byte[] expected=op<=189&&name!="Retired"?[0,20,0,(byte)(body.Length>0&&body[0]==1?1:0)]:[0,20,0];
        if(frames.Length!=1||!frames[0].AsSpan(16).SequenceEqual(expected)||BitConverter.ToUInt16(frames[0],1)!=op)throw new InvalidDataException("Source closed shape "+name+"/"+op);
        if(name=="Retired"?session.AuctionSearchRequest==null:session.AuctionSearchRequest!=null)throw new InvalidDataException("Source cache clearing "+name);
        if(session.AuctionSearchOpcode!=186||Physical()!=before)throw new InvalidDataException("Source closed mutation");
        cases.Add(new{Phase=name,Opcode=op,Body=body,Frames=frames});
    }
}
active.Phase="Town";
int faults=0;foreach(ushort op in opcodes){
    using var broken=new FaultStream();
    var faultHost=new GameServer(config,store,log,new AuthPending());
    var faultSession=Session(broken,"Town",true,seeded);
    register.Invoke(faultHost,[faultSession]);faultSession.AuctionSearchRequest=[4,5];
    string before=Physical();bool failed=false;
    try{await Dispatch(faultHost,faultSession,broken,op,[1]);}catch(IOException){failed=true;}
    if(!failed||broken.Attempts!=1||broken.ToArray().Length!=0||!faultSession.TransportFailed||
        faultSession.AuctionSearchRequest!=null||Physical()!=before)throw new InvalidDataException("Source send fault "+op);
    faults++;
}
// The source enabled pre-dispatch is genuinely separate: use the same
// existing listing, read its actual average from an enabled GameServer.
var openConfig=new AppConfig();openConfig.Market.Enabled=true;
var openGame=new GameServer(openConfig,store,log,new AuthPending());var open=Session(wire,"Town",true,seeded);register.Invoke(openGame,[open]);
string openBefore=Physical();var enabled=await Dispatch(openGame,open,wire,182,[0,..BitConverter.GetBytes(20195u)]);
if(enabled.Length!=1||enabled[0].Length!=74||enabled[0][16]!=1||BitConverter.ToUInt32(enabled[0],18)==0||Physical()!=openBefore)throw new InvalidDataException("Enabled source price path");
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Now=now,Cases=cases,Faults=faults,Enabled=enabled}));
Console.WriteLine($"CSHARP_CLOSED_MARKET_PASS cases={cases.Count} sendFaults={faults} enabled=1");
sealed class FaultStream:MemoryStream{
    public int Attempts;
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){Attempts++;throw new IOException("Closed market source send fault");}
}
