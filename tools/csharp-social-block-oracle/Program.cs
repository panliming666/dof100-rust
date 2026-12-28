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
if(args.Length!=1||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=Pin||
    options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||
    string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_social_source_[0-9]+$"))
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
var roles=new Dictionary<string,CharRow>();
foreach(var (account,group,names) in new[]{
    ("privacy_owner","ownergroup",new[]{"OwnerOne","OwnerTwo"}),
    ("privacy_peer","peergroup",new[]{"PeerOne","PeerTwo"}),
    ("privacy_other","othergroup",new[]{"OtherOne"}),
    ("privacy_nogroup","",new[]{"NoGroup"}),
    ("privacy_ambig1","ambiggroup",new[]{"AmbigOne"}),
    ("privacy_ambig2","ambiggroup",new[]{"AmbigTwo"})
})
{
    if(!store.CreateAccount(account,"social-test-only"))throw new InvalidDataException("Source account creation rejected");
    for(int slot=0;slot<names.Length;slot++)
    {
        var row=store.CreateCharacter(account,names[slot],0,slot,0)??throw new InvalidDataException("Source role creation rejected");
        var state=JsonNode.Parse(row.StateJson)!.AsObject();
        state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();
        state["gold"]=12345;state["level"]=20;state["exp"]=CharStore.TotalExpForLevel(20);
        state["created"]=DateTimeOffset.UtcNow.AddDays(-40).ToUnixTimeSeconds();
        roles[names[slot]]=(CharRow?)commit.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString(),20])??
            throw new InvalidDataException("Source role state rejected");
    }
    if(group.Length>0)store.SetAdventureGroup(account,group);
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
var initial=Capture();
var cases=new List<object>();
void Case(string label,ushort op,string name,byte region,string group,string note,bool expectSuccess,bool fault=false)
{
    var owner=store.FindCharacter(roles["OwnerOne"].Id)!;
    var peer=store.FindCharacter(roles["PeerOne"].Id)!;
    var before=Capture();long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    if(fault)Sql("CREATE TRIGGER social_block_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated social block fixture'");
    CharStore.BlockedAccount? change;
    string reason;
    try{change=store.UpdateBlockList(owner,op,name,region,group,note,out reason);}
    finally{if(fault)Sql("DROP TRIGGER social_block_fault");}
    var after=Capture();
    if((change!=null)!=expectSuccess)throw new InvalidDataException("Unexpected source outcome: "+label+" "+reason);
    byte[]? ack=op==1530?null:change is null?Packets.Fail(20):BlockListPacket.Result(op,change);
    cases.Add(new{Label=label,Opcode=op,Name=name,Region=region,Group=group,Note=note,Now=now,
        Success=change!=null,Fault=fault,Reason=reason,Ack=ack,List=BlockListPacket.List(store.BlockList(owner.AccountId)),
        BlocksPeer=store.BlocksSpeaker(owner,peer),PeerBlocksOwner=store.BlocksSpeaker(peer,owner),
        Before=before,After=after});
}
Case("add",118,"peerone",99,"","",true);
Case("duplicate sibling",118,"PeerTwo",99,"","",false);
Case("self",118,"OwnerTwo",99,"","",false);
Case("missing group",118,"NoGroup",99,"","",false);
Case("ambiguous group",118,"",99,"ambiggroup","",false);
Case("mismatched name and group",118,"PeerOne",99,"othergroup","",false);
Case("note",1530,"",0,"peergroup","保留备注",true);
Case("same note",1530,"",0,"peergroup","保留备注",true);
Case("wrong region",119,"PeerTwo",1,"","",false);
Case("remove via sibling",119,"PeerTwo",0,"","",true);
Case("missing remove",119,"PeerOne",0,"","",false);
Case("add via group",118,"",99,"peergroup","",true);
Case("new note",1530,"",0,"peergroup","新的备注",true);
Case("clear note",1530,"",0,"peergroup","",true);
Case("save fault",118,"OtherOne",99,"","",false,true);
File.WriteAllText(output,JsonSerializer.Serialize(new{Initial=initial,Cases=cases},new JsonSerializerOptions{WriteIndented=true}));
Console.WriteLine("SOCIAL_BLOCK_SOURCE_PASS cases="+cases.Count);
record Physical(long Revision,string Globals,string[] Accounts,string[] Characters);
