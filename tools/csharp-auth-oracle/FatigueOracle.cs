using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

internal static class NativeFatigueOracle
{
    internal static uint[] DailyIds() => Enumerable.Range(0,65536).Select(i=>(uint)i).Where(EpicQuests.IsDaily).ToArray();
    internal static object[] Read()
    {
        var cases=new List<object>();
        var times=new[]{"2026-12-26T21:59:59Z","2026-12-26T22:00:00Z","2026-12-27T00:00:00Z","2026-12-27T22:00:00Z"};
        for(int profile=0;profile<13;profile++) foreach(string time in times){
            var now=DateTimeOffset.Parse(time,System.Globalization.CultureInfo.InvariantCulture);
            var state=JsonNode.Parse("""{"fatigue":12,"fatigue_limit":156,"fatigue_day":"20261227","completed_quests":[3145,6051,2901,6051,999999,"6051",true],"unknown":{"keep":[1,2]}}""")!.AsObject();
            switch(profile){
                case 0:break;
                case 1:state["quest_daily_day"]="20261226";break;
                case 2:state["quest_daily_day"]="20261228";break;
                case 3:state.Remove("fatigue_day");break;
                case 4:state.Remove("fatigue_day");state.Remove("fatigue");break;
                case 5:state["quest_daily_day"]="20261225";state["completed_quests"]=new JsonArray(3145,3146);break;
                case 6:state["quest_daily_day"]="20261225";state.Remove("completed_quests");break;
                case 7:state["fatigue_limit"]=-1;break;
                case 8:state["fatigue_limit"]=70000;break;
                case 9:state["fatigue_day"]="20261226";state["solo_black_diamond"]=JsonNode.Parse("""{"extra":32,"baseLeft":8,"keep":9}""");state["gm_room_fatigue"]=JsonNode.Parse("""{"extra":20,"baseLeft":3,"spentAboveLimit":4}""");break;
                case 10:state["fatigue_day"]="20261226";state["solo_black_diamond"]=JsonNode.Parse("""{"unused":22}""");state["gm_room_fatigue"]=JsonNode.Parse("""{"extra":0,"spentAboveLimit":4}""");break;
                case 11:state["completed_quests"]=new JsonObject{["6051"]=true};state["quest_daily_day"]="20261225";break;
                case 12:state["fatigue_day"]=null;state["fatigue"]=null;state["quest_daily_day"]=null;break;
            }
            string raw=state.ToJsonString();string after=CharStore.NormalizeFatigueState(raw,now);
            cases.Add(new{Name=$"{profile}:{time}",Now=now.ToUnixTimeSeconds(),Before=JsonSerializer.Deserialize<JsonElement>(raw),After=JsonSerializer.Deserialize<JsonElement>(after),Repeat=JsonSerializer.Deserialize<JsonElement>(CharStore.NormalizeFatigueState(after,now))});
        }
        Console.WriteLine($"CSHARP_DAILY_FATIGUE_SOURCE_PASS cases={cases.Count} daily={DailyIds().Length} boundary=CN06 legacy=true");
        return cases.ToArray();
    }
}
