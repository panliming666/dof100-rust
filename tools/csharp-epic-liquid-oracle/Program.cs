using System.Reflection;
using System.Text;
using System.Text.Json.Nodes;
using MySqlConnector;
using FreshRoot;

// Isolated source store-only proof of deterministic material conversions.
const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const string Owner="synthetic_liquid_owner";
const int Normal=10163130, Grade75=10163131, Fixed=10163134, Soul=10099775;
string stage="configuration";
string? root=null;
void Check(bool b){if(!b)throw new InvalidDataException("isolated source assertion");}
long Count(CharRow row,int item)=>CharStore.GetInventory(row).Where(i=>i.ItemId==item).Sum(i=>i.Count);
byte[] Body(int product,int item,int slot,int quantity){
    var b=new List<byte>();b.AddRange(BitConverter.GetBytes(product));b.AddRange(BitConverter.GetBytes((ushort)1));
    foreach(int v in new[]{item,slot,quantity})b.AddRange(BitConverter.GetBytes(v));return b.ToArray();
}
void CheckCatalog(){
    var cap=typeof(CharStore).GetMethod("StackCapacity",BindingFlags.Static|BindingFlags.NonPublic)!;
    foreach(var product in new[]{Normal,Grade75,Fixed}) {
      Check(CharStore.CategoryRange(product)==(121,176)&& !CharStore.SeparateCopies(product) && (long)cap.Invoke(null,[(long)product])! ==int.MaxValue);
    }
    var ordinary=new (int Item,int Weight,int Start,long Capacity)[]{
      (3019,100,121,2147483647L),
      (3020,100,121,2147483647L),
      (3021,100,121,2147483647L),
      (3022,100,121,2147483647L),
      (3023,100,121,2147483647L),
      (3027,100,121,2147483647L),
      (3028,100,121,2147483647L),
      (3030,100,121,2147483647L),
      (3050,100,121,2147483647L),
      (3051,100,121,2147483647L),
      (3052,100,121,2147483647L),
      (3053,100,121,2147483647L),
      (3134,100,121,2147483647L),
      (3135,100,121,2147483647L),
      (3136,100,121,2147483647L),
      (3137,100,121,2147483647L),
      (3138,100,121,2147483647L),
      (3139,100,121,2147483647L),
      (3140,100,121,2147483647L),
      (3141,100,121,2147483647L),
      (3142,100,121,2147483647L),
      (3143,100,121,2147483647L),
      (3144,100,121,2147483647L),
      (3145,100,121,2147483647L),
      (3146,100,121,2147483647L),
      (3147,100,121,2147483647L),
      (3148,100,121,2147483647L),
      (3149,100,121,2147483647L),
      (3150,100,121,2147483647L),
      (3151,100,121,2147483647L),
      (3152,100,121,2147483647L),
      (3153,100,121,2147483647L),
      (3154,100,121,2147483647L),
      (3155,100,121,2147483647L),
      (3156,100,121,2147483647L),
      (3157,100,121,2147483647L),
      (3158,100,121,2147483647L),
      (3159,100,121,2147483647L),
      (3160,100,121,2147483647L),
      (3166,120,121,2147483647L),
      (3167,150,121,2147483647L),
      (3168,120,121,2147483647L),
      (3169,120,121,2147483647L),
      (3172,120,121,2147483647L),
      (3173,120,121,2147483647L),
      (3174,120,121,2147483647L),
      (3176,100,121,2147483647L),
      (3187,120,121,2147483647L),
      (3221,120,121,2147483647L),
      (3229,120,121,2147483647L),
      (3240,120,121,2147483647L),
      (3241,120,121,2147483647L),
      (3299,120,121,2147483647L),
      (3300,120,121,2147483647L),
      (3303,120,121,2147483647L),
      (3307,120,121,2147483647L),
      (3309,120,121,2147483647L),
      (3323,120,121,2147483647L),
      (3329,120,121,2147483647L),
      (3332,120,121,2147483647L),
      (3341,120,121,2147483647L),
      (10000327,120,121,2147483647L),
      (10088324,120,121,2147483647L),
      (10088620,100,121,2147483647L),
      (10088621,100,121,2147483647L),
      (10088622,100,121,2147483647L),
      (10088623,100,121,2147483647L),
      (10088624,100,121,2147483647L),
      (10088625,100,121,2147483647L),
      (10088626,100,121,2147483647L),
      (10088627,100,121,2147483647L),
      (10088628,100,121,2147483647L),
      (10088629,100,121,2147483647L),
      (10088692,500,121,2147483647L),
      (10089565,120,121,2147483647L),
      (10093972,120,121,2147483647L),
      (10099829,100,121,2147483647L),
      (10158699,100,121,2147483647L),
      (10161610,120,121,2147483647L),
    };
    foreach(var r in ordinary){Check(EpicProductionCN.Points(r.Item)==r.Weight && CharStore.CategoryRange(r.Item)==(r.Start,r.Start+55) && !CharStore.SeparateCopies(r.Item) && (long)cap.Invoke(null,[(long)r.Item])! ==r.Capacity && FestivalSupplies.EventOf(r.Item)==0);}
}
if(args.Length==1&&args[0]=="--source-rules-only"){
    try {
        Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
        CheckCatalog();
        var deterministic=new Random(1);
        Check(EpicProductionCN.Produce(55,Normal,[new(3019,145,750)],deterministic,out int soul)==1&&soul==0);
        Check(EpicProductionCN.Produce(55,Normal,[new(3019,145,749)],deterministic,out soul)==0&&soul==0);
        Check(EpicProductionCN.Produce(75,Grade75,[new(3137,146,50)],deterministic,out soul)==1&&soul==0);
        Check(EpicProductionCN.Produce(74,Grade75,[new(3137,146,50)],deterministic,out soul)==0);
        Check(EpicProductionCN.Produce(86,Fixed,[new(10163136,147,1)],deterministic,out soul)==1&&soul==Soul);
        var row=new CharRow(7,Owner,0,"LiquidA",86,0,"{}");
        var now=DateTimeOffset.UnixEpoch;
        var existing=EpicProductionCN.Read(row,now)!;
        var raw=EpicProductionCN.Snapshot(row,existing);
        Check(raw.Length==32&&BitConverter.ToInt32(raw,0)==7&&BitConverter.ToInt32(raw,8)==-1&&BitConverter.ToInt32(raw,12)==0&&raw[17]==0&&BitConverter.ToInt32(raw,20)==0);
        Console.WriteLine("CSHARP_EPIC_LIQUID_RULES_PASS catalog=79 deterministic_outputs=3 rejected=2 original_snapshot_bytes=32 db=not-run tcp=not-run");
        return 0;
    }catch{Console.Error.WriteLine("LIQUID_SOURCE_RULES_FAILURE");return 1;}
}
try {
    Check(Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
    var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??throw new InvalidDataException("isolated source configuration missing");
    var settings=new MySqlConnectionStringBuilder(connection);
    Check(settings.Server=="127.0.0.1" && settings.Database.StartsWith("epic_liquid_cs_") && settings.Database.Length>15 && settings.Database[15..].All(char.IsAsciiDigit));
    var secret=Environment.GetEnvironmentVariable("CN100_SYNTHETIC_LOGIN_SECRET");Check(!string.IsNullOrEmpty(secret));
    root=Path.Combine(Path.GetTempPath(),"epic-liquid-oracle-"+Guid.NewGuid().ToString("N"));Directory.CreateDirectory(root);
    Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
    var cfg=new AppConfig();CharStore.InitializeMySql(cfg);var log=new FileLog(root);
    var store=new CharStore(cfg,log,root);
    stage="seed";
    Check(store.Counts()==(0,0));Check(store.CreateAccount(Owner,secret!));
    var row=store.CreateCharacter(Owner,"LiquidA",0,0,0)??throw new InvalidDataException("synthetic role missing");
    // Seed pre-existing ordinary synthetic holdings only inside the disposable
    // source schema; there is no claim that a production acquisition was tested.
    var state=JsonNode.Parse(row.StateJson)!.AsObject();
    state["level"]=100;state["exp"]=CharStore.TotalExpForLevel(100);
    var bag=state["inventory"] as JsonArray;
    if(bag==null){bag=new JsonArray();state["inventory"]=bag;}
    foreach(var held in bag.Where(x=>x?[0]?.GetValue<int>() is 145 or 146 or 147 or 373).ToList())bag.Remove(held);
    bag.Add(new JsonArray(145,3019,1500));bag.Add(new JsonArray(146,3137,100));
    bag.Add(new JsonArray(147,10163136,2));bag.Add(new JsonArray(373,Soul,2));
    const BindingFlags hidden=BindingFlags.NonPublic|BindingFlags.Instance;
    var commit=typeof(CharStore).GetMethod("CommitCharacterState",hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)??throw new InvalidDataException("source save boundary missing");
    row=(CharRow?)commit.Invoke(store,[row,state.ToJsonString(),100])??throw new InvalidDataException("source fixture row save failed");
    store=new CharStore(cfg,log,root);row=store.FindCharacter(row.Id)!;
    Check(Count(row,3019)==1500&&Count(row,3137)==100&&Count(row,10163136)==2&&Count(row,Soul)==2);
    CheckCatalog();
    var now=DateTimeOffset.UtcNow;
    var rng=new Random(1);
    CharRow Make(byte[] b){
      var result=store.EpicMachine(row,1412,b,now,rng)??throw new InvalidDataException("source ordinary conversion failed");
      Check(result.Ack.SequenceEqual(new byte[]{1,1,0,0,0,0,0,0,0,0}));return result.Row;
    }
    stage="ordinary";
    Check(store.EpicMachine(row,1412,Body(Normal,3019,145,749),now,rng)==null);
    row=Make(Body(Normal,3019,145,750));
    Check(Count(row,3019)==750&&Count(row,Normal)==1);
    Check(store.EpicMachine(row,1412,Body(Grade75,3137,146,49),now,rng)==null);
    row=Make(Body(Grade75,3137,146,50));
    Check(Count(row,3137)==50&&Count(row,Grade75)==1);
    stage="rollback";
    using(var sql=new MySqlConnection(connection)){
      sql.Open();using var cmd=sql.CreateCommand();
      cmd.CommandText="CREATE TRIGGER synthetic_liquid_rollback BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated rollback'";
      cmd.ExecuteNonQuery();
      try {Check(store.EpicMachine(row,1412,Body(Fixed,10163136,147,1),now,rng)==null);}
      finally {cmd.CommandText="DROP TRIGGER synthetic_liquid_rollback";cmd.ExecuteNonQuery();}
    }
    store=new CharStore(cfg,log,root);row=store.FindCharacter(row.Id)!;
    Check(Count(row,10163136)==2&&Count(row,Soul)==2&&Count(row,Fixed)==0);
    stage="fixed";
    row=Make(Body(Fixed,10163136,147,1));
    Check(Count(row,10163136)==1&&Count(row,Soul)==1&&Count(row,Fixed)==1);
    store=new CharStore(cfg,log,root);row=store.FindCharacter(row.Id)!;
    Check(Count(row,Normal)==1&&Count(row,Grade75)==1&&Count(row,Fixed)==1&&Count(row,Soul)==1);
    Check(EpicProductionCN.Read(row,now) is {Used:0,Target:0,Charge:0,SpecialMade:0});
    Console.WriteLine("CSHARP_EPIC_LIQUID_LOCAL_PASS commits=3 denied=2 sql_rollbacks=1 relogins=2 exact_costs=true");
    return 0;
} catch {Console.Error.WriteLine("LIQUID_SOURCE_FAILURE stage="+stage);return 1;}
finally {if(root!=null&&Directory.Exists(root))Directory.Delete(root,true);}
