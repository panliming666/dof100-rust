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
var owner=Environment.GetEnvironmentVariable("MEDAL_MOVES_ORDINARY_TEST_OWNER")??throw new InvalidOperationException("Temporary game identity required");
var gamePassword=Environment.GetEnvironmentVariable("MEDAL_MOVES_ORDINARY_TEST_PASSWORD")??throw new InvalidOperationException("Temporary game credential required");
if(!Regex.IsMatch(owner,"^mmv_[a-f0-9]{12}$")||!Regex.IsMatch(gamePassword,"^[a-f0-9]{48}$")||store.Counts()!=(0,0)||!store.CreateAccount(owner,gamePassword))throw new InvalidOperationException("Fresh source DB or temporary credential rejected");
var roles=new[]{store.CreateCharacter(owner,"勋章",0,0,0)!,store.CreateCharacter(owner,"门槛",0,1,0)!};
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
    var craft=new CharStore.CraftState(medal,Upgrade:6,Gems:"0100000000000000");
    state["equipment_craft"]=new JsonObject{["65568"]=JsonSerializer.SerializeToNode(craft)};
    var bag=new List<CharStore.MedalItem>();
    if(i==0){
        bag.Add(new(0,medal,1,"0B00000000000000",3));bag.Add(new(1,medal,1,"",1));
        bag.Add(new(2,100380018,1,"1500000000000000",7));
        bag.Add(new(56,90000,3));bag.Add(new(57,90000,5));
    }else bag.Add(new(57,90010,1));
    state["medal_inventory"]=JsonSerializer.SerializeToNode(bag);
    if(commit.Invoke(store,[store.FindCharacter(current.Id)!,state.ToJsonString()])==null)throw new InvalidOperationException("Source seed "+i);
}
var initial=Snapshot();long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
var steps=new List<object>();int commits=0;
var host=new GameServer(config,store,log,new AuthPending());
var inventory=typeof(GameServer).GetMethod("MedalInventory",BindingFlags.Static|BindingFlags.NonPublic)!;
var craftProjection=typeof(GameServer).GetMethod("ProjectCraftPacket",Private)!;
bool Worn(byte list)=>list is 3 or 17;
string[] Assets(CharRow row){
    var bag=CharStore.GetMedals(row).Select(v=>$"{v.Item}:{v.Count}:{v.Gems}:{v.Upgrade}").ToList();
    var worn=CharStore.GetEquipment(row).FirstOrDefault(v=>v.EquipSlot==32);
    if(worn.ItemId!=0){var craft=CharStore.GetCraftState(row)[65568];bag.Add($"{worn.ItemId}:1:{craft.Gems}:{craft.Upgrade}");}
    return bag.Order().ToArray();
}
void Step(string name,int role,byte from,ushort sourceSlot,uint first,byte to,ushort destination,uint second,bool saved=false,bool sqlFault=false){
    var before=Snapshot();var physical=Physical();var revision=Revision();
    var previous=store.FindCharacter(roles[role].Id)!;
    if(sqlFault)Sql("CREATE TRIGGER medal_moves_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated medal relocation failure'");
    CharRow? after;
    try{after=store.MoveMedal(previous,from==17?(byte)3:from,sourceSlot,to==17?(byte)3:to,destination);}finally{if(sqlFault)Sql("DROP TRIGGER medal_moves_fault");}
    if((after!=null)!=saved)throw new InvalidOperationException("Source medal movement result "+name);
    byte[]? bagPacket=null,wornPacket=null,ack=null;
    if(saved){
        if(Revision()!=revision+1 || CharStore.GetGold(previous)!=CharStore.GetGold(after!))throw new InvalidOperationException("Source one atomic commit "+name);
        if(!Assets(previous).SequenceEqual(Assets(after!)) || !CharStore.GetInventory(previous).SequenceEqual(CharStore.GetInventory(after!)))
            throw new InvalidOperationException("Source exact original inventory instance conservation "+name);
        var dst=destination;
        if(dst==ushort.MaxValue)dst=Worn(to)?(ushort)32:(ushort)CharStore.GetMedals(after!).First(v=>CharStore.GetMedals(previous).All(o=>o.Slot!=v.Slot)).Slot;
        var session=new GameSession{Authed=true,Account=owner,Selected=after,Roster=store.ListCharacters(owner),Phase="Town",Town=38,Area=1,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
        bagPacket=(byte[])inventory.Invoke(null,[after])!;
        ack=Packets.MoveItemspaceAck(from,sourceSlot,1,to,dst);
        if(from!=38||to!=38){
            var actual=CharStore.GetEquipment(after!).FirstOrDefault(v=>v.EquipSlot==32).ItemId;
            byte[] raw=actual>0?Packets.WornUpdate14(32,32,actual,CharStore.GetUnsealed(after!),CharStore.GetDurability(after!)):Packets.WornUpdate14(32,32,0,null);
            wornPacket=(byte[])craftProjection.Invoke(host,[session,(byte)0,(ushort)14,raw])!;
        }
        commits++;
    }else if(Physical()!=physical)throw new InvalidOperationException("Source rejected medal movement changed state "+name);
    steps.Add(new{Name=name,Role=role,From=from,Source=sourceSlot,First=first,To=to,Target=destination,Second=second,Before=before,After=Snapshot(),Saved=saved,SqlFault=sqlFault,BagPacket=bagPacket,WornPacket=wornPacket,Ack=ack});
}
Step("same-cell",0,38,0,medal,38,0,medal);
Step("empty-source",0,38,5,medal,38,6,0);
Step("cross-category",0,38,0,medal,38,56,90000);
Step("pearl-cannot-wear",0,38,56,90000,3,32,medal);
Step("invalid-body-slot",0,38,0,medal,3,31,0);
Step("occupied-unequip-destination",0,3,32,medal,38,0,medal);
Step("same-template-distinct-medal-swap",0,38,0,medal,38,1,medal,true);
Step("same-template-separate-pearl-stacks",0,38,56,90000,38,57,90000,true);
Step("pearl-stack-relocation",0,38,56,90000,38,58,0,true);
Step("medal-empty-cell-relocation",0,38,0,medal,38,3,0,true);
Step("wear-swap-existing-medal",0,38,1,medal,3,32,medal,true);
Step("sql-fault-automatic-unequip",0,17,32,medal,38,ushort.MaxValue,0,sqlFault:true);
Step("automatic-unequip-retry",0,17,32,medal,38,ushort.MaxValue,0,true);
Step("automatic-wear-existing-medal",0,38,3,medal,17,ushort.MaxValue,0,true);
Step("explicit-unequip",0,3,32,medal,38,4,0,true);
Step("explicit-wear-original-medal",0,38,2,100380018,3,32,0,true);
Step("other-character-no-source-item",1,38,0,medal,38,1,0);
var final=Snapshot();
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Now=now,Steps=steps,Commits=commits,Final=final}));
Console.WriteLine($"CSHARP_MEDAL_MOVES_ORDINARY_PASS steps={steps.Count} commits={commits}");
