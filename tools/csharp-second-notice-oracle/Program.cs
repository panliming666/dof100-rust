using System.Reflection;
using System.Text;
using System.Text.Json.Nodes;
using MySqlConnector;
using FreshRoot;

// Original pure producer and actual isolated source MarkSecondNotice store.
// No listener, synthetic session bypass, external service or reward path.
const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const string Owner="synthetic_notice_owner";
string stage="configuration";
string? root=null;
void Check(bool b){if(!b)throw new InvalidDataException("isolated source assertion");}
void View(CharRow row,params byte[] ids){
    var expected=new[]{(byte)ids.Length}.Concat(ids).ToArray();
    Check(InformNoticePackets.Second(row).SequenceEqual(expected));
}
void Pure(){
    var row=new CharRow(7,Owner,0,"NoticeA",100,0,"{}");
    View(row);
    row=row with{StateJson="{\"inform_notice_2nd\":null}"};View(row);
    row=row with{StateJson="{\"inform_notice_2nd\":[9,3,9,-1,255,254,0]}"};
    var before=row.StateJson;
    View(row,0,3,9,254);View(row,0,3,9,254);Check(before==row.StateJson);
    var full=new JsonArray(Enumerable.Range(0,255).Reverse().Select(x=>(JsonNode?)JsonValue.Create(x)).ToArray());
    row=row with{StateJson=new JsonObject{["inform_notice_2nd"]=full}.ToJsonString()};
    View(row,Enumerable.Range(0,255).Select(n=>(byte)n).ToArray());
}
if(args.Length==1&&args[0]=="--source-rules-only"){
    try{
        Pure();
        Console.WriteLine("CSHARP_SECOND_NOTICE_RULES_PASS original_empty=true original_sorted=true distinct=true full_range=255 read_only=true db=not-run tcp=not-run");
        return 0;
    }catch{Console.Error.WriteLine("NOTICE_SOURCE_RULES_FAILURE");return 1;}
}
try{
    Pure();
    Check(Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
    var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??throw new InvalidDataException("isolated source configuration missing");
    var settings=new MySqlConnectionStringBuilder(connection);
    Check(settings.Server=="127.0.0.1"&&settings.Database.StartsWith("notice_cs_")&&settings.Database.Length>10&&settings.Database[10..].All(char.IsAsciiDigit));
    var secret=Environment.GetEnvironmentVariable("CN100_SYNTHETIC_LOGIN_SECRET");
    Check(!string.IsNullOrEmpty(secret));
    root=Path.Combine(Path.GetTempPath(),"second-notice-oracle-"+Guid.NewGuid().ToString("N"));
    Directory.CreateDirectory(root);
    Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
    var cfg=new AppConfig();CharStore.InitializeMySql(cfg);var log=new FileLog(root);
    var store=new CharStore(cfg,log,root);
    stage="seed";
    Check(store.Counts()==(0,0));Check(store.CreateAccount(Owner,secret!));
    var a=store.CreateCharacter(Owner,"NoticeA",0,0,0)??throw new InvalidDataException("synthetic source role");
    var b=store.CreateCharacter(Owner,"NoticeB",0,1,0)??throw new InvalidDataException("synthetic source role");
    const BindingFlags hidden=BindingFlags.NonPublic|BindingFlags.Instance;
    var commit=typeof(CharStore).GetMethod("CommitCharacterState",hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)??throw new InvalidDataException("source save boundary");
    CharRow Seed(CharRow row,JsonArray notices){
        var state=JsonNode.Parse(row.StateJson)!.AsObject();
        state["level"]=100;state["exp"]=CharStore.TotalExpForLevel(100);
        state["inform_notice_2nd"]=notices;
        return (CharRow?)commit.Invoke(store,[row,state.ToJsonString(),100])??throw new InvalidDataException("synthetic state setup");
    }
    a=Seed(store.FindCharacter(a.Id)!,new JsonArray(9,3,9,-1,255));b=Seed(store.FindCharacter(b.Id)!,new JsonArray(17));
    store=new CharStore(cfg,log,root);a=store.FindCharacter(a.Id)!;b=store.FindCharacter(b.Id)!;
    View(a,3,9);View(b,17);
    long Revision(){using var db=new MySqlConnection(connection);db.Open();using var cmd=db.CreateCommand();cmd.CommandText="SELECT revision FROM cn100_world WHERE singleton=1";return Convert.ToInt64(cmd.ExecuteScalar());}
    stage="duplicate";
    var initial=a.StateJson;long rev=Revision();
    Check(store.MarkSecondNotice(a,3)?.StateJson==initial&&Revision()==rev);
    Check(store.MarkSecondNotice(a,255)==null&&Revision()==rev);
    stage="first";
    a=store.MarkSecondNotice(a,0)??throw new InvalidDataException("source valid mark rejected");
    View(a,0,3,9);Check(Revision()>rev);rev=Revision();
    Check(JsonNode.DeepEquals(JsonNode.Parse(a.StateJson)!["inform_notice_2nd"],new JsonArray(0,3,9)));
    stage="rollback";
    using(var db=new MySqlConnection(connection)){
        db.Open();using var cmd=db.CreateCommand();
        cmd.CommandText="CREATE TRIGGER synthetic_notice_rollback BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated notice rollback'";
        cmd.ExecuteNonQuery();
        try{Check(store.MarkSecondNotice(a,254)==null);}
        finally{cmd.CommandText="DROP TRIGGER synthetic_notice_rollback";cmd.ExecuteNonQuery();}
    }
    store=new CharStore(cfg,log,root);a=store.FindCharacter(a.Id)!;b=store.FindCharacter(b.Id)!;
    View(a,0,3,9);View(b,17);Check(Revision()==rev);
    stage="second";
    a=store.MarkSecondNotice(a,254)??throw new InvalidDataException("source valid boundary rejected");
    View(a,0,3,9,254);Check(Revision()>rev);
    store=new CharStore(cfg,log,root);a=store.FindCharacter(a.Id)!;b=store.FindCharacter(b.Id)!;
    View(a,0,3,9,254);View(b,17);
    Console.WriteLine("CSHARP_SECOND_NOTICE_LOCAL_PASS commits=2 duplicate_zero_write=1 invalid=1 sql_rollbacks=1 relogins=2 private_roles=true");
    return 0;
}catch{Console.Error.WriteLine("NOTICE_SOURCE_FAILURE stage="+stage);return 1;}
finally{if(root!=null&&Directory.Exists(root))Directory.Delete(root,true);}
