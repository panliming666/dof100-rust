using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
if(args.Length!=1)throw new ArgumentException("Explicit output");
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
var output=Path.GetFullPath(args[0]);Directory.CreateDirectory(Path.GetDirectoryName(output)!);
var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")!;
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||
    !options.Database.StartsWith("dnf100_expand_source_")||options.Database.Length<="dnf100_expand_source_".Length||
    !options.Database["dnf100_expand_source_".Length..].All(char.IsAsciiDigit))
    throw new InvalidOperationException("Isolated cargo expansion source schema required");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"source-log"));
var store=new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"source-world"));
const string owner="expand_test",otherOwner="expand_other";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"test-expansion-only")||
    !store.CreateAccount(otherOwner,"test-other-only"))throw new InvalidOperationException("Fresh source schema required");
var role=store.CreateCharacter(owner,"扩容角色",0,0,0)!;
var sibling=store.CreateCharacter(owner,"其他角色",0,1,0)!;
var other=store.CreateCharacter(otherOwner,"另外账号",0,0,0)!;
(uint Product,long Item,int Price)[] products=[
    (100063,50,60),(100064,57,120),(100065,58,240),(100066,59,480),(100067,60,960),
    (100068,61,1920),(100069,62,2100),(101062,2660235,2100),(101063,2660236,2250),
    (103662,10098631,2500),(103663,10098632,3000),(103664,10098633,4000),
    (104889,10304724,6000),(104890,10304725,9000),(104891,10304726,13000),(104892,10304727,18000)];
foreach(var product in products)if(!CashShopCatalog.TryGet(product.Product,out var offer)||offer!=new CashShopCatalog.Offer(product.Item,1,product.Price))
    throw new InvalidOperationException("Source price/catalog changed "+product.Product);
if(store.SetCera(owner,role.Id,products.Sum(p=>p.Price)+160)==null||store.SetCera(otherOwner,other.Id,777)==null)
    throw new InvalidOperationException("Seed account wallet failed");
