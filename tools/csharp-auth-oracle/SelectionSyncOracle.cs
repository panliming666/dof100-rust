using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeSelectionSyncOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private static object File(CharStore store)=>typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;
    private static object Property(CharStore store,string name)=>File(store).GetType().GetProperty(name)!.GetValue(File(store))!;
    private static JsonElement World(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",db);return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);}
    private static long Revision(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",db);return Convert.ToInt64(cmd.ExecuteScalar());}
    private static CharRow Physical(string connection,int id){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id",db);cmd.Parameters.AddWithValue("@id",id);return JsonSerializer.Deserialize<CharRow>((string)cmd.ExecuteScalar()!)!;}
    internal static object Read(string connection,FileLog log,string output,CharRow prototype)
    {
        var metadata=JsonSerializer.SerializeToElement(NativeSelectionMetadata.Read());var story=metadata.GetProperty("StoryQuests").EnumerateArray().Select(v=>v.GetUInt32()).ToArray();var cases=new List<object>();
        for(int variant=0;variant<52;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"selection-sync-preview"));var store=fixture.Store;var preview=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;var selected=NativeSwitchLoadingOracle.Seed(store,prototype,2);
            int slot=Enumerable.Range(0,16).First(candidate=>!store.ListCharacters(selected.AccountId).Any(role=>role.Slot==candidate));var peer=store.CreateCharacter(selected.AccountId,"同步源",0,slot,1)??throw new InvalidOperationException("Actual sync peer creation failed");peer=NativeAppearanceOracle.Row(peer with{Level=100},0);
            var state=JsonNode.Parse(selected.StateJson)!.AsObject();var other=JsonNode.Parse(peer.StateJson)!.AsObject();state["completed_quests"]=new JsonArray(3145,3145,uint.MaxValue);state["accepted_quests"]=new JsonArray(222,222,333);state.Remove("story_books");state.Remove("epic_hunt_counts");other["completed_quests"]=new JsonArray();other["accepted_quests"]=new JsonArray();other.Remove("story_books");
            state[SkillSwitchCN.Key]=JsonSerializer.SerializeToNode(new SkillSwitchCN.Loadout(38,[new SkillSwitchCN.Part(12,0,60000,710,0,0,0)]));var adventure=new JsonObject();
            if(variant is >=1 and <=6)other["completed_quests"]=variant switch{1=>new JsonArray(3100),2=>new JsonArray(9758),3=>new JsonArray(8895),4=>new JsonArray(8891),5=>new JsonArray(17000),_=>new JsonArray(3100,3100,3146)};
            if(variant is 7 or 8){state["completed_quests"]=new JsonArray(3100,3100,3145);other["completed_quests"]=new JsonArray(3100);if(variant==8)state["accepted_quests"]=new JsonArray(3100,222,3100,222,333);}
            if(variant is >=9 and <=11)adventure["TreeQuests"]=variant==9?1:variant==10?2:3;if(variant==12)adventure["NeoQuests"]=7;if(variant==13)adventure["SanctuaryQuests"]=31;if(variant==14){adventure["TreeQuests"]=-1;adventure["NeoQuests"]=-1;adventure["SanctuaryQuests"]=-1;}if(variant==15)adventure["TreeQuests"]=128;
            if(variant is >=16 and <=23){other["story_books"]=new JsonArray(story[0]);if(variant==17)other["story_books"]=new JsonArray(story[^1],uint.MaxValue,story[0]);if(variant is 18 or 19 or 21)state["story_books"]=new JsonArray(story[0]);if(variant==19)state["story_books"]=JsonSerializer.SerializeToNode(story.Concat([uint.MaxValue]).ToArray());if(variant==22)state["story_books"]="broken";if(variant==23)state["story_books"]=new JsonArray(uint.MaxValue);}
            if(variant is >=24 and <=36 || variant is 39 or 42 or 51){state["accepted_quests"]=new JsonArray(17004,17004,222);adventure["SanctuaryKills"]=variant==26?0:variant is 24 or 30 or 31 or 33 or 34 or 35 or 36?1:7;}
            if(variant is 27 or 28)state["epic_hunt_counts"]=new JsonObject{["17004"]=variant==27?new JsonArray(1,1,1):new JsonArray(2,3,4)};
            if(variant==29)state["epic_hunt_counts"]=new JsonObject{["17004"]=new JsonArray(-2,0,(JsonNode?)null)};if(variant==30)state["epic_hunt_counts"]="broken";if(variant==31)state["epic_hunt_counts"]=new JsonObject{["17004"]="broken"};if(variant==32)state["epic_hunt_counts"]=new JsonObject{["17004"]=new JsonArray(0,0)};
            if(variant is 33 or 34 or 35 or 36)state["epic_hunt_counts"]=new JsonObject{["17004"]=variant==33?new JsonArray("bad",0,0):variant==34?JsonNode.Parse("[1.0,0,0]"):variant==35?new JsonArray(2147483648L,0,0):new JsonArray(0,"unread",0)};
            if(variant==37)state["accepted_quests"]=null;if(variant==38)other["completed_quests"]=new JsonArray(3101,3100,3101);if(variant==39){state["completed_quests"]=new JsonArray(17004);state["epic_hunt_counts"]="ignored-completed";}
            if(variant==42){other["completed_quests"]=new JsonArray(3100);other["story_books"]=new JsonArray(story[0]);adventure["TreeQuests"]=3;}
            if(variant is >=43 and <=47){state["pet_inventory"]="broken";if(variant>43)other["completed_quests"]=new JsonArray(3100);if(variant==45)state.Remove(SkillSwitchCN.Key);if(variant==46)state[SkillSwitchCN.Key]=null;if(variant==47)state[SkillSwitchCN.Key]!["Parts"]=new JsonArray();}
            if(variant==48){state["completed_quests"]=JsonNode.Parse("[3145,3101.0,-1,4294967296,null,\"3102\"]");state["accepted_quests"]=JsonNode.Parse("[222,222,3100.0,\"3101\",null]");other["completed_quests"]=new JsonArray(3100);}
            if(variant==49){state["completed_quests"]=new JsonArray(3102,3145,3102);other["completed_quests"]=new JsonArray(3101,3100,3101);}if(variant==50){state["story_books"]=new JsonArray(story[0],story[0],uint.MaxValue);other["story_books"]=new JsonArray(story[0]);}if(variant==51)state["epic_hunt_counts"]=new JsonObject{["17004"]=new JsonArray((JsonNode?)null,0,0)};
            string selectedRaw=state.ToJsonString(),peerRaw=other.ToJsonString();if(variant==20)peerRaw=peerRaw.Replace("\"story_books\"","\"\\u0073tory_books\"",StringComparison.Ordinal);if(variant==21)selectedRaw=selectedRaw.Replace("\"story_books\"","\"\\u0073tory_books\"",StringComparison.Ordinal);selected=selected with{StateJson=selectedRaw};peer=peer with{StateJson=peerRaw};
            CharRow? foreign=null;if(variant is 40 or 41){store.CreateAccount("sync-other-owner",FixtureCredentials.LoginSecret);foreign=store.CreateCharacter("sync-other-owner","他源",0,0,1)??throw new InvalidOperationException("Actual foreign sync peer creation failed");var foreignState=JsonNode.Parse(foreign.StateJson)!.AsObject();if(variant==40)foreignState["completed_quests"]=new JsonArray(3100);else foreignState["story_books"]=new JsonArray(story[0]);foreign=foreign with{StateJson=foreignState.ToJsonString()};}
            CharRow ClearOtherOwned(CharRow role){if(role.AccountId!=selected.AccountId)return role;var cleared=JsonNode.Parse(role.StateJson)!.AsObject();cleared["completed_quests"]=new JsonArray();cleared.Remove("story_books");return role with{StateJson=cleared.ToJsonString()};}
            var old=File(store);var next=old.GetType().GetMethod("StageRoster")!.Invoke(old,null)!;var rows=((List<CharRow>)Property(store,"Characters")).Select(role=>role.Id==selected.Id?selected:role.Id==peer.Id?peer:foreign?.Id==role.Id?foreign:ClearOtherOwned(role)).ToList();next.GetType().GetProperty("Characters")!.SetValue(next,rows);var accounts=JsonSerializer.SerializeToNode(Property(store,"AdventureAccounts"))!.AsObject();accounts[selected.AccountId]=adventure;accounts["sync-unrelated-account"]=new JsonObject{["TreeQuests"]=3,["SanctuaryKills"]=7};var property=next.GetType().GetProperty("AdventureAccounts")!;property.SetValue(next,JsonSerializer.Deserialize(accounts.ToJsonString(),property.PropertyType));typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);
            var row=store.ListCharacters(selected.AccountId).Single(role=>role.Id==selected.Id);var before=Physical(preview,row.Id);var roster=rows.Select(role=>Physical(preview,role.Id)).ToArray();var world=World(preview);long revision=Revision(preview),now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();bool rejected=false;string? error=null;
            try{store.SyncAccountQuests(row);}catch(Exception failure){rejected=true;error=failure.GetType().Name;}
            if(rejected!=(variant is 33 or 34 or 35 or 44))throw new InvalidOperationException($"Unexpected actual account-quest sync rejection {variant}: {error}");
            var account=JsonSerializer.SerializeToElement(Property(store,"Accounts")).EnumerateArray().Single(value=>value.GetProperty("Id").GetString()==row.AccountId);
            cases.Add(new{Name=$"selection-account-sync-{variant}",Now=now,Account=account,Characters=roster,Globals=world,AfterGlobals=World(preview),Before=before,After=Physical(preview,row.Id),Rejected=rejected,Error=error,RevisionBefore=revision,RevisionAfter=Revision(preview)});
        }
        Console.WriteLine($"CSHARP_SELECTION_SYNC_SOURCE_PASS cases={cases.Count} method=actual roster=actual receipts=actual SQL=physical");
        return new{SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Metadata=metadata,Cases=cases};
    }
}
