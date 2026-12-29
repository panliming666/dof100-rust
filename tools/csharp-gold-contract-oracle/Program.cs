using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

AppDomain.CurrentDomain.UnhandledException += (_, failure) => { Console.Error.WriteLine("GOLD_CONTRACT_SOURCE_UNHANDLED type="+(failure.ExceptionObject as Exception)?.GetType().Name); Environment.Exit(1); };
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
if(args.Length!=1)throw new ArgumentException("Explicit isolated output required");
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
string Required(string name)=>Environment.GetEnvironmentVariable(name)??throw new InvalidOperationException("Missing isolated environment");
var output=Path.GetFullPath(args[0]);Directory.CreateDirectory(Path.GetDirectoryName(output)!);
var connection=Required("CN100_MYSQL_CONNECTION");var options=new MySqlConnectionStringBuilder(connection);
var owner=Required("RUST_GOLD_CONTRACT_ACCOUNT");var user=Required("RUST_GOLD_CONTRACT_SQL_USER");
bool Hex(string value,string prefix,int count)=>value.StartsWith(prefix)&&value.Length==prefix.Length+count&&value[prefix.Length..].All(c=>c is >= '0' and <= '9' or >= 'a' and <= 'f');
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=user||!Hex(user,"cn100_audit_",12)||!Hex(owner,"contract_",8)||!Hex(options.Password,"",48)||
   !options.Database.StartsWith("dnf100_gold_source_")||!options.Database["dnf100_gold_source_".Length..].All(char.IsAsciiDigit))
    throw new InvalidOperationException("Explicit isolated gold contract schema required");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"source-log"));
