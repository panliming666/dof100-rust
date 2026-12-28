using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using MySqlConnector;
using FreshRoot;

// Source-only storage oracle. This deliberately does not start a listener,
// issue authentication traffic, or grant new assets to any real account.
const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const string Owner="synthetic_epic_owner";
const uint GearA=450004, GearB=100050817, PieceA=10300000, PieceB=490012803;
const uint Legendary=10099775, Epic=10158124;
string stage="configuration";
string? root=null;
void Check(bool value){if(!value)throw new InvalidDataException("isolated source assertion");}
long Count(CharRow row,uint item)=>CharStore.GetInventory(row).Where(i=>i.ItemId==item).Sum(i=>i.Count);
Dictionary<uint,uint> Pieces(CharStore store){
    var body=store.EpicPieceList(Owner);Check(body.Length>=5&&body[0]==0);
    uint n=BitConverter.ToUInt32(body,1);Check(body.Length==5+8*n);
    var result=new Dictionary<uint,uint>();for(int i=0;i<n;i++)result.Add(BitConverter.ToUInt32(body,5+i*8),BitConverter.ToUInt32(body,9+i*8));return result;
}
try {
    Check(Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
    var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??throw new InvalidDataException("isolated source configuration missing");
    var settings=new MySqlConnectionStringBuilder(connection);
    Check(settings.Server=="127.0.0.1" && settings.Database.StartsWith("epic_catalog_cs_") && settings.Database.Length>16 && settings.Database[16..].All(char.IsAsciiDigit));
    var secret=Environment.GetEnvironmentVariable("CN100_SYNTHETIC_LOGIN_SECRET");Check(!string.IsNullOrEmpty(secret));
    root=Path.Combine(Path.GetTempPath(),"epic-catalog-oracle-"+Guid.NewGuid().ToString("N"));Directory.CreateDirectory(root);
    Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
    var cfg=new AppConfig();CharStore.InitializeMySql(cfg);var log=new FileLog(root);
    var store=new CharStore(cfg,log,root);
    stage="seed";
    Check(store.Counts()==(0,0));Check(store.CreateAccount(Owner,secret!));
    var row=store.CreateCharacter(Owner,"EpicA",0,0,0)??throw new InvalidDataException("synthetic role missing");
    // Seed pre-existing ordinary synthetic holdings only inside the disposable
    // source schema; there is no claim that a production acquisition was tested.
    var state=JsonNode.Parse(row.StateJson)!.AsObject();
    state["level"]=100;state["exp"]=CharStore.TotalExpForLevel(100);
    var bag=state["inventory"] as JsonArray;
    if(bag==null){bag=new JsonArray();state["inventory"]=bag;}
    foreach(var held in bag.Where(x=>x?[0]?.GetValue<int>() is 373 or 374).ToList())bag.Remove(held);
    bag.Add(new JsonArray(373,Legendary,48));bag.Add(new JsonArray(374,Epic,29));
    const BindingFlags hidden=BindingFlags.NonPublic|BindingFlags.Instance;
    var commit=typeof(CharStore).GetMethod("CommitCharacterState",hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)??throw new InvalidDataException("source save boundary missing");
    row=(CharRow?)commit.Invoke(store,[row,state.ToJsonString(),100])??throw new InvalidDataException("source fixture row save failed");
    var adventure=typeof(CharStore).GetMethod("AdventureData",hidden)??throw new InvalidDataException("source ledger accessor missing");
    var data=adventure.Invoke(store,[Owner])??throw new InvalidDataException("source ledger missing");
    var dataJson=JsonSerializer.SerializeToNode(data,data.GetType())!.AsObject();
    dataJson["EpicPieces"]=new JsonObject{[PieceA.ToString()]=2000,[PieceB.ToString()]=1000};
    var save=typeof(CharStore).GetMethod("SaveAdventureData",hidden)??throw new InvalidDataException("source ledger save missing");
    save.Invoke(store,[Owner,JsonSerializer.Deserialize(dataJson.ToJsonString(),data.GetType())!]);
    store=new CharStore(cfg,log,root);row=store.FindCharacter(row.Id)!;
    Check(Count(row,Legendary)==48&&Count(row,Epic)==29&&Pieces(store)[PieceA]==2000&&Pieces(store)[PieceB]==1000);
    stage="invalid-and-first";
    Check(store.MakeCatalogEpic(row,1)==null);Check(Pieces(store).Count==2);
    row=store.MakeCatalogEpic(row,GearA)??throw new InvalidDataException("source ordinary first exchange failed");
    Check(Count(row,GearA)==1&&Count(row,Legendary)==36&&Count(row,Epic)==17&&Pieces(store)[PieceA]==1000&&Pieces(store)[PieceB]==1000);
    Check(store.MakeCatalogEpic(row,450013)==null);
    stage="rollback";
    using(var sql=new MySqlConnection(connection)){
        sql.Open();using var trigger=sql.CreateCommand();
        trigger.CommandText="CREATE TRIGGER synthetic_epic_rollback BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated source catalog rollback'";
        trigger.ExecuteNonQuery();
        try {Check(store.MakeCatalogEpic(row,GearB)==null);}
        finally {trigger.CommandText="DROP TRIGGER synthetic_epic_rollback";trigger.ExecuteNonQuery();}
    }
    store=new CharStore(cfg,log,root);row=store.FindCharacter(row.Id)!;
    Check(Count(row,GearB)==0&&Count(row,Legendary)==36&&Count(row,Epic)==17&&Pieces(store)[PieceB]==1000);
    stage="second-reload";
    row=store.MakeCatalogEpic(row,GearB)??throw new InvalidDataException("source ordinary second exchange failed");
    Check(Count(row,GearA)==1&&Count(row,GearB)==1&&Count(row,Legendary)==0&&Count(row,Epic)==0&&Pieces(store).Count==1&&Pieces(store)[PieceA]==1000);
    store=new CharStore(cfg,log,root);row=store.FindCharacter(row.Id)!;
    Check(Count(row,GearA)==1&&Count(row,GearB)==1&&Pieces(store).Count==1&&Pieces(store)[PieceA]==1000&&Count(row,Legendary)==0&&Count(row,Epic)==0);
    Console.WriteLine("CSHARP_EPIC_CATALOG_LOCAL_PASS commits=2 denied=2 sql_rollbacks=1 relogins=2 exact_costs=true");
    return 0;
} catch {Console.Error.WriteLine("EPIC_SOURCE_FAILURE stage="+stage);return 1;}
finally {if(root!=null&&Directory.Exists(root))Directory.Delete(root,true);}
