using System.Collections;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeSelectionSwitchOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private const BindingFlags Static=BindingFlags.Static|BindingFlags.NonPublic|BindingFlags.Public;
    private static object File(CharStore store)=>typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;
    private static object Property(CharStore store,string name)=>File(store).GetType().GetProperty(name)!.GetValue(File(store))!;
    private static JsonElement World(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",db);return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);}
    private static long StageRevision(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",db);return Convert.ToInt64(cmd.ExecuteScalar());}
    private static CharRow Physical(string connection,int id){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id",db);cmd.Parameters.AddWithValue("@id",id);return JsonSerializer.Deserialize<CharRow>((string)cmd.ExecuteScalar()!)!;}
    private static CharRow[] PhysicalRoster(string connection,string owner){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE account_id=@owner ORDER BY slot_value,character_id",db);cmd.Parameters.AddWithValue("@owner",owner);using var reader=cmd.ExecuteReader();var rows=new List<CharRow>();while(reader.Read())rows.Add(JsonSerializer.Deserialize<CharRow>(reader.GetString(0))!);return rows.ToArray();}
    private static void Replace(CharStore store,CharRow row){var old=File(store);var next=old.GetType().GetMethod("StageRoster")!.Invoke(old,null)!;next.GetType().GetProperty("Characters")!.SetValue(next,((List<CharRow>)Property(store,"Characters")).Select(current=>current.Id==row.Id&&current.AccountId==row.AccountId?row:current).ToList());typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);}
    private static object Account(CharStore store,string owner)=>JsonSerializer.SerializeToElement(Property(store,"Accounts")).EnumerateArray().Single(row=>row.GetProperty("Id").GetString()==owner);
    internal static object Read(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();
        for(int variant=0;variant<NativeSwitchLoadingOracle.Count;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"selection-switch-preview"));var store=fixture.Store;var preview=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var seeded=NativeSwitchLoadingOracle.Seed(store,prototype,variant);var state=JsonNode.Parse(seeded.StateJson)!.AsObject();state.Remove("level100_highest_mail_sent");if(variant==2)state["fatigue_day"]="20000101";Replace(store,seeded with{StateJson=state.ToJsonString()});
            var row=store.ListCharacters(seeded.AccountId).Single(role=>role.Id==seeded.Id);var initial=Physical(preview,row.Id);var globals=World(preview);var roster=PhysicalRoster(preview,row.AccountId);var account=Account(store,row.AccountId);var stages=new Dictionary<string,CharRow>();var revisions=new Dictionary<string,long>();void Stage(string name){stages[name]=Physical(preview,row.Id);revisions[name]=StageRevision(preview);}var at=DateTimeOffset.UtcNow;
            stages["Initial"]=initial;revisions["Initial"]=StageRevision(preview);var starter=store.EnsureStarterEquipment(row.AccountId,row.Id);if(starter.Row!=null)row=starter.Row;Stage("Starter");
            bool levelReconcile=CharStore.LevelForTotalExp(CharStore.GetExp(row))>row.Level;if(levelReconcile){store.AddExp(row.AccountId,row.Id,0);row=store.ListCharacters(row.AccountId).Single(role=>role.Id==row.Id);}Stage("Level");
            row=store.ReconcileGrowthAtSelection(row);Stage("Growth");
            row=store.RepairMissingGuideReward(row);Stage("Guide");
            var accepted=CharStore.GetAcceptedQuests(row);bool appended=EpicQuests.AddNextSteps(accepted,CharStore.GetCompletedQuests(row));if(appended)row=store.CommitQuestList(row,accepted)??throw new InvalidOperationException("Actual next-step commit rejected");
            var retained=QuestCatalog.EffectiveAccepted(row,accepted,retainUnequippedPet:true).ToList();if(!retained.SequenceEqual(accepted))row=store.CommitQuestList(row,retained)??throw new InvalidOperationException("Actual accepted cleanup rejected");Stage("Accepted");
            row=store.ResumeStoryHuntEvents(row);Stage("Hunt");
            row=store.ApplyRoomAndDiamond(row,SoloPerks.Legacy,at);Stage("Perks");
            row=store.NormalizeAvatarOptions(row)??throw new InvalidOperationException("Actual avatar repair rejected");Stage("Avatar");
            row=store.RefreshDailyFatigue(row,at)??throw new InvalidOperationException("Actual daily reset rejected");Stage("DailyFatigue");
            row=store.NormalizeDenseOre(row);Stage("DenseOre");
            row=store.MigrateMedals(row);Stage("Medals");
            row=store.SyncAccountQuests(row);Stage("SharedQuests");
            row=store.MarkLevel100HighestMailSent(row)??throw new InvalidOperationException("Actual mail marker rejected");Stage("Mail");
            cases.Add(new{Name=$"selection-switch-{variant}",Now=at.ToUnixTimeSeconds(),Account=account,Characters=roster,Globals=globals,AfterGlobals=World(preview),Stages=stages,Revisions=revisions,StarterGranted=starter.Granted,LevelReconcile=levelReconcile,Appended=appended});
        }
        var commits=new List<object>();var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;var withInventory=typeof(CharStore).GetMethod("WithInventory",Static,null,[typeof(string),typeof(List<(int,long,long)>)],null)!;
        for(int variant=0;variant<18;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"selection-switch-commit-preview"));var store=fixture.Store;var preview=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;var seeded=NativeSwitchLoadingOracle.Seed(store,prototype,2);var row=store.ListCharacters(seeded.AccountId).Single(role=>role.Id==seeded.Id);
            int amount=variant is 0 or 9 or 10?0:variant==2?2:1;
            if(amount>0){var inventory=CharStore.GetInventory(row);inventory.Add((363,3033,amount));string added=(string)withInventory.Invoke(null,[row.StateJson,inventory])!;row=(CharRow?)commit.Invoke(store,[row,added])??throw new InvalidOperationException("Actual fixed-pool fixture credit rejected");}
            var state=JsonNode.Parse(row.StateJson)!.AsObject();state.Remove("level100_highest_mail_sent");state["proof_unrelated"]=new JsonObject{["nested"]=new JsonArray(7,9)};
            var parts=new[]{new SkillSwitchCN.Part(12,0,363,3033,0,0,0),new SkillSwitchCN.Part(13,0,60000,710,0,0,0)};
            state[SkillSwitchCN.Key]=JsonSerializer.SerializeToNode(new SkillSwitchCN.Loadout(variant==10?(ushort)0:(ushort)38,variant is 3 or 11?[parts[0]]:parts));
            if(variant==4)state.Remove(SkillSwitchCN.Key);if(variant==5)state[SkillSwitchCN.Key]=null;if(variant==6)state[SkillSwitchCN.Key]!["Parts"]=null;if(variant==7)state[SkillSwitchCN.Key]!["Parts"]=new JsonArray();if(variant==8)state[SkillSwitchCN.Key]!["Parts"]!.AsArray().Add(JsonSerializer.SerializeToNode(parts[0]));if(variant==11)state[SkillSwitchCN.Key]!["UnknownReferenceField"]="preserved";
            if(variant is 7 or 17)state["pet_inventory"]="broken";
            if(variant==12){state["inventory"]!.AsArray().Add(new JsonArray(65,710,1,999));state[SkillSwitchCN.Key]!["Parts"]!.AsArray().Add(JsonSerializer.SerializeToNode(new SkillSwitchCN.Part(14,0,65,710,0,0,0)));}
            if(variant==13)state["inventory"]!.AsArray().Add(JsonNode.Parse("[66.0,710,1]"));
            if(variant==14)state["inventory"]!.AsArray().Add(new JsonArray(67,"not-item",1));
            if(variant==15)state["inventory"]!.AsArray().Add("ignored");
            if(variant==16){state["inventory"]!.AsArray().Add((JsonNode?)null);state["inventory"]!.AsArray().Add(new JsonArray());state["inventory"]!.AsArray().Add(new JsonArray(68,710));}
            string raw=state.ToJsonString();if(variant==9)raw=raw.Replace("\"skill_switch_cn\"","\"\\u0073kill_switch_cn\"",StringComparison.Ordinal);Replace(store,row with{StateJson=raw});row=store.ListCharacters(row.AccountId).Single(role=>role.Id==row.Id);
            var before=Physical(preview,row.Id);var world=World(preview);var roster=PhysicalRoster(preview,row.AccountId);long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            var direct=store.SetGold(row.AccountId,row.Id,CharStore.GetGold(row)==int.MaxValue?int.MaxValue-1:CharStore.GetGold(row)+1)??throw new InvalidOperationException("Actual direct SaveRosterRow fixture rejected");var directAfter=Physical(preview,direct.Id);Replace(store,row);row=store.ListCharacters(row.AccountId).Single(role=>role.Id==row.Id);
            var nextState=JsonNode.Parse(before.StateJson)!.AsObject();nextState["level100_highest_mail_sent"]=true;var requested=before with{StateJson=nextState.ToJsonString()};
            bool rejected=false;string? failure=null;
            try{if(store.MarkLevel100HighestMailSent(row)==null)throw new InvalidOperationException("Actual fixed-pool mail marker rejected");}
            catch(Exception error){rejected=true;failure=error.GetType().Name;}
            if(rejected!=(variant==17))throw new InvalidOperationException($"Unexpected actual switch commit rejection {variant}: {failure}");
            commits.Add(new{Name=$"switch-snapshot-commit-{variant}",Now=now,Account=Account(store,row.AccountId),Characters=roster,Globals=world,AfterGlobals=World(preview),Before=before,DirectAfter=directAfter,Next=requested,After=Physical(preview,row.Id),FixedCount=amount,Rejected=rejected,Error=failure});
        }
        var starters=new List<object>();var starterFixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"selection-switch-starter-preview"));var starterStore=starterFixture.Store;var starterPreview=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
        NativeSwitchLoadingOracle.Seed(starterStore,prototype,0);
        for(int job=0;job<16;job++)for(int mode=0;mode<4;mode++){
            var template=starterStore.ListCharacters(prototype.AccountId).Single(matching=>matching.Id==prototype.Id);var candidate=NativeAppearanceOracle.Row(template with{Job=job,Level=100},0);var state=JsonNode.Parse(candidate.StateJson)!.AsObject();state["job"]=job;state["level"]=100;state["exp"]=CharStore.TotalExpForLevel(100);state["grow_type"]=0x11;state["inventory"]=new JsonArray();
            state[SkillSwitchCN.Key]=JsonSerializer.SerializeToNode(new SkillSwitchCN.Loadout(38,[new SkillSwitchCN.Part(12,3,12,CharStore.StarterWeaponForJob(job),0,0,0),new SkillSwitchCN.Part(13,0,65,710,0,0,0)]));
            if(mode==0)state.Remove("equipment");if(mode==1)state["equipment"]=null;if(mode==2)state["equipment"]=new JsonArray();if(mode==3)state["equipment"]=new JsonObject{["legacy"]=1};Replace(starterStore,candidate with{StateJson=state.ToJsonString()});var row=starterStore.ListCharacters(prototype.AccountId).Single(role=>role.Id==prototype.Id);var before=Physical(starterPreview,row.Id);var globals=World(starterPreview);var roster=PhysicalRoster(starterPreview,row.AccountId);long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var granted=starterStore.EnsureStarterEquipment(row.AccountId,row.Id);
            starters.Add(new{Name=$"switch-legacy-starter-{job}-{mode}",Now=now,Account=Account(starterStore,row.AccountId),Characters=roster,Globals=globals,AfterGlobals=World(starterPreview),Before=before,After=Physical(starterPreview,row.Id),Granted=granted.Granted});
        }
        var levels=new List<object>();
        foreach(int header in new[]{1,50,99})foreach(int storedLevel in new[]{1,99,100})foreach(int target in new[]{99,100}){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"selection-switch-level-preview"));var store=fixture.Store;var preview=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;var seeded=NativeSwitchLoadingOracle.Seed(store,prototype,2);var state=JsonNode.Parse(seeded.StateJson)!.AsObject();state["level"]=storedLevel;state["exp"]=CharStore.TotalExpForLevel(target);state[SkillSwitchCN.Key]!["Parts"]!.AsArray()[0]!["Mark"]=12345;Replace(store,seeded with{Level=header,StateJson=state.ToJsonString()});var before=Physical(preview,seeded.Id);var current=store.ListCharacters(seeded.AccountId).Single(row=>row.Id==seeded.Id);bool changed=CharStore.LevelForTotalExp(CharStore.GetExp(current))>current.Level;if(changed)store.AddExp(current.AccountId,current.Id,0);levels.Add(new{Name=$"switch-direct-level-{header}-{storedLevel}-{target}",Before=before,After=Physical(preview,seeded.Id),Changed=changed});
        }
        var lights=((Lazy<HashSet<long>>)typeof(CharStore).GetField("VagabondLightsabers",Static)!.GetValue(null)!).Value;long firstLight=lights.Min();
        CharRow EarlyRow(int job,int branch,bool learned,int slot,long item)=>new(prototype.Id,prototype.AccountId,prototype.Slot,prototype.Name,100,job,new JsonObject{["grow_type"]=0x10+branch,["skills"]=new JsonArray(new JsonArray(33,learned?1:0,0),new JsonArray(95,learned?1:0,1)),["equipment"]=new JsonArray(new JsonArray(slot,item))}.ToJsonString());
        var earlyBase=EarlyRow(0,1,true,11,firstLight);var earlyItems=lights.Order().Concat(new[]{firstLight-1,lights.Max()+1}).Distinct().Select(item=>new{Item=item,Early=CharStore.WearsLearnedLightSword(EarlyRow(0,1,true,11,item))}).ToArray();var earlyCases=new List<object>();
        for(int job=0;job<16;job++)for(int branch=0;branch<16;branch++)foreach(bool learned in new[]{false,true}){var row=EarlyRow(job,branch,learned,11,firstLight);earlyCases.Add(new{Row=row,Early=CharStore.WearsLearnedLightSword(row)});}
        foreach(int job in new[]{0,11})foreach(int slot in new[]{11,25,12,32}){var row=EarlyRow(job,job==0?1:4,true,slot,firstLight);earlyCases.Add(new{Row=row,Early=CharStore.WearsLearnedLightSword(row)});}
        Console.WriteLine($"CSHARP_SELECTION_SWITCH_SOURCE_PASS stages={cases.Count} snapshot-commits={commits.Count} writers=actual fixedpool=actual mail=actual direct-save=no-prune");
        return new{SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Cases=cases,CommitCases=commits,EarlyBase=earlyBase,EarlyItems=earlyItems,EarlyCases=earlyCases,LevelCases=levels,StarterCases=starters};
    }
}
