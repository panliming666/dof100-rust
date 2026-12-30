using FreshRoot;
using MySqlConnector;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

internal static class NativeAwakeningTicketStore
{
 internal static void Read(string output)
 {
  string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??"",secret=Environment.GetEnvironmentVariable("CN100_SYNTHETIC_LOGIN_SECRET")??"";
  var options=new MySqlConnectionStringBuilder(connection);
  if(options.Server!="127.0.0.1"||options.Port!=33360||!Regex.IsMatch(options.UserID,"^cn100_audit_[a-f0-9]{12}$")||!Regex.IsMatch(options.Database,"^dnf100_awakening_ticket_source_[0-9]+$")||!Regex.IsMatch(secret,"^[a-f0-9]{32}$"))throw new InvalidDataException("Isolated original awakening ticket store");
  string directory=Path.GetDirectoryName(Path.GetFullPath(output))!;Directory.CreateDirectory(directory);
  var config=new AppConfig();CharStore.InitializeMySql(config);var log=new FileLog(Path.Combine(directory,"awakening-store-log"));var store=new CharStore(config,log,Path.Combine(directory,"awakening-store-world"));
  const string owner="awakening_ticket";
  if(store.Counts()!=(0,0)||!store.CreateAccount(owner,secret))throw new InvalidDataException("Original empty account");
  const BindingFlags hidden=BindingFlags.Static|BindingFlags.Instance|BindingFlags.NonPublic;
  var withInventory=typeof(CharStore).GetMethod("WithInventory",hidden,null,[typeof(string),typeof(List<(int,long,long)>)],null)!;
  var commit=typeof(CharStore).GetMethod("CommitCharacterState",hidden,null,[typeof(CharRow),typeof(string)],null)!;
  var fixedProperty=typeof(CharRow).GetProperty("FixedMaterialRevision",hidden)!;
  using var sql=new MySqlConnection(connection);sql.Open();
  string Physical(){string[] Rows(string query){using var q=new MySqlCommand(query,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}return JsonSerializer.Serialize(new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id"),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id"),World=Rows("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),Documents=Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")});}
  long Revision(){using var q=new MySqlCommand("SELECT revision FROM cn100_world",sql);return Convert.ToInt64(q.ExecuteScalar());}
  int[][] Skills(CharRow row)=>CharStore.GetSkills(row).OrderBy(pair=>pair.Key).Select(pair=>new[]{pair.Key,pair.Value.Level,pair.Value.Slot}).ToArray();
  CharRow Hold(CharRow before,long item,long count,bool legacy)
  {
   var root=JsonNode.Parse(before.StateJson)!.AsObject();
   if(legacy){root["equipment_craft"]=new JsonObject{["65"]=null};root["unsealed"]=new JsonObject{["65"]=null};}
   string state=(string)withInventory.Invoke(null,[root.ToJsonString(),new List<(int,long,long)>{(65,item,count)}])!;
   return(CharRow?)commit.Invoke(store,[before,state])??throw new InvalidDataException("Original held awakening ticket");
  }
  var cases=new List<object>();int prerequisites=0;
  foreach(var pair in CompletionTickets.Active.Where(pair=>pair.Value.Stage is 1 or 2).OrderBy(pair=>pair.Key))foreach(int variant in new[]{0,1})
  {
   int slot=cases.Count;
   // Real creation branch, real EXP grant and (for second awakening) a real
   // first-ticket consumption establish eligibility. Never write grow's stage.
   var created=store.CreateCharacter(owner,$"Awaken{slot:D3}",0,slot,1)??throw new InvalidDataException("Original branch character");
   if(store.AddExp(owner,created.Id,CharStore.TotalExpForLevel(100)).Level!=100)throw new InvalidDataException("Original EXP prerequisite");
   var current=store.FindCharacter(created.Id)!;object? prerequisite=null;
   if(pair.Value.Stage==2)
   {
    var held=Hold(current,10318999,1,false);var profile=AwakeningProfiles.Get(held.Job,CharStore.GetGrowType(held)&15,1);
    var route=AwakeningProfiles.TicketRoute(held,profile);byte grow=(byte)((CharStore.GetGrowType(held)&15)|16);
    var used=store.CommitCompletionTicket(held,65,10318999,route,0,grow);
    if(used.Row==null||CharStore.GetGrowType(used.Row)!=grow)throw new InvalidDataException("Original first-awakening prerequisite");
    prerequisite=new{Before=held,After=used.Row,Route=route,Item=10318999,used.Remaining};current=used.Row;prerequisites++;
   }
   long count=AdventureRules.Product(pair.Key)!=null?1:variant+1;
   var before=Hold(current,pair.Key,count,variant==1);byte oldGrow=CharStore.GetGrowType(before);
   var target=AwakeningProfiles.Get(before.Job,oldGrow&15,pair.Value.Stage);var selectedRoute=AwakeningProfiles.TicketRoute(before,target);
   if(target==null||target.Quests.Length==0||selectedRoute.Length==0||before.Level<target.MinLevel)throw new InvalidDataException("Original profile qualification");
   byte nextGrow=(byte)((oldGrow&15)|(pair.Value.Stage<<4));long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),revision=Revision();string physical=Physical();
   var result=store.CommitCompletionTicket(before,65,pair.Key,selectedRoute,0,nextGrow);
   if(result.Row==null||result.Remaining!=count-1||Revision()!=revision+1||CharStore.GetGrowType(result.Row)!=nextGrow||!selectedRoute.All(q=>CharStore.GetCompletedQuests(result.Row).Contains(q)))throw new InvalidDataException("Original awakening commit");
   cases.Add(new{Item=pair.Key,Variant=variant,Count=count,Slot=65,Now=now,Before=before,After=result.Row,BeforePhysical=physical,AfterPhysical=Physical(),Route=selectedRoute,OldGrow=oldGrow,NextGrow=nextGrow,result.Remaining,FixedRevision=fixedProperty.GetValue(before),Prerequisite=prerequisite,SkillsBefore=Skills(before),SkillsAfter=Skills(result.Row)});
   Console.WriteLine($"AWAKENING_TICKET_STORE_CASE index={cases.Count-1} stage={pair.Value.Stage} saved=true");
  }
  if(cases.Count!=18||prerequisites!=10)throw new InvalidDataException("Original finite awakening coverage");
  File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit="fd72e69992bcdf9cf46257469944832420df8a28",Host=false,Store=true,Cases=cases,PrerequisiteSaves=prerequisites}));
  Console.WriteLine("CSHARP_FD72_AWAKENING_TICKET_STORE_PASS rules=9 cases=18 saves=18 first-prerequisites=10 host=false");
 }
}
