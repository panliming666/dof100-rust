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
    string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_friends_source_[0-9]+$"))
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
    ("privacy_other","othergroup",new[]{"OtherOne"})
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
void Case(string label,ushort opcode,string name,bool expectSuccess,ushort slot=0,byte group=99,bool malformed=false,bool fault=false)
{
    var row=store.FindCharacter(roles[slot==0?"OwnerOne":"OwnerTwo"].Id)!;
    byte[] request;
    using(var buffer=new MemoryStream())
    {
        using var writer=new BinaryWriter(buffer,System.Text.Encoding.UTF8,true);
        if(opcode==290)writer.Write((ushort)0);
        writer.Write(group);
        if(!NativeSocialText.Write(writer,name,30))throw new InvalidDataException("Source target name");
        writer.Write(malformed?(byte)1:(byte)0);writer.Flush();
        request=buffer.ToArray();
    }
    var before=Capture();var target=RoleFriendPackets.Read(opcode,request,99);
    if(fault)Sql("CREATE TRIGGER role_friend_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated friend save fault'");
    CharRow? saved;
    try{saved=target==null?null:store.ChangeRoleFriend(row,target,opcode==290);}
    finally{if(fault)Sql("DROP TRIGGER role_friend_fault");}
    if((saved!=null)!=expectSuccess)throw new InvalidDataException("Unexpected source friend case "+label);
    var after=Capture();row=store.FindCharacter(row.Id)!;
    var friends=store.RoleFriends(row);
    cases.Add(new{Label=label,Opcode=opcode,Slot=slot,RoleId=row.Id,Request=request,Success=saved!=null,Fault=fault,
        Ack=saved!=null?Packets.Ack():Packets.Fail(21),ListOffline=RoleFriendPackets.List(friends,99,_=>null),
        ListPeerOnline=RoleFriendPackets.List(friends,99,friend=>friend.Id==roles["PeerOne"].Id?((byte)99,(ushort)14):null),
        Before=before,After=after});
}
Case("add",290,"PeerOne",true);
Case("duplicate",290,"PeerOne",true);
Case("remove absent existing role",291,"OtherOne",true);
Case("self",290,"OwnerOne",false);
Case("missing",290,"UnknownFriend",false);
Case("ordinal case",290,"peerone",false);
Case("add second",290,"OtherOne",true);
Case("remove second",291,"OtherOne",true);
Case("remove second again",291,"OtherOne",true);
Case("invalid group",290,"OtherOne",false,group:1);
Case("invalid trailing field",290,"OtherOne",false,malformed:true);
Case("save fault",290,"OtherOne",false,fault:true);
Case("sibling add",290,"PeerTwo",true,slot:1);
Case("sibling duplicate",290,"PeerTwo",true,slot:1);
File.WriteAllText(output,JsonSerializer.Serialize(new{Initial=initial,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Cases=cases},new JsonSerializerOptions{WriteIndented=true}));
Console.WriteLine("ROLE_FRIEND_SOURCE_PASS cases="+cases.Count);
record Physical(long Revision,string Globals,string[] Accounts,string[] Characters);
