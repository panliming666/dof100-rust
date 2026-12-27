using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeSelectionAllowanceOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private static object File(CharStore store)=>typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;
    private static object Property(CharStore store,string name)=>File(store).GetType().GetProperty(name)!.GetValue(File(store))!;
    private static JsonElement World(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",db);return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);}
    private static long Revision(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",db);return Convert.ToInt64(cmd.ExecuteScalar());}
    private static CharRow Physical(string connection,int id){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id",db);cmd.Parameters.AddWithValue("@id",id);return JsonSerializer.Deserialize<CharRow>((string)cmd.ExecuteScalar()!)!;}
    internal static object Read(string connection,FileLog log,string output,CharRow prototype)
    {
        var cases=new List<object>();var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"selection-allowance-preview"));var store=fixture.Store;var preview=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
        for(int variant=0;variant<32;variant++)for(int configuration=0;configuration<4;configuration++){
            var seeded=NativeSwitchLoadingOracle.Seed(store,prototype,2);var state=JsonNode.Parse(seeded.StateJson)!.AsObject();var at=DateTimeOffset.UtcNow;state["fatigue_day"]=CharStore.FatigueDay(at);state["fatigue_limit"]=156;state["fatigue"]=156;state.Remove("gm_room_fatigue");state.Remove("solo_black_diamond");
            state[SkillSwitchCN.Key]=JsonSerializer.SerializeToNode(new SkillSwitchCN.Loadout(38,[new SkillSwitchCN.Part(12,0,60000,710,0,0,0)]));int amount=variant switch{1=>32,2 or 24 or 25 or 26 or 27=>156,3=>-5,4=>500,5 or 7 or 8 or 12 or 22 or 23 or 28 or 30 or 31=>16,10 or 11 or 18=>32,_=>0};
            if(variant==2)state["fatigue"]=100;
            if(variant is >=5 and <=8){state["fatigue_limit"]=188;state["fatigue"]=variant==7?100:variant==8?156:180;state["gm_room_fatigue"]=new JsonObject{["extra"]=32,["baseLeft"]=156};if(variant==8)state["gm_room_fatigue"]!["spentAboveLimit"]=int.MaxValue;}
            if(variant is 9 or 10){state["fatigue_limit"]=188;state["fatigue"]=variant==9?180:100;state["solo_black_diamond"]=new JsonObject{["extra"]=32,["baseLeft"]=156};}
            if(variant==11){state["fatigue"]=140;state["solo_black_diamond"]=new JsonObject{["unused"]=7};}
            if(variant==12){state["fatigue_limit"]=220;state["fatigue"]=200;state["gm_room_fatigue"]=new JsonObject{["extra"]=32,["baseLeft"]=156};state["solo_black_diamond"]=new JsonObject{["extra"]=32,["baseLeft"]=188};}
            if(variant is 13 or 14 or 15){state["fatigue_limit"]=220;state["fatigue"]=100;state["gm_room_fatigue"]=new JsonObject{["extra"]=32,["baseLeft"]=156,["spentAboveLimit"]=99};state["solo_black_diamond"]=new JsonObject{["extra"]=32,["baseLeft"]=188};if(variant==13)state["fatigue_day"]="99991231";if(variant==14)state["fatigue_day"]="20000101";if(variant==15)state.Remove("fatigue_day");}
            if(variant==16)state["gm_room_fatigue"]="broken";if(variant==17)state["solo_black_diamond"]="broken";
            if(variant==18)state["gm_room_fatigue"]=new JsonObject{["extra"]="bad"};if(variant==19){state["gm_room_fatigue"]=new JsonObject();state["fatigue_limit"]="bad";}
            if(variant is 20 or 21){state["pet_inventory"]="broken";if(variant==21)state.Remove(SkillSwitchCN.Key);}
            if(variant==22){state["fatigue_limit"]=188;state["fatigue"]=180;state["solo_black_diamond"]=new JsonObject{["extra"]=32,["baseLeft"]=156};}
            if(variant==23){state["fatigue_limit"]=188;state["fatigue"]=180;state["gm_room_fatigue"]=new JsonObject{["extra"]=32,["baseLeft"]=156,["spentAboveLimit"]="ignored-by-ReadCount",["unknown"]=new JsonArray(7,9)};state["solo_black_diamond"]=new JsonObject{["unused"]=7,["unknown"]=true};}
            if(variant is >=24 and <=27){int limit=variant==24?65535:variant==25?65530:variant==26?-1:70000;state["fatigue_limit"]=limit;state["fatigue"]=limit;}
            if(variant==28)state["gm_room_fatigue"]=new JsonObject{["extra"]=int.MaxValue,["baseLeft"]="ReadCount-catches",["spentAboveLimit"]=true};
            if(variant==29){state["gm_room_fatigue"]=new JsonObject();state["solo_black_diamond"]=new JsonObject{["extra"]="bad"};}if(variant==30){state["gm_room_fatigue"]=new JsonObject();state["solo_black_diamond"]=new JsonObject{["unused"]="bad"};}
            if(variant==31){state["fatigue_limit"]=188;state["fatigue"]=100;state["fatigue_day"]="20000101";state["gm_room_fatigue"]=new JsonObject{["extra"]=32,["baseLeft"]=156,["spentAboveLimit"]=int.MaxValue};}
            string raw=state.ToJsonString();if(variant==22)raw=raw.Replace("\"solo_black_diamond\"","\"\\u0073olo_black_diamond\"",StringComparison.Ordinal);seeded=seeded with{StateJson=raw};
            var old=File(store);var next=old.GetType().GetMethod("StageRoster")!.Invoke(old,null)!;next.GetType().GetProperty("Characters")!.SetValue(next,((List<CharRow>)Property(store,"Characters")).Select(role=>role.Id==seeded.Id?seeded:role).ToList());var settings=JsonSerializer.SerializeToNode(Property(store,"RoomControl")) as JsonObject??new JsonObject();settings[seeded.AccountId]=new JsonObject{["Amount"]=amount,["Revision"]=Guid.Parse("d378ab59-60d6-4480-8b99-c84910668f60")};settings["allowance-other-owner"]=new JsonObject{["Amount"]=156,["Revision"]=Guid.Empty};var property=next.GetType().GetProperty("RoomControl")!;property.SetValue(next,JsonSerializer.Deserialize(settings.ToJsonString(),property.PropertyType));typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);
            var row=store.ListCharacters(seeded.AccountId).Single(role=>role.Id==seeded.Id);var before=Physical(preview,row.Id);var world=World(preview);var roster=((List<CharRow>)Property(store,"Characters")).Where(role=>role.AccountId==row.AccountId).OrderBy(role=>role.Slot).Select(role=>Physical(preview,role.Id)).ToArray();var account=JsonSerializer.SerializeToElement(Property(store,"Accounts")).EnumerateArray().Single(value=>value.GetProperty("Id").GetString()==row.AccountId);long revision=Revision(preview);bool rejected=false;string? error=null;var perks=new SoloPerks(configuration>=2?2:0,configuration%2==1);
            try{store.ApplyRoomAndDiamond(row,perks,at);}catch(Exception failure){rejected=true;error=failure.GetType().Name;}
            bool expectedError=variant is 18 or 19 or 29 || variant==20&&perks.BlackDiamond || variant==30&&configuration!=0;if(rejected!=expectedError)throw new InvalidOperationException($"Unexpected actual allowance rejection {variant}/{configuration}: {error}");
            cases.Add(new{Name=$"selection-allowance-{variant}-{configuration}",Now=at.ToUnixTimeSeconds(),Account=account,Characters=roster,Globals=world,AfterGlobals=World(preview),Before=before,After=Physical(preview,row.Id),HasRoom=perks.HasRoom,BlackDiamond=perks.BlackDiamond,Rejected=rejected,Error=error,RevisionBefore=revision,RevisionAfter=Revision(preview)});
        }
        Console.WriteLine($"CSHARP_SELECTION_ALLOWANCE_SOURCE_PASS cases={cases.Count} method=actual configuration=explicit unchanged=physical SQL=revision");
        return new{SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Cases=cases};
    }
}
