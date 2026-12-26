using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

// Immutable original objective catalogs plus actual read-only N561 results.
// No response vector is used by the production host.
internal static class NativeQuestProgressOracle
{
    private const BindingFlags Fields=BindingFlags.Static|BindingFlags.Public|BindingFlags.NonPublic;
    private static object Field(Type type,string name)=>type.GetField(name,Fields)?.GetValue(null)
        ??throw new InvalidOperationException($"Original objective catalog: {type.Name}.{name}");
    private static object Lazy(Type type,string name){var lazy=Field(type,name);return lazy.GetType().GetProperty("Value")!.GetValue(lazy)!;}
    private static string Kind(uint id) => id switch {
        >=6400 and <=6403=>"dazzlement",
        _ when FactionQuests.Question(id)=>"faction",
        _ when SiroccoTrials.Handles(id)=>"trial",
        _ when TitleBook.Handles(id)=>"title",
        10024 or 10026=>"production",
        _ when PetProgress.Steps.ContainsKey(id)=>"pet",
        _ when ExpertJobs.Route(id)!=null=>"expert",
        CharStore.EnlightenmentQuest=>"enlightenment",
        CharStore.BoardAirshipQuest=>"airship",
        _ when SoulTournament.Match(id)=>"duel",
        _ when QuestCatalog.ReadyOnAccept(id)=>"accept",
        _ when AwakeningDialogue.Handles(id)=>"awakening",
        _ when NpcQuests.Handles(id)=>"npc",
        _ when QuestCollectionDrops.Handles(id)=>"collection",
        20737=>"wedding",
        _ when EpicQuests.IsHunt(id)=>"hunt",
        _ when EpicQuests.ClearObjective(id)!=null=>"clear",
        _ when EpicQuests.IsQuestClear(id)=>"children",
        SirocoStory.Quest=>"siroco",
        _=>"wisdom"
    };
    private static uint[] KnownIds(){
        var rows=JsonSerializer.SerializeToElement(NativeQuestMetadata.Read()).GetProperty("Rows");
        var listed=rows.EnumerateArray().Select(q=>q.GetProperty("Id").GetUInt32()).ToHashSet();
        return Enumerable.Range(0,65536).Select(i=>(uint)i)
            .Where(id=>listed.Contains(id)||Kind(id)!="wisdom"||CharStore.WisdomQuest(id)).ToArray();
    }
    internal static object Metadata(){
        var ids=KnownIds();
        var hunts=(Dictionary<uint,EpicQuests.HuntDef>)Lazy(typeof(EpicQuests),"HuntMap");
        var npc=(Dictionary<uint,NpcQuests.Definition>)Lazy(typeof(NpcQuests),"Catalog");
        var collections=(Dictionary<uint,QuestCollectionDrops.Definition>)Lazy(typeof(QuestCollectionDrops),"Catalog");
        var forms=(Dictionary<uint,PetProgress.Form>)Field(typeof(PetProgress),"Forms");
        var wear=(Dictionary<long,int[]>)Lazy(typeof(EquipmentMetadata),"WearSale");
        var equipment=(Dictionary<int,int[]>)Lazy(typeof(EquipmentMetadata),"Data");
        var kinds=(Dictionary<long,string>)Lazy(typeof(GiftCatalog),"Kinds");
        var cloneIds=(HashSet<long>)Field(typeof(TitleBook),"WornClones");
        var craft=Lazy(typeof(AvatarCraftCatalog),"Data");
        var entries=(Dictionary<long,AvatarCraftCatalog.Entry>)craft.GetType().GetProperty("Entries")!.GetValue(craft)!;
        var clones=cloneIds.Where(entries.ContainsKey).ToDictionary(id=>id,id=>new[]{entries[id].Grade,entries[id].Jobs,entries[id].Part});
        var titleRules=JsonSerializer.SerializeToNode(Field(typeof(TitleBook),"Rules"),new JsonSerializerOptions{IncludeFields=true});
        return new{Schema=1,Source="panliming666/dof100",Branch="dev",Commit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",
            Kinds=ids.ToDictionary(id=>id,Kind),Wisdom=ids.Where(CharStore.WisdomQuest).ToArray(),Hunts=hunts,Npc=npc,Collections=collections,
            Clears=ids.Select(id=>EpicQuests.ClearObjective(id)).Where(x=>x!=null).DistinctBy(x=>x!.Quest).ToDictionary(x=>x!.Quest,x=>x!),
            PetSteps=PetProgress.Steps,PetForms=forms,Experts=ExpertJobs.Paths,TitleRules=titleRules,
            TitleHistory=Field(typeof(TitleBook),"History"),CloneCraft=clones,
            Equipment=equipment.Keys.Select(i=>(long)i).Concat(wear.Keys).Distinct().Order().Select(id=>new long[]{id,EquipmentMetadata.WornSlot(id),EquipmentMetadata.Rarity(id),EquipmentMetadata.Level(id)}).ToArray(),
            Avatars=kinds.Keys.Append(101600022).Distinct().Where(id=>CharStore.AvatarWornSlot(id)>=0).ToDictionary(id=>id,CharStore.AvatarWornSlot)};
    }
    internal static object[] Read(CharRow prototype){
        var ids=KnownIds();var cases=new List<object>();
        var hunts=(Dictionary<uint,EpicQuests.HuntDef>)Lazy(typeof(EpicQuests),"HuntMap");
        void Add(CharRow row,string name){
            var results=ids.Concat(new uint[]{0,65535,70000}).Distinct().Select(id=>{
                bool supported=CharStore.TryQuestRemainingWire(row,id,out uint remaining);return new{Id=id,Supported=supported,Remaining=remaining};
            }).ToArray();
            var accepted=QuestCatalog.EffectiveAccepted(row,CharStore.GetAcceptedQuests(row));
            byte[]? active=null;try{active=Packets.ActiveQuestList(accepted,row);}catch(InvalidDataException){}
            cases.Add(new{Name=name,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Row=row,Results=results,Accepted=accepted,Active=active});
        }
        Add(prototype,"fresh");
        for(int variant=0;variant<4;variant++){
            var root=JsonNode.Parse(prototype.StateJson)!.AsObject();root["level"]=100;root["grow_type"]=0x31;
            root["accepted_quests"]=JsonSerializer.SerializeToNode(ids);
            root["completed_quests"]=JsonSerializer.SerializeToNode(variant==3?ids:Array.Empty<uint>());
            if(variant>0){
                foreach(string key in new[]{"npc_quest_ready","wisdom_map_ready","quest_hunt_ready","story_map_ready","solo_duel_drills"})
                    root[key]=JsonSerializer.SerializeToNode(ids.ToDictionary(id=>id.ToString(),_=>true));
                root["epic_hunt_counts"]=JsonSerializer.SerializeToNode(hunts.ToDictionary(p=>p.Key.ToString(),p=>p.Value.Targets.Select((t,i)=>variant==1?Math.Max(0,t.Count-1):i==0?-1:int.MaxValue).ToArray()));
                root["quest_clear_counts"]=JsonSerializer.SerializeToNode(ids.ToDictionary(id=>id.ToString(),_=>variant==1?1:int.MaxValue));
                root["title_actions"]=JsonSerializer.SerializeToNode(ids.ToDictionary(id=>id.ToString(),_=>variant==1?1:int.MaxValue));
                root["solo_duel_wins"]=JsonSerializer.SerializeToNode(ids.ToDictionary(id=>id.ToString(),_=>variant==1?1:int.MaxValue));
                root["solo_duel_grade"]=2;root["quest_airship_used"]=true;root["duel_4745"]=new JsonObject{{"2",30}};
                root["tower_dazzlement"]=JsonSerializer.SerializeToNode(new{Tasks=new uint[]{6400,6401,6402,6403}});
                root["expert_job"]=new JsonObject{{"id",1},{"practice",11009}};
            }
            Add(prototype with{Level=100,StateJson=root.ToJsonString()},$"history-{variant}");
        }
        var forms=(Dictionary<uint,PetProgress.Form>)Field(typeof(PetProgress),"Forms");
        foreach(var (id,step) in PetProgress.Steps){
            var match=forms.FirstOrDefault(p=>p.Value.Kind==step.Kind&&!p.Value.Egg&&p.Value.Quest);
            if(match.Key==0)throw new InvalidOperationException($"Original quest pet form {id}");
            var root=JsonNode.Parse(prototype.StateJson)!.AsObject();root["level"]=100;
            root["accepted_quests"]=JsonSerializer.SerializeToNode(new[]{id});
            root["pet_inventory"]=JsonSerializer.SerializeToNode(new[]{new PetItem(1000,match.Key,900,Level:(byte)step.Level)});
            root["inventory"]=JsonSerializer.SerializeToNode(step.Material==0?Array.Empty<long[]>():new[]{new long[]{177,step.Material,step.Amount}});
            Add(prototype with{Level=100,StateJson=root.ToJsonString()},$"pet-{id}");
        }
        Console.WriteLine($"CSHARP_QUEST_PROGRESS_SOURCE_PASS profiles={cases.Count} objectives={ids.Length} packet=actual561");
        return cases.ToArray();
    }
}
