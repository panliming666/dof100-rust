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
    private static long Revision(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",db);return Convert.ToInt64(cmd.ExecuteScalar());}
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
        var dense=new List<object>();var denseFixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"selection-switch-dense-preview"));var denseStore=denseFixture.Store;var densePreview=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
        for(int variant=0;variant<36;variant++){
            var seeded=NativeSwitchLoadingOracle.Seed(denseStore,prototype,2);var state=JsonNode.Parse(seeded.StateJson)!.AsObject();state["inventory"]=new JsonArray();var bag=state["inventory"]!.AsArray();
            state[SkillSwitchCN.Key]=JsonSerializer.SerializeToNode(new SkillSwitchCN.Loadout(38,[new SkillSwitchCN.Part(12,0,60000,710,0,0,0)]));
            void Add(int slot,long item,long count=1)=>bag.Add(new JsonArray(slot,item,count));
            if(variant==1)Add(121,490023247);else if(variant==32){Add(121,490023247);Add(2,490023247);}else if(variant==35)Add(1,490023247);else if(variant!=0)Add(variant switch{3=>65,4=>177,5=>120,_=>3},490023247);
            if(variant==6)Add(176,490023247,2);if(variant==7){Add(150,490023247,2);Add(125,490023247,3);}if(variant==8){Add(4,490023247,2);Add(121,490023247,3);}
            if(variant==9)bag[0]=new JsonArray(3,490023247,int.MaxValue);if(variant==10){bag[0]=new JsonArray(3,490023247,int.MaxValue);Add(4,490023247);}if(variant==11){bag[0]=new JsonArray(3,490023247,long.MaxValue);Add(4,490023247);}
            if(variant is >=12 and <=19 || variant==33){int last=variant==14?175:variant is 15 or 33?176:152;for(int slot=121;slot<=last;slot++)Add(slot,710);state["inventory_expansion_stage"]=variant switch{13=>1,14 or 15 or 33=>3,16=>-1,17=>4,_=>0};if(variant==18)state["inventory_expansion_stage"]="1";if(variant==19)state["inventory_expansion_stage"]=JsonNode.Parse("1.0");if(variant==33)Add(176,490023247,2);}
            if(variant==20){Add(121,710);Add(121,711);}if(variant==21)bag.Add(JsonNode.Parse("[66.0,710,1]"));if(variant==22)bag[0]=new JsonArray(3,490023247,1,999);
            if(variant is >=23 and <=25){Add(4,CharStore.SpiritStone);state["spirit_stone_inventory_week"]=variant==23?"2000-01-01":variant==24?CharStore.DungeonCountsWeek(DateTimeOffset.UtcNow):"9999-12-31";state["raid_ticket_inventory_week"]="2000-01-01";state["pc_room_inventory_day"]="2000-01-01";state["special_item_inventory_week"]="2000-01-01";state["monday_shop_inventory_week"]="2000-01-01";state["cash_item_inventory_month"]="2000-01";}
            if(variant==26){Add(13,8474);state["adventure_item_expiry"]=new JsonObject{["13"]=new JsonArray()};}if(variant==27)state["adventure_item_expiry"]=new JsonObject{["3"]=new JsonArray()};
            if(variant==28)state["adventure_item_expiry"]=new JsonObject{["3"]=new JsonArray(8474,0),["131075"]=new JsonArray(),["unparsed"]=new JsonArray()};
            if(variant is >=29 and <=31){state["pet_inventory"]="broken";if(variant==30)state.Remove(SkillSwitchCN.Key);if(variant==31)state[SkillSwitchCN.Key]=null;}if(variant==34)Add(3,490023247,2);
            state["inventory_locks"]=new JsonObject{["3"]=true};state["equipment_craft"]=new JsonObject{["3"]=new JsonObject{["Upgrade"]=2}};
            Replace(denseStore,seeded with{StateJson=state.ToJsonString()});var row=denseStore.ListCharacters(seeded.AccountId).Single(role=>role.Id==seeded.Id);var before=Physical(densePreview,row.Id);var world=World(densePreview);var roster=PhysicalRoster(densePreview,row.AccountId);long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();long revision=Revision(densePreview);bool rejected=false;string? error=null;
            try{denseStore.NormalizeDenseOre(row);}catch(Exception failure){rejected=true;error=failure.GetType().Name;}
            if(rejected!=(variant is 11 or 29))throw new InvalidOperationException($"Unexpected actual dense-ore rejection {variant}: {error}");
            dense.Add(new{Name=$"switch-dense-ore-{variant}",Now=now,Account=Account(denseStore,row.AccountId),Characters=roster,Globals=world,AfterGlobals=World(densePreview),Before=before,After=Physical(densePreview,row.Id),Rejected=rejected,Error=error,RevisionBefore=revision,RevisionAfter=Revision(densePreview)});
        }
        var guides=new List<object>();var guideFixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"selection-switch-guide-preview"));var guideStore=guideFixture.Store;var guidePreview=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;var rewardRange=CharStore.CategoryRange(490014161);
        if(rewardRange!=(65,120)||CharStore.VoucherDays(490014161)!=0)throw new InvalidOperationException("Pinned original guide reward category/deadline changed");
        for(int variant=0;variant<36;variant++){
            var seeded=NativeSwitchLoadingOracle.Seed(guideStore,prototype,2);var state=JsonNode.Parse(seeded.StateJson)!.AsObject();state["inventory"]=new JsonArray();var bag=state["inventory"]!.AsArray();state["completed_quests"]=variant is 0 or 26 or 28?new JsonArray():variant==29?new JsonArray(6404,6404):new JsonArray(6404);state.Remove("quest_reward_receipts");
            state[SkillSwitchCN.Key]=JsonSerializer.SerializeToNode(new SkillSwitchCN.Loadout(38,[new SkillSwitchCN.Part(12,0,60000,710,0,0,0)]));void Add(int slot,long item,long count=1)=>bag.Add(new JsonArray(slot,item,count));
            if(variant is 2 or 27)state["quest_reward_receipts"]=new JsonObject{["6404"]=true};if(variant==3)state["quest_reward_receipts"]=new JsonObject{["6404"]=false};if(variant==4)state["quest_reward_receipts"]=new JsonObject{["6404"]=null};if(variant==5)state["quest_reward_receipts"]=null;
            if(variant is 0 or 6 or 26 or 28)state["quest_reward_receipts"]="broken";if(variant==7)state["quest_reward_receipts"]=new JsonArray();if(variant==8)state["quest_reward_receipts"]=new JsonObject{["6404"]="true"};if(variant==9)state["quest_reward_receipts"]=new JsonObject{["6404"]=JsonNode.Parse("1.0")};
            if(variant==10)Add(65,490014161,5);if(variant==11){Add(177,490014161,5);Add(65,490014161,3);}if(variant==12)Add(65,490014161,long.MaxValue);if(variant==13)Add(65,490014161,long.MaxValue-2);
            if(variant is >=14 and <=18){for(int slot=3;slot<=(variant==17?7:8);slot++)Add(slot,710);if(variant is 15 or 16 or 18)for(int slot=65;slot<=(variant==15?119:120);slot++)Add(slot,710);if(variant==18)Add(250,490014161,5);}
            if(variant==19)bag.Add(JsonNode.Parse("[66.0,710,1]"));if(variant==20){Add(13,8474);state["adventure_item_expiry"]=new JsonObject{["13"]=new JsonArray()};}if(variant==21)state["adventure_item_expiry"]=new JsonObject{["3"]=new JsonArray()};if(variant==22)state["adventure_item_expiry"]=new JsonObject{["99"]=new JsonArray()};
            if(variant is 23 or 24 or 25 or 27){state["pet_inventory"]="broken";if(variant==24)state.Remove(SkillSwitchCN.Key);if(variant==25)state[SkillSwitchCN.Key]!["Parts"]=new JsonArray();}
            if(variant==30){Add(4,CharStore.SpiritStone);state["spirit_stone_inventory_week"]="2000-01-01";}if(variant==31)state["quest_reward_receipts"]=new JsonObject{["prior"]=new JsonArray(7,9),["6404"]=false};if(variant==32)Add(65,490014161,0);if(variant==33)bag.Add(new JsonArray(65,490014161,1,999));if(variant==34){Add(65,490014161);Add(65,710);}if(variant==35)state["completed_quests"]=JsonNode.Parse("[6404.0,\"6404\",null,-1]");
            Replace(guideStore,seeded with{StateJson=state.ToJsonString()});var row=guideStore.ListCharacters(seeded.AccountId).Single(role=>role.Id==seeded.Id);var before=Physical(guidePreview,row.Id);var world=World(guidePreview);var roster=PhysicalRoster(guidePreview,row.AccountId);long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),revision=Revision(guidePreview);bool rejected=false;string? error=null;
            try{guideStore.RepairMissingGuideReward(row);}catch(Exception failure){rejected=true;error=failure.GetType().Name;}
            if(rejected!=(variant is 6 or 7 or 8 or 9 or 12 or 23))throw new InvalidOperationException($"Unexpected actual guide reward rejection {variant}: {error}");
            guides.Add(new{Name=$"switch-guide-reward-{variant}",Now=now,Account=Account(guideStore,row.AccountId),Characters=roster,Globals=world,AfterGlobals=World(guidePreview),Before=before,After=Physical(guidePreview,row.Id),Rejected=rejected,Error=error,RevisionBefore=revision,RevisionAfter=Revision(guidePreview)});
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
        return new{SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Cases=cases,CommitCases=commits,EarlyBase=earlyBase,EarlyItems=earlyItems,EarlyCases=earlyCases,LevelCases=levels,StarterCases=starters,DenseOreCases=dense,GuideRewardCases=guides};
    }
}