using var sql=new MySqlConnection(connection);sql.Open();
JsonNode Read(string command){using var q=new MySqlCommand(command,sql);return JsonNode.Parse((string)q.ExecuteScalar()!)!;}
JsonNode Physical(int id)=>Read("SELECT snapshot_json FROM cn100_characters WHERE character_id="+id);
long Rev(){using var cmd=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",sql);return Convert.ToInt64(cmd.ExecuteScalar());}
JsonNode World()=>Read("SELECT globals_json FROM cn100_world WHERE singleton=1");
var accounts=new[]{Read("SELECT snapshot_json FROM cn100_accounts WHERE account_id='expand_test'"),Read("SELECT snapshot_json FROM cn100_accounts WHERE account_id='expand_other'")};
var initial=new{Revision=Rev(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id),Other=Physical(other.Id)};
void Exec(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
JsonObject State(JsonNode row)=>JsonNode.Parse(row["StateJson"]!.GetValue<string>())!.AsObject();
int Cera(JsonNode row)=>State(row)["cera"]!.GetValue<int>();
int Stage(JsonNode row)=>State(row)["personal_cargo_expansion_stage"]!.GetValue<int>();
var game=new GameServer(config,store,log,new AuthPending());
using var stream=new MemoryStream();
var session=new GameSession{Authed=true,Account=owner,Roster=store.ListCharacters(owner),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;
var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
var cases=new List<object>();
async Task<byte[][]> Call(ushort op,byte[] body){
    stream.SetLength(0);stream.Position=0;await(Task)dispatch.Invoke(game,[stream,session,"cargo-expansion-source",op,body])!;
    stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();
}
byte[] Request(uint product,byte count=1,byte currency=0,byte gift=0,byte pc=0,byte payment=0){
    var body=new byte[4+15*count];body[0]=currency;body[1]=gift;body[2]=count;body[3]=pc;
    for(int i=0;i<count;i++){body[4+15*i]=payment;BitConverter.GetBytes(product).CopyTo(body,7+15*i);}
    return body;
}
async Task Check(string name,byte[] body,uint product,int price=0,ushort error=0,int select=-1,bool fault=false,uint? replyProduct=null,int total=0){
    if(select>=0){
        if(session.Selected!=null)await Call(7,[]);
        await Call(4,[(byte)select,0]);
        if(!(bool)current.Invoke(game,[session])!||session.Phase!="Town")throw new InvalidOperationException("Source C4 failed");
    }
    int active=session.Selected?.Slot??-1;
    long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    var before=new{Revision=Rev(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id),Other=Physical(other.Id)};
    if(fault)Exec("CREATE TRIGGER personal_expand_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='cargo expansion rollback fixture'");
    byte[][] frames;
    try{frames=await Call(64,body);}finally{if(fault)Exec("DROP TRIGGER personal_expand_fault");}
    var after=new{Revision=Rev(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id),Other=Physical(other.Id)};
    bool ok=error==0;
    int oldCera=Cera(before.Role),newCera=oldCera-(ok?price:0),display=active<0?0:newCera;
    int oldStage=active==1?Stage(before.Sibling):Stage(before.Role);
    if(frames.Length!=(ok?3:2)||!frames[0][16..].SequenceEqual(ok?Packets.CashShopPurchased(product,0,0):Packets.CashShopRejected(error,replyProduct??product,total,total))||
        !frames[^1][16..].SequenceEqual(Packets.CeraWallet53(display))||
        (ok&&!frames[1][16..].SequenceEqual(Packets.CargoExpanded66((ushort)(8+(oldStage+1)*16)))))
        throw new InvalidOperationException("Source C64/N66/N53 frame contract "+name);
    if(after.Revision!=before.Revision+(ok?1:0)||Cera(after.Role)!=newCera||Cera(after.Sibling)!=newCera||
        after.Globals["AccountCera"]![owner]!.GetValue<int>()!=newCera||
        Stage(after.Role)!=Stage(before.Role)+(ok&&active==0?1:0)||
        Stage(after.Sibling)!=Stage(before.Sibling)+(ok&&active==1?1:0)||
        !JsonNode.DeepEquals(before.Other,after.Other)||
        (!ok&&(!JsonNode.DeepEquals(before.Role,after.Role)||!JsonNode.DeepEquals(before.Sibling,after.Sibling)||!JsonNode.DeepEquals(before.Globals,after.Globals))))
        throw new InvalidOperationException("Source durable stage/account wallet contract "+name);
    foreach(var (a,b) in new[]{(before.Role,after.Role),(before.Sibling,after.Sibling)}){
        var oldState=State(a);var newState=State(b);
        oldState.Remove("cera");newState.Remove("cera");oldState.Remove("personal_cargo_expansion_stage");newState.Remove("personal_cargo_expansion_stage");
        if(!JsonNode.DeepEquals(oldState,newState))throw new InvalidOperationException("Source modified other character fields "+name);
    }
    cases.Add(new{Name=name,Body=body,Fault=fault,Select=select,Now=now,Before=before,After=after,Frames=frames});
}
await Check("unselected-insufficient",Request(100063),100063,error:11);
await Check("wrong-stage",Request(100064),100064,error:20,select:0);
await Check("malformed-cart",[..Request(100063),0],100063,error:20,replyProduct:0);
await Check("invalid-currency",Request(100063,2,currency:1),100063,error:20,total:2);
await Check("gift-not-purchase",Request(100063,gift:1),100063,error:20);
await Check("bad-pcroom",Request(100063,pc:2),100063,error:20);
await Check("related-payment",Request(100063,payment:1),100063,error:20);
await Check("duplicate-count",Request(100063,2),100063,error:20);
await Check("insufficient-before-stage",Request(104892,32),104892,error:11);
await Check("rollback",Request(100063),100063,error:20,fault:true);
for(int i=0;i<products.Length;i++){
    var product=products[i];
    await Check("stage-"+(i+1),Request(product.Product,currency:(byte)(i==0?2:0)),product.Product,price:product.Price,select:i==5?0:-1);
    if(i==0)await Check("repeat-stage",Request(100063),100063,error:20);
    if(i==4)await Check("sibling-stage-one",Request(100063),100063,price:60,select:1);
}
await Check("maximum-stage-no-repeat",Request(100063),100063,error:20,select:0);
await Check("sibling-insufficient-correct-stage",Request(100064),100064,error:11,select:1);
if(Stage(Physical(role.Id))!=16||Stage(Physical(sibling.Id))!=1||Cera(Physical(role.Id))!=100||Cera(Physical(other.Id))!=777)
    throw new InvalidOperationException("Source final independent stage/shared wallet mismatch");
session.Stream=null;unregister.Invoke(game,[session]);
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Accounts=accounts,Initial=initial,Cases=cases}));
Console.WriteLine($"CSHARP_PERSONAL_EXPANSION_SOURCE_PASS cases={cases.Count}");
