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
var dbUser=Environment.GetEnvironmentVariable("CN100_DB_USER")??throw new InvalidOperationException("Temporary database identity required");
if(!Regex.IsMatch(dbUser,"^audit_[a-f0-9]{12}$")||options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=dbUser||
    !Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$"))throw new InvalidOperationException("Dedicated source DB");
var dir=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;Directory.CreateDirectory(dir);
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(config,log,Path.Combine(dir,"source-world"));
var owner=Environment.GetEnvironmentVariable("MEDAL_GEM_ORDINARY_TEST_OWNER")??throw new InvalidOperationException("Temporary game identity required");
var gamePassword=Environment.GetEnvironmentVariable("MEDAL_GEM_ORDINARY_TEST_PASSWORD")??throw new InvalidOperationException("Temporary game credential required");
if(!Regex.IsMatch(owner,"^gem_[a-f0-9]{12}$")||!Regex.IsMatch(gamePassword,"^[a-f0-9]{48}$")||store.Counts()!=(0,0)||!store.CreateAccount(owner,gamePassword))throw new InvalidOperationException("Fresh source DB or temporary credential rejected");
var roles=new[]{store.CreateCharacter(owner,"守护",0,0,0)!,store.CreateCharacter(owner,"门槛",0,1,0)!};
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;


using var sql=new MySqlConnection(connection);sql.Open();
string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
void Sql(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}
object Snapshot()=>new{
    Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value").Select(s=>JsonNode.Parse(s)).ToArray(),
    Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value").Select(s=>JsonNode.Parse(s)).ToArray(),
    Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),
    Globals=JsonNode.Parse(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"))
};
string Physical()=>JsonSerializer.Serialize(new{
    Account=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value"),
    Roles=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value"),
    World=Rows("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),
    Documents=Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")
});
long Revision()=>long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1"));
var medal=100380017u;
for(int i=0;i<roles.Length;i++){
    var current=store.SetLevel(owner,roles[i].Id,100)!;
    var state=JsonNode.Parse(current.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray(3181);state["completed_quests"]=new JsonArray();
    state["gold"]=12345;
    state["equipment"]=new JsonArray(new JsonArray(32,medal));
    state["inventory"]=new JsonArray(new JsonArray(121,10319635,2));
    var craft=new CharStore.CraftState(medal,Upgrade:5,Gems:"0000000000000000");
    state["equipment_craft"]=new JsonObject{["65568"]=JsonSerializer.SerializeToNode(craft)};
    var bag=new List<CharStore.MedalItem>();
    if(i==0){
        bag.Add(new(56,90000,2));bag.Add(new(57,90010,1));bag.Add(new(58,90020,1));bag.Add(new(59,90030,2));bag.Add(new(60,90001,1));
    }else bag.Add(new(57,90010,1));
    state["medal_inventory"]=JsonSerializer.SerializeToNode(bag);
    if(commit.Invoke(store,[store.FindCharacter(current.Id)!,state.ToJsonString()])==null)throw new InvalidOperationException("Source seed "+i);
}
var initial=Snapshot();long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
var steps=new List<object>();int commits=0;
var host=new GameServer(config,store,log,new AuthPending());
var inventory=typeof(GameServer).GetMethod("MedalInventory",BindingFlags.Static|BindingFlags.NonPublic)!;
var craftProjection=typeof(GameServer).GetMethod("ProjectCraftPacket",Private)!;
void Step(string name,int role,uint target,ushort material,uint gem,byte socket,bool saved=false,bool sqlFault=false){
    var before=Snapshot();var physical=Physical();var revision=Revision();
    var previous=store.FindCharacter(roles[role].Id)!;
    if(sqlFault)Sql("CREATE TRIGGER medal_gem_ordinary_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated pearl transaction failure'");
    CharRow? after;
    try{after=store.AttachGem(previous,target,material,gem,socket);}finally{if(sqlFault)Sql("DROP TRIGGER medal_gem_ordinary_fault");}
    if((after!=null)!=saved)throw new InvalidOperationException("Source guardian pearl result "+name);
    byte[]? bagPacket=null,wornPacket=null;
    if(saved){
        if(Revision()!=revision+1 || CharStore.GetGold(previous)!=CharStore.GetGold(after!))throw new InvalidOperationException("Source one atomic commit "+name);
        var old=CharStore.GetCraftState(previous)[65568];var next=CharStore.GetCraftState(after!)[65568];
        var expected=Convert.FromHexString(old.Gems);
        if(BitConverter.ToInt16(expected,socket*2)!=0)throw new InvalidOperationException("Target not already empty");
        BitConverter.GetBytes(checked((short)(gem-89999))).CopyTo(expected,socket*2);
        if(next.Gems!=Convert.ToHexString(expected)||(next with{Gems=old.Gems})!=old)throw new InvalidOperationException("Source original medal attributes "+name);
        var spent=CharStore.GetMedals(previous).Where(v=>v.Slot==material&&v.Item==gem).Sum(v=>v.Count)-
            CharStore.GetMedals(after!).Where(v=>v.Slot==material&&v.Item==gem).Sum(v=>v.Count);
        if(spent!=1 || !CharStore.GetEquipment(previous).SequenceEqual(CharStore.GetEquipment(after!)) || !CharStore.GetInventory(previous).SequenceEqual(CharStore.GetInventory(after!)))
            throw new InvalidOperationException("Source pearl/gear conservation "+name);
        bagPacket=(byte[])inventory.Invoke(null,[after])!;
        var session=new GameSession{Authed=true,Account=owner,Selected=after,Roster=store.ListCharacters(owner),Phase="Town",Town=38,Area=1,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
        wornPacket=(byte[])craftProjection.Invoke(host,[session,(byte)0,(ushort)14,Packets.WornUpdate14(32,32,target)])!;
        commits++;
    }else if(Physical()!=physical)throw new InvalidOperationException("Source rejected pearl changed state "+name);
    steps.Add(new{Name=name,Role=role,Medal=target,Material=material,Gem=gem,Socket=socket,Before=before,After=Snapshot(),Saved=saved,SqlFault=sqlFault,BagPacket=bagPacket,WornPacket=wornPacket});
}
Step("not-current-worn-medal",0,100380018,56,90000,0);
Step("source-slot-outside-dedicated-bag",0,medal,55,90000,0);
Step("wrong-existing-source-template",0,medal,56,90010,0);
Step("out-of-range-hole",0,medal,56,90000,4);
Step("unknown-pearl",0,medal,56,80000,0);
Step("normal-first-empty-hole",0,medal,56,90000,0,true);
Step("same-pearl-replay",0,medal,56,90000,0);
Step("same-attribute-different-pearl",0,medal,60,90001,1);
Step("source-sql-fault",0,medal,57,90010,1,sqlFault:true);
Step("normal-second-empty-hole-retry",0,medal,57,90010,1,true);
Step("normal-third-empty-hole",0,medal,58,90020,2,true);
Step("normal-fourth-empty-hole",0,medal,59,90030,3,true);
Step("different-role-missing-actual-pearl",1,medal,56,90000,0);
var final=Snapshot();
var medals=MedalDaphne.Data.Value.Flags.Where(v=>!v.Value && v.Key>=100380017 && v.Key<=100380063).Select(v=>v.Key).Order().ToArray();
var gems=MedalDaphne.Data.Value.Gems.Where(v=>v.Value.Medals.Length==0 && v.Key>=90000 && v.Key<=122766).ToDictionary(v=>v.Key,v=>v.Value.Attributes);
if(medals.Length!=47 || gems.Count!=52 || medals.Any(id=>ModCatalog.Flag(id)!=null)||gems.Any(v=>FestivalSupplies.EventOf(v.Key)!=0 || CharStore.VoucherDays(v.Key)!=0))throw new InvalidOperationException("Original ordinary medal and gem source rules changed");
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Now=now,Steps=steps,Commits=commits,Final=final,Medals=medals,Gems=gems}));
Console.WriteLine($"CSHARP_MEDAL_GEM_ORDINARY_PASS steps={steps.Count} commits={commits} medals={medals.Length} gems={gems.Count}");
