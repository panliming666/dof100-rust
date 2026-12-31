using FreshRoot;
using System.Reflection;
using System.Text.Json;

internal static class NativeGrowthEquipPass
{
 internal static void Read(string output)
 {
  var catalog=BattlePassCatalog.Value;
  long seconds=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),day=(seconds+7200)/86400,week=day-day%7;
  CharStore.BattlePassState Fresh()=>new(){AccountId="growth_ticket"};
  CharStore.BattlePassState Current(){var state=Fresh();GameServer.ApplyCommittedPassFact(state,13,0,-1);return state;}
  var variants=new List<(string Name,CharStore.BattlePassState State,int Count)> {
   ("new",Fresh(),2),("same-day",Current(),2),("count-zero",Current(),0),("negative-count",Current(),-1)
  };
  var old=Current();old.Day=day-1;old.LastLoginDay=day-1;variants.Add(("cross-day",old,2));
  old=Current();old.Day=day-8;old.Week=week-7;old.LastLoginDay=day-8;variants.Add(("cross-thursday",old,2));
  old=Current();old.WeeklyAnchor=-1;old.AnchorDay=week-3;old.Week=week-3;old.Day=day-1;old.LastLoginDay=day-1;variants.Add(("legacy-anchor",old,2));
  old=Current();old.AnchorDay=week+14;old.Day=day-1;old.LastLoginDay=day-1;variants.Add(("future-anchor",old,2));
  old=Current();old.Day=day+1;variants.Add(("future-day",old,2));
  old=Current();old.LastLoginDay=day+1;variants.Add(("future-login",old,2));
  old=Current();old.Claimed=new byte[27];variants.Add(("wrong-claimed-size",old,2));
  old=Current();old.Claimed=null!;variants.Add(("null-claimed",old,2));
  old=Current();old.Daily=null!;variants.Add(("null-daily",old,2));
  old=Current();old.Weekly=null!;variants.Add(("null-weekly",old,2));
  old=Current();old.Seasonal=null!;variants.Add(("null-seasonal",old,2));
  old=Current();old.Seasonal.Clear();variants.Add(("empty-seasonal",old,2));
  foreach(var name in new[]{"clamp-required","claimed-row","negative-progress","over-required","duplicate-rows"})
  {
   old=Current();var target=catalog.Missions.First(m=>m.Type==13&&m.Param==-1);
   old.Daily[0]=new(){Id=target.Id,Count=name=="negative-progress"?-5:name=="over-required"?target.Required+5:target.Required-1,Claimed=name=="claimed-row"};
   if(name=="duplicate-rows")old.Weekly[0]=new(){Id=target.Id,Count=-1};
   variants.Add((name,old,2));
  }
  var cases=new List<object>();
  foreach(var variant in variants)
  {
   string before=JsonSerializer.Serialize(variant.State);long beforeSeconds=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
   bool changed=GameServer.ApplyCommittedPassFact(variant.State,13,variant.Count,-1);
   long afterSeconds=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
   cases.Add(new{variant.Name,Before=before,variant.Count,Changed=changed,After=JsonSerializer.Serialize(variant.State),BeforeSeconds=beforeSeconds,AfterSeconds=afterSeconds});
  }
  var byteCases=new List<object>();
  var encoded=Convert.ToBase64String(new byte[28]);
  var byteValues=new List<string?>{null,"",encoded," "+encoded+" ",encoded.Insert(4,"\n"),"?"};
  byteValues.AddRange(new[]{0,9,10,11,12,13,32,0x85,0xa0,0x1680,0x2000,0x2028,0x202f,0x3000}.Select(code=>encoded.Insert(4,((char)code).ToString())));
  foreach(string? value in byteValues)
  {
   string input=JsonSerializer.Serialize(new{AccountId="growth_ticket",Claimed=value});string? error=null,canonical=null;
   try{canonical=JsonSerializer.Serialize(JsonSerializer.Deserialize<CharStore.BattlePassState>(input));}catch(Exception failure){error=failure.GetType().Name;}
   byteCases.Add(new{Input=input,Canonical=canonical,Error=error});
  }
  long[] times=[-62135596800,-86401,-86400,-7201,-7200,-7199,-1,0,1,79199,79200,79201,86400,DateTimeOffset.UtcNow.ToUnixTimeSeconds()];
  var dateMethod=typeof(GameServer).GetMethod("BattlePassDay",BindingFlags.Static|BindingFlags.NonPublic)!;
  Directory.CreateDirectory(Path.GetDirectoryName(Path.GetFullPath(output))!);
  File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit="fd72e69992bcdf9cf46257469944832420df8a28",Host=false,Type=13,
   Production=new{Missions=catalog.Missions.Where(m=>m.Type is 13 or 30 or 60).Select(m=>new{m.Id,m.Required,m.Type,m.Param}).ToArray(),catalog.Daily,catalog.Weekly,catalog.Seasonal,catalog.WeeklyClaimLimit},
   Cases=cases,ByteCases=byteCases,Dates=times.Select(time=>new{Seconds=time,Day=(long)dateMethod.Invoke(null,[time])!}).ToArray()}));
  Console.WriteLine($"CSHARP_FD72_GROWTH_EQUIP_PASS_FACT_PASS cases={cases.Count} bytes={byteCases.Count} dates={times.Length} type=13 host=false no-mysql=true");
 }
}
