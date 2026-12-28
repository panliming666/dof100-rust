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
    string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_chat_source_[0-9]+$"))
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
var owner=store.FindCharacter(roles["OwnerOne"].Id)!;
var sender=store.FindCharacter(roles["PeerOne"].Id)!;
string adventure=store.GetAdventureGroup(sender.AccountId)??"";
const byte Group=99;
void Case(string label,byte mode,string target,byte requestGroup,bool deliver)
{
    string message="私聊测试 "+label;
    using var stream=new MemoryStream();using(var writer=new BinaryWriter(stream,System.Text.Encoding.UTF8,true))
    {
        var header=new byte[7];header[0]=mode;writer.Write(header);
        if(!NativeSocialText.Write(writer,message,255)||!NativeSocialText.Write(writer,target,30))
            throw new InvalidDataException("Source named request text");
        writer.Write(requestGroup);writer.Write((byte)0);
    }
    byte[] body=stream.ToArray();
    var parsed=NativeChat.Read(body)??throw new InvalidDataException("Source named request rejected");
    var incoming=NativeChat.Private(parsed.Mode,0,Group,sender.Name,parsed.Text,NativeChat.AdventureLabel(adventure));
    var echo=parsed.Mode is 1 or 43
        ? NativeChat.Ordinary(3,checked((ushort)sender.Id),Group,sender.Name,NativeChat.PrivateEcho(parsed.Target,parsed.Text))
        : NativeChat.Private(parsed.Mode,0,Group,sender.Name,parsed.Text,NativeChat.AdventureLabel(adventure),owner.Name);
    var unavailable=NativeChat.Private(parsed.Mode==43?(byte)1:parsed.Mode,21,Group,parsed.Target,"","");
    if(incoming==null||echo==null||unavailable==null)throw new InvalidDataException("Source named packet rejected");
    cases.Add(new{Label=label,Body=body,ParsedMode=parsed.Mode,Deliver=deliver,Incoming=incoming,Echo=echo,
        EchoOpcode=parsed.Mode is 1 or 43?12:65,Unavailable=unavailable});
}
Case("role",1,"OwnerOne",99,true);
Case("one-to-one",38,"OwnerOne",0,true);
Case("one-alias",42,"OwnerOne",99,true);
Case("mode43",43,"OwnerOne",99,true);
Case("adventure",68,"ownergroup",99,true);
Case("adventure-alias",70,"ownergroup",0,true);
Case("group-mismatch",38,"OwnerOne",1,false);
Case("missing",1,"Nobody",99,false);
Case("ambiguous",68,"ambiggroup",99,false);
var block=store.UpdateBlockList(owner,118,sender.Name,99,"","",out string reason);
if(block==null||!store.BlocksSpeaker(owner,sender)||store.BlocksSpeaker(sender,owner))
    throw new InvalidDataException("Source directional privacy gate "+reason);
File.WriteAllText(output,JsonSerializer.Serialize(new{Initial=initial,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Cases=cases},new JsonSerializerOptions{WriteIndented=true}));
Console.WriteLine("NAMED_CHAT_SOURCE_PASS cases="+cases.Count);
record Physical(long Revision,string Globals,string[] Accounts,string[] Characters);