var store=new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"source-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,Required("RUST_GOLD_CONTRACT_LOGIN_PASSWORD")))throw new InvalidOperationException("Fresh isolated source world required");
var main=store.CreateCharacter(owner,"金币契约",0,0,0)!;
var sibling=store.CreateCharacter(owner,"保留金币",0,1,0)!;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
var seed=JsonNode.Parse(main.StateJson)!.AsObject();seed["gold"]=300000000;seed["cera"]=99;seed["tutorial_finished"]=true;
seed["inventory"]!.AsArray().Add(new JsonArray(363,3033,23));
main=(CharRow?)commit.Invoke(store,[main,seed.ToJsonString(),60])??throw new InvalidOperationException("Original contract setup rejected");
using var sql=new MySqlConnection(connection);sql.Open();
object Checkpoint(){
    long revision;JsonElement globals;
    using(var q=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql))using(var r=q.ExecuteReader()){r.Read();revision=r.GetInt64(0);globals=JsonSerializer.Deserialize<JsonElement>(r.GetString(1));}
    var rows=new List<JsonElement>();using(var q=new MySqlCommand("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value",sql))using(var r=q.ExecuteReader())while(r.Read())rows.Add(JsonSerializer.Deserialize<JsonElement>(r.GetString(0)));
    return new{Revision=revision,Globals=globals,Rows=rows};
}
var game=new GameServer(config,store,log,new AuthPending());using var stream=new MemoryStream();
var session=new GameSession{Authed=true,Account=owner,Roster=store.ListCharacters(owner),Phase="CharacterList",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
await(Task)dispatch.Invoke(game,[stream,session,"gold-contract-source",(ushort)4,new byte[]{0,0}])!;
if(session.Selected?.Id!=main.Id||session.Phase!="Town")throw new InvalidOperationException("Original C4 actor setup required");
var buy=typeof(GameServer).GetMethod("BuyGoldContractAsync",Private)!;
var fixedProperty=typeof(CharRow).GetProperty("FixedMaterialRevision",BindingFlags.Instance|BindingFlags.Public|BindingFlags.NonPublic)!;
var fileField=typeof(CharStore).GetField("_file",Private)!;
void Seed(long gold,byte kind,long? expiry){
    var fresh=store.FindCharacter(main.Id)!;var state=JsonNode.Parse(fresh.StateJson)!.AsObject();state["gold"]=gold;
    if(commit.Invoke(store,[fresh,state.ToJsonString(),fresh.Level])==null)throw new InvalidOperationException("Original contract reset rejected");
    var file=fileField.GetValue(store)!;var next=file.GetType().GetMethod("StageRoster",BindingFlags.Instance|BindingFlags.Public|BindingFlags.NonPublic)!.Invoke(file,null)!;
    var property=next.GetType().GetProperty("PremiumExpirations")!;
    var books=new Dictionary<string,Dictionary<byte,long>>((Dictionary<string,Dictionary<byte,long>>)property.GetValue(next)!);
    var current=new Dictionary<byte,long>();if(expiry.HasValue)current[kind]=expiry.Value;books[owner]=current;property.SetValue(next,books);
    typeof(CharStore).GetMethods(Private).Single(method=>method.Name=="SaveFile"&&method.GetParameters().Length==1&&method.GetParameters()[0].ParameterType==next.GetType()).Invoke(store,[next]);
    session.Selected=store.FindCharacter(main.Id)!;
    session.Roster[0]=session.Selected;
}
byte[] Body(uint product,int quantity){var body=new byte[4+15*quantity];body[2]=(byte)quantity;for(int index=0;index<quantity;index++)BitConverter.GetBytes(product).CopyTo(body,7+15*index);return body;}
var cases=new List<object>();
async Task Check(string name,uint product,int quantity,bool expected,string? fault=null){
    var selected=JsonSerializer.SerializeToElement(session.Selected);var token=fixedProperty.GetValue(session.Selected);
    bool rawMatchesCurrent=store.FindCharacter(main.Id)!.StateJson==session.Selected!.StateJson;
    var before=Checkpoint();long start=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    stream.SetLength(0);stream.Position=0;
    if(fault!=null){using var q=new MySqlCommand("CREATE TRIGGER gold_contract_fault BEFORE UPDATE ON "+fault+" FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='gold contract rollback fixture'",sql);q.ExecuteNonQuery();}
    try{if(!await(Task<bool>)buy.Invoke(game,[stream,session,product,quantity])!)throw new InvalidOperationException("Original gold service did not own product");}
    finally{if(fault!=null){using var q=new MySqlCommand("DROP TRIGGER gold_contract_fault",sql);q.ExecuteNonQuery();}}
    long end=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var after=Checkpoint();
    stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
    var acks=frames.Where(frame=>frame[0]==1&&BitConverter.ToUInt16(frame,1)==64).ToArray();
    if(acks.Length!=(expected?quantity:1)||acks.Any(frame=>frame[16]!=(expected?1:0)))throw new InvalidOperationException("Original per-line gold contract response changed");
    var beforeView=JsonSerializer.SerializeToNode(before)!;var afterView=JsonSerializer.SerializeToNode(after)!;
    if(afterView["Revision"]!.GetValue<long>()!=beforeView["Revision"]!.GetValue<long>()+(expected?1:0)||!expected&&!JsonNode.DeepEquals(beforeView,afterView))throw new InvalidOperationException("Original gold contract save boundary changed");
    var rule=PremiumContracts.Rules[CharStore.GoldContract(product).Item];
    long commitNow=start,publishNow=start;
    if(expected){
        long previous=beforeView["Globals"]!["PremiumExpirations"]![owner]?[rule.Type.ToString()]?.GetValue<long>()??0;
        long expiry=afterView["Globals"]!["PremiumExpirations"]![owner]![rule.Type.ToString()]!.GetValue<long>();
        if(previous<=start)commitNow=expiry-rule.Seconds*quantity;
        var premium=frames.Single(frame=>frame[0]==0&&BitConverter.ToUInt16(frame,1)==1755);
        for(int index=0;index<premium[16];index++)if(premium[17+9*index]==rule.Type)publishNow=expiry-checked((long)BitConverter.ToUInt64(premium,18+9*index));
        if(commitNow<start||commitNow>end||publishNow<start||publishNow>end)throw new InvalidOperationException("Observed original UTC clock outside dispatch bounds");
        for(int index=0;index<acks.Length;index++)if(BitConverter.ToInt32(acks[index],26)!=index||BitConverter.ToInt32(acks[index],30)!=quantity-1)throw new InvalidOperationException("Original zero-based cart index changed");
    }
    cases.Add(new{Name=name,Product=product,Quantity=quantity,Body=Body(product,quantity),Before=before,After=after,Selected=selected,SelectedFixedRevision=token,RawMatchesCurrent=rawMatchesCurrent,FaultTable=fault,CommitNow=commitNow,PublishNow=publishNow,Start=start,End=end,Success=expected,Frames=frames});
    Console.WriteLine("GOLD_CONTRACT_CASE "+name);
}
uint[] products=[105770,105771,105772,103061];
foreach(uint product in products)foreach(int quantity in new[]{1,3,32}){
    var rule=PremiumContracts.Rules[CharStore.GoldContract(product).Item];
    Seed(300000000,rule.Type,null);
    await Check("product-"+product+"-count-"+quantity,product,quantity,true);
    await Check("repeat-"+product+"-count-"+quantity,product,quantity,true);
}
Seed(1999999,22,null);await Check("insufficient-gold",105770,1,false);
Seed(300000000,22,DateTimeOffset.UtcNow.ToUnixTimeSeconds()-100);await Check("expired-contract",105770,1,true);
Seed(300000000,22,DateTimeOffset.UtcNow.ToUnixTimeSeconds()+100000);await Check("future-contract",105770,1,true);
Seed(300000000,22,long.MaxValue);await Check("deadline-overflow",105770,1,false);
Seed(300000000,22,null);session.Phase="Dungeon";await Check("current-dungeon-service",105770,1,true);session.Phase="Town";
Seed(300000000,22,null);await Check("role-write-failure",105770,1,false,"cn100_characters");
Seed(300000000,22,null);await Check("world-write-failure",105770,1,false,"cn100_world");
Seed(300000000,22,null);var oldSelected=session.Selected;await Check("stale-seed-purchase",105770,1,true);session.Selected=oldSelected;await Check("stale-repeat-selected",105770,1,false);
var offers=products.Select(product=>{var rule=CharStore.GoldContract(product);var premium=PremiumContracts.Rules[rule.Item];return new{Product=product,rule.Item,rule.Gold,Kind=premium.Type,premium.Seconds,Offer=CashShopCatalog.Offers[product]};}).ToArray();
var parserInputs=new List<(string Name,byte[] Body)>();
void Parser(string name,byte[] body,Action<byte[]>? mutate=null){mutate?.Invoke(body);parserInputs.Add((name,body));}
Parser("single",Body(105770,1));Parser("three",Body(105770,3));Parser("thirty-two",Body(105770,32));
Parser("currency-two",Body(105770,1),body=>body[0]=2);
Parser("legacy-option-bytes",Body(105770,1),body=>{body[5]=200;body[6]=255;});
Parser("currency-one",Body(105770,1),body=>body[0]=1);Parser("unknown-currency",Body(105770,1),body=>body[0]=3);
Parser("gift",Body(105770,1),body=>body[1]=1);Parser("pc-room",Body(105770,1),body=>body[3]=1);
Parser("payment",Body(105770,1),body=>body[4]=1);Parser("related-item",Body(105770,1),body=>body[13]=1);
Parser("mixed-products",Body(105770,2),body=>BitConverter.GetBytes(105771u).CopyTo(body,22));
Parser("mixed-option-bytes",Body(105770,2),body=>body[20]=1);
Parser("thirty-three",Body(105770,33));Parser("zero-count",new byte[4]);
Parser("trailing-byte",Body(105770,1).Concat(new byte[1]).ToArray());Parser("short-line",Body(105770,1)[..^1]);
Parser("zero-product",Body(0,1));Parser("other-product",Body(100534,1));
var parserCases=new List<object>();
var nativeCart=typeof(GameServer).GetMethod("TryNativeCashCartAsync",Private)!;
foreach(var input in parserInputs){
    using var probeStream=new MemoryStream();var probe=new GameSession{Stream=probeStream,GamePort=10019,Perks=SoloPerks.Legacy,Phase="Town"};
    var before=JsonSerializer.SerializeToNode(Checkpoint());
    bool handled=await(Task<bool>)nativeCart.Invoke(game,[probeStream,probe,input.Body])!;
    var parsed=NativeCashCart.Read(input.Body);
    bool supported=!handled&&parsed is not null&&parsed.Lines.Length<=32&&CharStore.GoldContract(parsed.Lines[0].Product).Item!=0&&parsed.Lines.All(line=>line.Product==parsed.Lines[0].Product);
    if(!JsonNode.DeepEquals(before,JsonSerializer.SerializeToNode(Checkpoint())))throw new InvalidOperationException("Original unauthenticated parser probe changed persistent state");
    parserCases.Add(new{input.Name,input.Body,NativeFrontHandled=handled,Supported=supported});
}
// A legacy nullable PC-room root is accepted by the original world save.
// Gold/deadlines still commit, then the premium publisher faults after its
// ACK/N1755/N66 prefix. Do not turn this into a declined/rolled-back purchase.
Seed(300000000,22,null);
object? pcClaimsBeforeFault=null;
{
    var file=fileField.GetValue(store)!;var next=file.GetType().GetMethod("StageRoster",BindingFlags.Instance|BindingFlags.Public|BindingFlags.NonPublic)!.Invoke(file,null)!;
    pcClaimsBeforeFault=next.GetType().GetProperty("PcRoomClaims")!.GetValue(next);
    next.GetType().GetProperty("PcRoomClaims")!.SetValue(next,null);
    typeof(CharStore).GetMethods(Private).Single(method=>method.Name=="SaveFile"&&method.GetParameters().Length==1&&method.GetParameters()[0].ParameterType==next.GetType()).Invoke(store,[next]);
}
var prefixBefore=Checkpoint();var prefixSelected=JsonSerializer.SerializeToElement(session.Selected);var prefixToken=fixedProperty.GetValue(session.Selected);
bool prefixRawMatches=store.FindCharacter(main.Id)!.StateJson==session.Selected!.StateJson;
long prefixStart=DateTimeOffset.UtcNow.ToUnixTimeSeconds();string? prefixError=null;
stream.SetLength(0);stream.Position=0;
try{await(Task<bool>)buy.Invoke(game,[stream,session,105770u,1])!;}
catch(Exception error){prefixError=(error is TargetInvocationException invocation?invocation.InnerException:error)!.GetType().Name;}
long prefixEnd=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var prefixAfter=Checkpoint();
stream.Position=0;var prefixFrames=new List<byte[]>();while(stream.Position<stream.Length)prefixFrames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
Console.WriteLine("GOLD_CONTRACT_PREFIX_DIAGNOSTIC type="+(prefixError??"none")+" frames="+prefixFrames.Count+" ops="+string.Join(",",prefixFrames.Select(frame=>frame[0]+":"+BitConverter.ToUInt16(frame,1))));
if(prefixError!="NullReferenceException"||prefixFrames.Count!=3||prefixFrames[0][0]!=1||BitConverter.ToUInt16(prefixFrames[0],1)!=64||prefixFrames[0][16]!=1||BitConverter.ToUInt16(prefixFrames[1],1)!=1755||BitConverter.ToUInt16(prefixFrames[2],1)!=66)
    throw new InvalidOperationException("Original late premium publication failure prefix changed");
var prefixAfterView=JsonSerializer.SerializeToNode(prefixAfter)!;
if(prefixAfterView["Revision"]!.GetValue<long>()!=JsonSerializer.SerializeToNode(prefixBefore)!["Revision"]!.GetValue<long>()+1||!prefixRawMatches)
    throw new InvalidOperationException("Original late premium failure must retain its committed transaction");
long prefixExpiry=prefixAfterView["Globals"]!["PremiumExpirations"]![owner]!["22"]!.GetValue<long>();
long prefixCommitNow=prefixExpiry-604800,prefixPublishNow=prefixExpiry-checked((long)BitConverter.ToUInt64(prefixFrames[1],18));
if(prefixCommitNow<prefixStart||prefixCommitNow>prefixEnd||prefixPublishNow<prefixStart||prefixPublishNow>prefixEnd)
    throw new InvalidOperationException("Observed original prefix UTC clock outside dispatch bounds");
var publicationFault=new{Name="legacy-pc-root-publication",Body=Body(105770,1),Before=prefixBefore,After=prefixAfter,Selected=prefixSelected,SelectedFixedRevision=prefixToken,RawMatchesCurrent=prefixRawMatches,CommitNow=prefixCommitNow,PublishNow=prefixPublishNow,Start=prefixStart,End=prefixEnd,Error=prefixError,Frames=prefixFrames};
JsonElement account;using(var q=new MySqlCommand("SELECT snapshot_json FROM cn100_accounts WHERE account_id=@owner",sql)){q.Parameters.AddWithValue("@owner",owner);account=JsonSerializer.Deserialize<JsonElement>((string)q.ExecuteScalar()!);}
var perks=new{RoomType=session.Perks.HasRewardGrade?(byte?)session.Perks.RoomType:null,session.Perks.BlackDiamond,RewardGrade=session.Perks.HasRewardGrade,session.Perks.Epic};
typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);
// End the nullable-root fixture before opening the independent real-login
// network account. Its captured Before/After/prefix above remain unchanged.
{
    var file=fileField.GetValue(store)!;var next=file.GetType().GetMethod("StageRoster",BindingFlags.Instance|BindingFlags.Public|BindingFlags.NonPublic)!.Invoke(file,null)!;
    next.GetType().GetProperty("PcRoomClaims")!.SetValue(next,pcClaimsBeforeFault);
    typeof(CharStore).GetMethods(Private).Single(method=>method.Name=="SaveFile"&&method.GetParameters().Length==1&&method.GetParameters()[0].ParameterType==next.GetType()).Invoke(store,[next]);
}
var mac=Required("RUST_GOLD_CONTRACT_MAC");if(!Hex(mac,"",12))throw new InvalidOperationException("Explicit isolated TCP MAC required");
var network=await NativeGoldContractNetwork.Read(config,store,log,connection,owner,Required("RUST_GOLD_CONTRACT_LOGIN_PASSWORD"),mac);
File.WriteAllText(output,JsonSerializer.Serialize(new{SourceCommit="c1a8d2be81b08db83ca07f8595bc9188253f1f09",Entry="GameServer.BuyGoldContractAsync",Account=account,Owner=owner,Perks=perks,Offers=offers,Cases=cases,ParserCases=parserCases,PublicationFault=publicationFault,Network=network}));
Console.WriteLine("CSHARP_GOLD_CONTRACT_SOURCE_PASS commands=33 offers=4");
Console.WriteLine("CSHARP_GOLD_CONTRACT_PARSER_SOURCE_PASS cases=19");
Console.WriteLine("CSHARP_GOLD_CONTRACT_PREFIX_SOURCE_PASS cases=1 frames=3");
