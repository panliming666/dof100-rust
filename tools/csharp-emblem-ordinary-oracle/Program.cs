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
var owner=Environment.GetEnvironmentVariable("EMBLEM_ORDINARY_TEST_OWNER")??throw new InvalidOperationException("Temporary game identity required");
var gamePassword=Environment.GetEnvironmentVariable("EMBLEM_ORDINARY_TEST_PASSWORD")??throw new InvalidOperationException("Temporary game credential required");
if(!Regex.IsMatch(owner,"^emb_[a-f0-9]{12}$")||!Regex.IsMatch(gamePassword,"^[a-f0-9]{48}$")||store.Counts()!=(0,0)||!store.CreateAccount(owner,gamePassword))throw new InvalidOperationException("Fresh source DB or temporary credential rejected");
var roles=new[]{store.CreateCharacter(owner,"徽章",0,0,0)!,store.CreateCharacter(owner,"门槛",0,1,0)!};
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
var gear=new uint[]{100150003,100050017,100200003,100100003,100250003,100330488,100350006,100300001,100310001,100320002};
var badge=new uint[]{2051,2052,2050,2052,2053,2054,2054,2051,2053,2050};
for(int i=0;i<roles.Length;i++){
    var current=store.SetLevel(owner,roles[i].Id,100)!;
    var state=JsonNode.Parse(current.StateJson)!.AsObject();
    state["tutorial_finished"]=true;
    state["accepted_quests"]=new JsonArray(3181);
    state["completed_quests"]=new JsonArray();
    state["gold"]=12345;
    var inv=new JsonArray();var craft=new JsonObject();var dur=new JsonObject();
    void Add(int slot,uint item,uint[]? emblems){
      inv.Add(new JsonArray(slot,item,1));
      craft[slot.ToString()]=JsonSerializer.SerializeToNode(new CharStore.CraftState(item,Upgrade:7,Quality:66,Emblems:emblems));
      dur[slot.ToString()]=Math.Max(0,RepairCatalog.MaxDurability(checked((int)item))-1);
    }
    void Material(int slot,long item,int count)=>inv.Add(new JsonArray(slot,item,count));
    if(i==0){
      for(int k=0;k<gear.Length;k++){
        var colors=MedalDaphne.Data.Value.Sockets[EquipmentAdjustments.Part(gear[k])];
        if(EquipmentMetadata.Rarity(gear[k])<2||!MedalDaphne.Data.Value.Emblems[badge[k]].Contains(colors[0]))throw new InvalidOperationException("Gear and emblem source rule");
        Add(9+k,gear[k],Enumerable.Repeat(uint.MaxValue,colors.Length).ToArray());
      }
      Add(19,gear[1],null);Add(20,gear[1],[uint.MaxValue,uint.MaxValue]);Add(21,gear[1],[uint.MaxValue,uint.MaxValue]);
      Material(289,2050,6);Material(290,2051,6);Material(291,2052,6);Material(292,2053,6);Material(293,2054,6);Material(294,2052,1);Material(295,2052,2);
      state["inventory_locks"]=new JsonObject{["20"]=true,["295"]=true};
    }else{Add(9,gear[1],[uint.MaxValue,uint.MaxValue]);Material(289,2050,1);}
    state["inventory"]=inv;state["equipment_craft"]=craft;state["durability"]=dur;
    if(commit.Invoke(store,[store.FindCharacter(current.Id)!,state.ToJsonString()])==null)throw new InvalidOperationException("Source seed "+i);
}
var initial=Snapshot();long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
var steps=new List<object>();int commits=0;
(ushort Slot,uint Item,byte Socket) E(int slot,uint item,int socket)=>((ushort)slot,item,(byte)socket);
void Step(string name,int role,ushort target,uint targetItem,(ushort Slot,uint Item,byte Socket)[] entries,bool saved=false,bool sqlFault=false){
    var before=Snapshot();var physical=Physical();var revision=Revision();
    var previous=store.FindCharacter(roles[role].Id)!;
    if(sqlFault)Sql("CREATE TRIGGER emblem_ordinary_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated badge transaction failure'");
    CharRow? after;
    try{after=store.EquipmentSockets(previous,target,targetItem,0,entries);}finally{if(sqlFault)Sql("DROP TRIGGER emblem_ordinary_fault");}
    if((after!=null)!=saved)throw new InvalidOperationException("Source badge result "+name);
    if(saved){
        if(Revision()!=revision+1 || CharStore.GetGold(previous)!=CharStore.GetGold(after!))throw new InvalidOperationException("Source one atomic commit "+name);
        var old=CharStore.GetCraftState(previous)[target];var next=CharStore.GetCraftState(after!)[target];
        var expected=old.Emblems!.ToArray();
        foreach(var entry in entries){if(expected[entry.Socket]!=uint.MaxValue)throw new InvalidOperationException("Not an opened empty socket");expected[entry.Socket]=entry.Item;}
        if(!next.Emblems!.SequenceEqual(expected) || (next with{Emblems=old.Emblems})!=old)throw new InvalidOperationException("Source non-socket attributes changed "+name);
        foreach(var group in entries.GroupBy(e=>(e.Slot,e.Item))){
            var count=CharStore.GetInventory(previous).Where(v=>v.Slot==group.Key.Slot&&v.ItemId==group.Key.Item).Sum(v=>v.Count)-
                CharStore.GetInventory(after!).Where(v=>v.Slot==group.Key.Slot&&v.ItemId==group.Key.Item).Sum(v=>v.Count);
            if(count!=group.Count())throw new InvalidOperationException("Source stack debit "+name);
        }
        commits++;
    }else if(Physical()!=physical)throw new InvalidOperationException("Source rejected badge changed state "+name);
    steps.Add(new{Name=name,Role=role,Target=target,TargetItem=targetItem,Entries=entries.Select(e=>new{e.Slot,e.Item,e.Socket}),Before=before,After=Snapshot(),Saved=saved,SqlFault=sqlFault});
}
Step("wrong-color",0,10,gear[1],[E(289,2050,0)]);
Step("missing-open-sockets",0,19,gear[1],[E(291,2052,0)]);
Step("locked-target",0,20,gear[1],[E(291,2052,0)]);
Step("locked-material",0,10,gear[1],[E(295,2052,0)]);
Step("duplicate-hole",0,10,gear[1],[E(291,2052,0),E(291,2052,0)]);
Step("out-of-range-hole",0,10,gear[1],[E(291,2052,2)]);
Step("combined-stack-insufficient",0,10,gear[1],[E(294,2052,0),E(294,2052,1)]);
Step("wrong-existing-template",0,10,gear[0],[E(291,2052,0)]);
Step("wrong-source-template",0,10,gear[1],[E(289,2052,0)]);
for(int k=0;k<gear.Length;k++){
   var sourceSlot=badge[k] switch{2050=>289,2051=>290,2052=>291,2053=>292,2054=>293,_=>throw new InvalidOperationException()};
   var entries=k==1?new[]{E(sourceSlot,badge[k],0),E(sourceSlot,badge[k],1)}:new[]{E(sourceSlot,badge[k],0)};
   if(k==3)Step("source-sql-fault",0,(ushort)(9+k),gear[k],entries,sqlFault:true);
   Step("normal-part-"+k,0,(ushort)(9+k),gear[k],entries,true);
}
Step("repeat-existing-badge",0,10,gear[1],[E(291,2052,0)]);
Step("other-role-material-not-present",1,9,gear[1],[E(291,2052,0)]);
var final=Snapshot();
var emblems=MedalDaphne.Data.Value.Emblems.Where(v=>v.Key<3000000).ToDictionary(v=>v.Key,v=>v.Value);
if(emblems.Count!=558||emblems.Any(v=>FestivalSupplies.EventOf(v.Key)!=0 || CharStore.VoucherDays(v.Key)!=0 ))throw new InvalidOperationException("Ordinary badge family not fully proved");
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Now=now,Steps=steps,Commits=commits,Final=final,Emblems=emblems}));
Console.WriteLine($"CSHARP_EMBLEM_ORDINARY_PASS steps={steps.Count} commits={commits} parts=10");
