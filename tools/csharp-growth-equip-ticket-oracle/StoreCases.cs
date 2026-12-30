using FreshRoot;
using MySqlConnector;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

internal static class NativeGrowthEquipStore
{
 internal static void Read(string output,bool passEnabled=false)
 {
  string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??"",secret=Environment.GetEnvironmentVariable("CN100_SYNTHETIC_LOGIN_SECRET")??"";
  var options=new MySqlConnectionStringBuilder(connection);
  if(options.Server!="127.0.0.1"||options.Port!=33360||!Regex.IsMatch(options.UserID,"^cn100_audit_[a-f0-9]{12}$")||!Regex.IsMatch(options.Database,"^dnf100_growth_equip_source_[0-9]+$")||!Regex.IsMatch(secret,"^[a-f0-9]{32}$"))throw new InvalidDataException("Isolated original ticket store");
  string directory=Path.GetDirectoryName(Path.GetFullPath(output))!;Directory.CreateDirectory(directory);
  var config=new AppConfig();CharStore.InitializeMySql(config);var log=new FileLog(Path.Combine(directory,"growth-store-log"));var store=new CharStore(config,log,Path.Combine(directory,"growth-store-world"));
  if(store.Counts()!=(0,0)||!store.CreateAccount("growth_ticket",secret))throw new InvalidDataException("Empty original ticket account");
  var created=store.CreateCharacter("growth_ticket","EquipTicket",0,0,0)??throw new InvalidDataException("Original ticket role");
  var level=store.AddExp(created.AccountId,created.Id,CharStore.TotalExpForLevel(100));
  if(level.Level!=100)throw new InvalidDataException("Original AddExp level prerequisite");
  var baseline=store.FindCharacter(created.Id)!;
  if(passEnabled)
  {
   var control=store.ActivitySwitches;var settings=control.Read();
   control.Update(settings.Revision,true,[new ActivityControl.Entry(2520,"阿拉德探险记",true)]);
   if(!store.ActivitySwitches.Enabled(2520))throw new InvalidDataException("Original activity management save");
  }
  const BindingFlags hidden=BindingFlags.Static|BindingFlags.Instance|BindingFlags.NonPublic;
  var withInventory=typeof(CharStore).GetMethod("WithInventory",hidden,null,[typeof(string),typeof(List<(int,long,long)>)],null)!;
  var commit=typeof(CharStore).GetMethod("CommitCharacterState",hidden,null,[typeof(CharRow),typeof(string)],null)!;
  var fixedProperty=typeof(CharRow).GetProperty("FixedMaterialRevision",hidden)!;
  using var sql=new MySqlConnection(connection);sql.Open();
  string Physical(){string[] Rows(string query){using var q=new MySqlCommand(query,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}return JsonSerializer.Serialize(new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id"),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id"),World=Rows("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),Documents=Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")});}
  long Revision(){using var q=new MySqlCommand("SELECT revision FROM cn100_world",sql);return Convert.ToInt64(q.ExecuteScalar());}
  CharRow Archive(long item,long count)
  {
   var rule=CompletionTickets.Active[item];var root=JsonNode.Parse(baseline.StateJson)!.AsObject();root["completed_quests"]=new JsonArray(3145,3145);root["accepted_quests"]=new JsonArray(rule.Quests[0],rule.Quests[0],rule.Quests[1],999u,999u);
   root["equipment_craft"]=new JsonObject{["65"]=null};root["unsealed"]=new JsonObject{["65"]=null};
   string held=(string)withInventory.Invoke(null,[root.ToJsonString(),new List<(int,long,long)>{(65,item,count)}])!;
   return(CharRow?)commit.Invoke(store,[store.FindCharacter(created.Id)!,held])??throw new InvalidDataException("Original held ticket archive");
  }
  var cases=new List<object>();var failures=new List<object>();
  if(passEnabled)
  {
   long day=(DateTimeOffset.UtcNow.ToUnixTimeSeconds()+7200)/86400,week=day-day%7;
   // A persisted older-season Thursday anchor is a valid original state.
   // Let the original refresher choose all rows; do not manufacture a mission.
   int rounds=Enumerable.Range(0,127).First(n=>BattlePassCatalog.Value.Daily[(int)((day-week+7L*n)%127)].Contains(10));
   var pass=new CharStore.BattlePassState{AccountId=created.AccountId,AnchorDay=week-7L*rounds,WeeklyAnchor=week-7L*rounds};
   typeof(GameServer).GetMethod("BattlePassRefresh",hidden)!.Invoke(null,[pass]);
   if(!pass.Daily.Any(row=>row.Id==10&&!row.Ready&&!row.Claimed)||store.SaveBattlePass(store.FindCharacter(created.Id)!,pass)==null)throw new InvalidDataException("Original saved legacy rotation");
   var before=Archive(10158900,1);string physicalBefore=Physical(),cached=JsonSerializer.Serialize(store.GetBattlePass(created.AccountId));long revision=Revision(),now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
   using(var command=new MySqlCommand("CREATE TRIGGER growth_ticket_deny BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic completion-ticket rollback'",sql))command.ExecuteNonQuery();
   (CharRow Row,long Remaining) rejected;
   try{var rule=CompletionTickets.Active[10158900];rejected=store.CommitCompletionTicket(before,65,10158900,rule.Quests,rule.SlotBit,null);}
   finally{using var command=new MySqlCommand("DROP TRIGGER growth_ticket_deny",sql);command.ExecuteNonQuery();}
   if(rejected.Row!=null||Revision()!=revision||Physical()!=physicalBefore||JsonSerializer.Serialize(store.GetBattlePass(created.AccountId))!=cached)throw new InvalidDataException("Original staged pass and character rollback");
   failures.Add(new{Name="sql-rejected",Before=before,BeforePhysical=physicalBefore,AfterPhysical=Physical(),Now=now,Item=10158900,Slot=65,FixedRevision=fixedProperty.GetValue(before),CachedPassBefore=cached,CachedPassAfter=JsonSerializer.Serialize(store.GetBattlePass(created.AccountId))});
  }
  foreach(var entry in CompletionTickets.Active.Where(pair=>pair.Value.Stage==0&&pair.Value.SlotBit!=0).OrderBy(pair=>pair.Key))foreach(int profile in new[]{0,1})
  {
   long count=AdventureRules.Product(entry.Key)!=null?1:profile+1;
   var before=Archive(entry.Key,count);
   string physicalBefore=Physical();long revision=Revision(),now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
   var next=store.CommitCompletionTicket(before,65,entry.Key,entry.Value.Quests,entry.Value.SlotBit,null);
   if(next.Row==null||next.Remaining!=count-1||Revision()!=revision+1)throw new InvalidDataException("Original slot-ticket commit");
   if(!entry.Value.Quests.All(q=>CharStore.GetCompletedQuests(next.Row).Contains(q))||(CharStore.GetEquipSlotStat(next.Row)&entry.Value.SlotBit)==0)throw new InvalidDataException("Original quest and slot receipts");
   cases.Add(new{Item=entry.Key,Profile=profile,Count=count,Now=now,Slot=65,Before=before,BeforePhysical=physicalBefore,After=next.Row,AfterPhysical=Physical(),next.Remaining,FixedRevision=fixedProperty.GetValue(before),ExpectedConsumed=1});
   Console.WriteLine($"GROWTH_EQUIP_STORE_CASE index={cases.Count-1} saved=true");
  }
  File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit="fd72e69992bcdf9cf46257469944832420df8a28",Host=false,Store=true,PassEnabled=passEnabled,Cases=cases,Failures=failures}));
  Console.WriteLine(passEnabled?"CSHARP_FD72_GROWTH_EQUIP_PASS_STORE_PASS rules=17 cases=34 saves=34 rollback=1 atomic=true host=false":"CSHARP_FD72_GROWTH_EQUIP_TICKET_STORE_PASS rules=17 cases=34 saves=34 host=false");
 }
}
