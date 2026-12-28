using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;
const string pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
if(args.Length!=1)throw new ArgumentException("explicit output path required");
string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??throw new InvalidOperationException("Isolated source database required");
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||!Regex.IsMatch(options.Database,"^dnf100_name_check_source_[0-9]+$")||string.IsNullOrEmpty(options.Password))throw new InvalidOperationException("only isolated loopback fixture");
var dir=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"source-world"));
const string owner="weekly_roster_owner",foreign="synthetic_name_owner";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"fixture-only")||!store.CreateAccount(foreign,"fixture-only"))throw new InvalidOperationException("empty fixture");
var commit=typeof(CharStore).GetMethod("CommitCharacterState",BindingFlags.Instance|BindingFlags.NonPublic,null,[typeof(CharRow),typeof(string)],null)!;
var a=store.CreateCharacter(owner,"PresentA",0,0,0)!;var b=store.CreateCharacter(foreign,"另一角色",0,0,0)!;
long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
var state=JsonNode.Parse(a.StateJson)!.AsObject();
state["character_rename"]=JsonSerializer.SerializeToNode(new RenameEntitlement(0,0,0,new(){{"ReservedA",now+86400},{"ExpiredA",now-86400}}));
if(commit.Invoke(store,[a,state.ToJsonString()])==null)throw new InvalidOperationException("fixture seed failed");
var decoder=typeof(GameServer).GetMethod("TryDecodeClientName",BindingFlags.Static|BindingFlags.NonPublic)!;
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
var enc=Encoding.GetEncoding(54936);
byte[] Body(byte[] bytes,int? length=null,byte[]? tail=null)=>[..BitConverter.GetBytes(length??bytes.Length),..bytes,..(tail??[])];
using var sql=new MySqlConnection(connection);sql.Open();
string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}
string[][] Snapshot()=>new[]{
    Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value"),
    Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value"),
    Rows("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),
    Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")
};
var initial=Snapshot();
var cases=new List<object>();
void Case(string label,byte[] body,bool expected){
    int length=body.Length>=4?BitConverter.ToInt32(body):-1;
    object?[] arguments=[body,4,length,12,null];
    bool valid=(bool)decoder.Invoke(null,arguments)!;
    bool available=valid&&store.IsCharacterNameAvailable((string)arguments[4]!);
    if(available!=expected)throw new InvalidOperationException("source name check mismatch "+label);
    cases.Add(new{Label=label,Body=body,Available=available,Reply=available?new byte[]{1}:new byte[]{0,1,0}});
}
Case("available",Body(enc.GetBytes("NewName")),true);
Case("available-twelve",Body(enc.GetBytes("abcdefghijkl")),true);
Case("owner-taken",Body(enc.GetBytes("PresentA")),false);
Case("case-insensitive",Body(enc.GetBytes("presenta")),false);
Case("second-owner-taken",Body(enc.GetBytes("另一角色")),false);
Case("reservation",Body(enc.GetBytes("reserveda")),false);
Case("expired-reservation",Body(enc.GetBytes("ExpiredA")),true);
Case("nonblank-space",Body(enc.GetBytes("a b")),true);
Case("valid-chinese",Body(enc.GetBytes("新角色")),true);
Case("trailing",Body(enc.GetBytes("NewName"),null,[7,0]),true);
Case("empty",Body([]),false);
Case("blank",Body(enc.GetBytes("　")),false);
Case("control",Body([65,0]),false);
Case("truncated",Body([65],2),false);
Case("negative",Body([65],-1),false);
Case("overlong",Body(enc.GetBytes("abcdefghijklm")),false);
Case("invalid-bytes",Body([0x81]),false);
Case("short-header",[1,0],false);
var after=Snapshot();
if(!initial.Zip(after).All(pair=>pair.First.SequenceEqual(pair.Second)))throw new InvalidOperationException("name query must not mutate SQL");
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=pin,Now=now,Cases=cases}));
Console.WriteLine($"CSHARP_NAME_CHECK_PASS cases={cases.Count} readonly=true");
