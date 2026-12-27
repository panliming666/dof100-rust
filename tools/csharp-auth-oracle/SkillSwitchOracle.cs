using System.Collections;
using System.Reflection;
using System.Security.Cryptography;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

internal static class NativeSkillSwitchOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private static readonly Lazy<JsonElement> Metadata=new(()=>JsonSerializer.SerializeToElement(NativeSkillSwitchMetadata.Read()));
    internal const int Count=16;
    private static readonly int[] Targets=Enumerable.Range(0,11).Concat(Enumerable.Range(12,12)).Append(25).Append(26).ToArray();
    private static int Equip(int target)=>CharStore.InternalSlotForActorSlot(target);
    private static uint Pet(){var forms=(IDictionary)typeof(PetProgress).GetField("Forms",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;var items=new List<uint>();foreach(DictionaryEntry p in forms)if(!(bool)p.Value!.GetType().GetProperty("Egg")!.GetValue(p.Value)!)items.Add((uint)p.Key);return items.Min();}
    private static void Contract(CharStore store,string owner,bool active){
        var old=typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;var next=old.GetType().GetMethod("StageRoster")!.Invoke(old,null)!;var property=old.GetType().GetProperty("PremiumExpirations")!;var values=(Dictionary<string,Dictionary<byte,long>>)property.GetValue(old)!;
        var personal=new Dictionary<byte,long>(values.GetValueOrDefault(owner)??new()){[22]=DateTimeOffset.UtcNow.ToUnixTimeSeconds()+(active?3600:-3600)};var copy=new Dictionary<string,Dictionary<byte,long>>(values){[owner]=personal};property.SetValue(next,copy);typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);
    }
    private static CharRow Row(CharStore store,CharRow prototype,int variant,long now){
        var row=NativeAppearanceOracle.Row(prototype with{Job=0,Level=100},0);var state=JsonNode.Parse(row.StateJson)!.AsObject();state["job"]=0;state["level"]=100;state["exp"]=CharStore.TotalExpForLevel(100);state["grow_type"]=0x11;state["tutorial_finished"]=true;state["ex_equip_slot_stat"]=19;
        var skills=SkillBranches.Initial(0x11,100,0).ToDictionary(r=>r[0],r=>(Level:r[1],Slot:r[2]));
        if(!skills.ContainsKey(38))skills[38]=(1,SkillCatalog.AllocateSlot(skills.Values.Select(p=>p.Slot).ToHashSet(),SkillBranches.Get(0,38,0x11).Active));
        state["skills"]=JsonSerializer.SerializeToNode(skills.Select(p=>new[]{p.Key,p.Value.Level,p.Value.Slot}).ToArray());
        var bag=new JsonArray();var equipment=new JsonArray();var avatars=new JsonArray();var worn=new JsonArray();
        foreach(int target in Targets.Where(t=>t is >=12 and <=25)){
            int slot=Equip(target);long item=Metadata.Value.GetProperty("Equipment").EnumerateObject().Select(p=>(Item:long.Parse(p.Name),Values:p.Value)).Where(p=>p.Item>0&&p.Item<uint.MaxValue&&p.Values[0].GetInt32()==slot&&p.Values[1].GetInt32()<=100&&p.Values[2].GetInt32()==9).Select(p=>p.Item).First(item=>store.CanPutOn(row with{StateJson=state.ToJsonString()},item,slot));
            bag.Add(new JsonArray(9+Array.IndexOf(Targets.Where(t=>t is >=12 and <=25).ToArray(),target),item,1));equipment.Add(new JsonArray(slot,item));
        }
        foreach(int target in Targets.Where(t=>t<=10)){
            long item=Metadata.Value.GetProperty("Avatars").EnumerateObject().Where(p=>p.Value.GetProperty("Slot").GetInt32()==target&&(p.Value.GetProperty("Jobs").GetInt32()&1)!=0).Select(p=>long.Parse(p.Name)).First();int ability=AvatarOptionRules.Default(item);
            avatars.Add(new JsonArray(target,item,3,0,1,ability));worn.Add(new JsonArray(target,item,3,0,ability));equipment.Add(new JsonArray(target,item));
        }
        state["inventory"]=bag;state["equipment"]=equipment;state["avatar_inventory"]=avatars;state["worn_avatars"]=worn;state["pet_inventory"]=JsonSerializer.SerializeToNode(new[]{new PetItem(0,Pet(),17),new PetItem(1000,Pet(),18)});
        row=row with{StateJson=state.ToJsonString()};var part=typeof(CharStore).GetMethod("SwitchPart",Private)!;var parts=new List<SkillSwitchCN.Part>();
        foreach(int target in Targets){byte list=target<=10?(byte)(target%2==0?1:3):target==26?(byte)(variant%2==0?7:3):(byte)(target%2==0?0:3);ushort slot=list==0?(ushort)(9+Array.IndexOf(Targets.Where(t=>t is >=12 and <=25).ToArray(),target)):list==7?(ushort)0:(ushort)target;
            parts.Add((SkillSwitchCN.Part?)part.Invoke(store,[row,(byte)target,list,slot])??throw new InvalidOperationException($"Original SwitchPart rejected complete source fixture target={target} list={list} slot={slot}"));
        }
        state[SkillSwitchCN.Key]=JsonSerializer.SerializeToNode(new SkillSwitchCN.Loadout(38,parts.ToArray()));var raw=state[SkillSwitchCN.Key]!.AsObject();var data=raw["Parts"]!.AsArray();
        switch(variant){
            case 0:state.Remove(SkillSwitchCN.Key);break;
            case 1:raw["Parts"]=new JsonArray();break;
            case 3:state["skills"]=JsonSerializer.SerializeToNode(skills.Where(p=>p.Key!=38).Select(p=>new[]{p.Key,p.Value.Level,p.Value.Slot}).ToArray());break;
            case 4:raw["Skill"]=65535;break;
            case 5:data[12]!["Item"]=data[12]!["Item"]!.GetValue<long>()+1;break;
            case 6:data[0]!["Mark"]=1;break;
            case 7:state["inventory"]!.AsArray()[0]!.AsArray()[2]=2;break;
            case 8:{long start=now-7*86400;state["avatar_inventory"]!.AsArray()[0]!.AsArray()[2]=1;state["avatar_inventory"]!.AsArray()[0]!.AsArray()[3]=start;data[0]!["Period"]=1;data[0]!["Mark"]=start;break;}
            case 9:state["avatar_inventory"]!.AsArray()[0]!.AsArray()[3]=long.MaxValue;state["avatar_inventory"]!.AsArray()[0]!.AsArray()[2]=1;data[0]!["Period"]=1;data[0]!["Mark"]=long.MaxValue;break;
            case 10:data[1]!["Target"]=0;break;
            case 11:raw["Parts"]=null;break;
            case 12:data.Add(data[0]!.DeepClone());break;
            case 13:data[0]!["Item"]=(long)uint.MaxValue;break;
            case 14:state[SkillSwitchCN.Key]=new JsonArray();break;
            case 15:raw["Skill"]=JsonNode.Parse("1.0");break;
        }
        return row with{StateJson=state.ToJsonString()};
    }
    internal static CharRow Seed(CharStore store,CharRow prototype,int variant){
        if(variant is <0 or >=Count)throw new ArgumentOutOfRangeException(nameof(variant));var row=Row(store,prototype,variant,DateTimeOffset.UtcNow.ToUnixTimeSeconds());
        var old=typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;var next=old.GetType().GetMethod("StageRoster")!.Invoke(old,null)!;
        next.GetType().GetProperty("Characters")!.SetValue(next,((List<CharRow>)old.GetType().GetProperty("Characters")!.GetValue(old)!).Select(r=>r.Id==row.Id&&r.AccountId==row.AccountId?row:r).ToList());
        foreach(string name in new[]{"SocialAccounts","AccountTutorialFlags"}){var property=next.GetType().GetProperty(name)!;var copy=Activator.CreateInstance(property.PropertyType,property.GetValue(old))!;((IDictionary)copy).Remove(row.AccountId);property.SetValue(next,copy);}
        typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);return row;
    }
    private static object Prune(CharStore store,CharRow prototype){
        var method=typeof(CharStore).GetMethod("DropMissingSwitchItems",BindingFlags.Static|BindingFlags.NonPublic)!;var cases=new List<object>();var pristine=Row(store,prototype,2,DateTimeOffset.UtcNow.ToUnixTimeSeconds());
        for(int variant=0;variant<32;variant++){
            long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var before=pristine;var next=JsonNode.Parse(pristine.StateJson)!.AsObject();var data=next[SkillSwitchCN.Key]!["Parts"]!.AsArray();
            switch(variant){
                case 1:next["inventory"]!.AsArray().RemoveAt(0);break;
                case 2:{var array=next["equipment"]!.AsArray();for(int i=array.Count-1;i>=0;i--)if(array[i]!.AsArray()[0]!.GetValue<int>()==17)array.RemoveAt(i);break;}
                case 3:next["avatar_inventory"]!.AsArray().RemoveAt(0);break;
                case 4:next["worn_avatars"]!.AsArray().RemoveAt(1);break;
                case 5:next["pet_inventory"]!.AsArray().RemoveAt(0);break;
                case 6:next["inventory"]!.AsArray()[0]!.AsArray()[2]=2;break;
                case 7:next["avatar_inventory"]!.AsArray()[0]!.AsArray()[4]=2;break;
                case 8:data[11]!["Mark"]=99;break;
                case 9:data[11]!["Period"]=-123;data[11]!["Ability"]=int.MaxValue;break;
                case 10:{long start=now-7*86400;next["avatar_inventory"]!.AsArray()[0]!.AsArray()[2]=1;next["avatar_inventory"]!.AsArray()[0]!.AsArray()[3]=start;data[0]!["Period"]=1;data[0]!["Mark"]=start;break;}
                case 11:before=before with{Job=1};next["job"]=1;break;
                case 12:next["inventory"]!.AsArray()[0]!.AsArray()[0]=65535;data[11]!["Slot"]=65535;break;
                case 13:{var array=next["equipment"]!.AsArray();for(int i=array.Count-1;i>=0;i--)if(array[i]!.AsArray()[0]!.GetValue<int>()==1)array.RemoveAt(i);break;}
                case 14:data[11]!["Target"]=255;break;
                case 15:data[^1]!["List"]=3;data[^1]!["Slot"]=65535;data[^1]!["Mark"]=18;break;
                case 16:next[SkillSwitchCN.Key]!["Skill"]=65535;break;
                case 17:{var root=JsonNode.Parse(before.StateJson)!.AsObject();root.Remove(SkillSwitchCN.Key);before=before with{StateJson=root.ToJsonString()};next["inventory"]!.AsArray().RemoveAt(0);break;}
                case 18:next.Remove(SkillSwitchCN.Key);break;
                case 19:data.Add(data[0]!.DeepClone());next["inventory"]=new JsonArray();break;
                case 20:next[SkillSwitchCN.Key]!["Parts"]=new JsonArray();next["pet_inventory"]="broken-pets";break;
                case 21:next["pet_inventory"]="broken-pets";break;
                case 22:case 23:foreach(string field in new[]{"inventory","equipment","avatar_inventory","worn_avatars","pet_inventory"})next[field]=new JsonArray();next[SkillSwitchCN.Key]!["Skill"]=variant==22?0:38;break;
                case 24:data[0]!["Mark"]=1;break;
                case 25:before=before with{StateJson=before.StateJson.Replace("\"skill_switch_cn\"","\"\\u0073kill_switch_cn\"",StringComparison.Ordinal)};next["inventory"]!.AsArray().RemoveAt(0);break;
                case 26:next["pet_inventory"]!.AsArray()[0]!["Serial"]=99;break;
                case 27:data[1]!["PreserveWhenPresent"]="legacy";break;
                case 28:data[1]!["PreserveWhenPresent"]="legacy";next["inventory"]!.AsArray().RemoveAt(0);break;
                case 29:data[0]!["Item"]=(long)uint.MaxValue;next["inventory"]=new JsonArray();break;
                case 30:{var copy=next["avatar_inventory"]!.AsArray()[0]!.DeepClone();copy.AsArray()[4]=2;next["avatar_inventory"]!.AsArray().Insert(0,copy);before=before with{StateJson=next.ToJsonString()};break;}
                case 31:{var copy=next["inventory"]!.AsArray()[0]!.DeepClone();copy.AsArray()[2]=2;next["inventory"]!.AsArray().Insert(0,copy);before=before with{StateJson=next.ToJsonString()};break;}
            }
            string planned=next.ToJsonString();string? after=null;bool rejected=false;try{after=(string)method.Invoke(null,[before,planned])!;}catch(TargetInvocationException error)when(error.InnerException is JsonException or InvalidOperationException or FormatException){rejected=true;}
            cases.Add(new{Name=$"switch-prune-{variant}",Variant=variant,Now=now,Before=before,Next=JsonSerializer.Deserialize<JsonElement>(planned),After=after==null?(JsonElement?)null:JsonSerializer.Deserialize<JsonElement>(after),Rejected=rejected,Retained=after==planned});
        }return cases;
    }
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype){
        var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"skill-switch-preview"));var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());var send=typeof(GameServer).GetMethod("SendSwitchInventoryAsync",Private)!;var cases=new List<object>();
        for(int variant=0;variant<Count;variant++){
            long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var row=Row(fixture.Store,prototype,variant,now);var before=row.StateJson;var view=fixture.Store.ActiveSwitch(row);using var stream=new MemoryStream();var session=new GameSession{Authed=true,Account=row.AccountId,Selected=row,Phase="Dungeon",Stream=stream};
            await (Task)send.Invoke(game,[stream,session,"switch-source-1361"] )!;stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
            cases.Add(new{Name=$"skill-switch-{variant}",Variant=variant,Now=now,Row=row,GrowthContract=fixture.Store.PremiumExpirations(row.AccountId).GetValueOrDefault((byte)22)>now,Loadout=view,Frames=frames,Unchanged=before==row.StateJson});
        }
        var wearCases=new List<object>();var small=Row(fixture.Store,prototype,2,DateTimeOffset.UtcNow.ToUnixTimeSeconds()) with{Level=1};
        {var state=JsonNode.Parse(small.StateJson)!.AsObject();state["level"]=1;small=small with{StateJson=state.ToJsonString()};}
        foreach(int slot in Enumerable.Range(11,13)){
            long item=Metadata.Value.GetProperty("Equipment").EnumerateObject().Where(p=>p.Value[0].GetInt32()==slot).Select(p=>long.Parse(p.Name)).FirstOrDefault(item=>WeaponRules.CanWear(small,item,slot,out int minimum)&&minimum>small.Level&&minimum<=small.Level+10);
            if(item==0)continue;foreach(bool active in new[]{false,true}){Contract(fixture.Store,small.AccountId,active);long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();wearCases.Add(new{Row=small,Item=item,Slot=slot,Now=now,GrowthContract=fixture.Store.PremiumExpirations(small.AccountId).GetValueOrDefault((byte)22)>now,Allowed=fixture.Store.CanPutOn(small,item,slot)});}
        }
        var references=new List<object>();
        for(int variant=0;variant<16;variant++){
            long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var row=Row(fixture.Store,prototype,2,now);var state=JsonNode.Parse(row.StateJson)!.AsObject();var data=state[SkillSwitchCN.Key]!["Parts"]!.AsArray();
            switch(variant){
                case 0:{var copy=state["inventory"]!.AsArray()[0]!.DeepClone();copy.AsArray()[2]=2;state["inventory"]!.AsArray().Insert(0,copy);break;}
                case 1:{var copy=state["avatar_inventory"]!.AsArray()[0]!.DeepClone();copy.AsArray()[4]=2;state["avatar_inventory"]!.AsArray().Insert(0,copy);break;}
                case 2:state["inventory"]!.AsArray().Add(new JsonArray(9,JsonNode.Parse("1.0"),1));break;
                case 3:state["equipment"]!.AsArray()[0]!.AsArray().Add("ignored-by-source-number-filter");break;
                case 4:data[11]!["Mark"]=99;break;
                case 5:case 6:{var choice=Metadata.Value.GetProperty("Avatars").EnumerateObject().First(p=>p.Value.GetProperty("Slot").GetInt32() is >=0 and <=10&&(p.Value.GetProperty("Jobs").GetInt32()&1)!=0&&(p.Value.GetProperty("Options").ValueKind==JsonValueKind.Null)==(variant==5));long item=long.Parse(choice.Name);int target=choice.Value.GetProperty("Slot").GetInt32();state["avatar_inventory"]!.AsArray()[target]!.AsArray()[1]=item;state["avatar_inventory"]!.AsArray()[target]!.AsArray()[5]=int.MaxValue;state["worn_avatars"]!.AsArray()[target]!.AsArray()[1]=item;state["worn_avatars"]!.AsArray()[target]!.AsArray()[4]=int.MaxValue;foreach(var raw in state["equipment"]!.AsArray())if(raw!.AsArray()[0]!.GetValue<int>()==target)raw.AsArray()[1]=item;data[target]!["Item"]=item;data[target]!["Ability"]=int.MaxValue;break;}
                case 7:data[^1]!["Mark"]=99;break;
                case 8:{uint egg=Metadata.Value.GetProperty("PetEggs").EnumerateArray().First().GetUInt32();state["pet_inventory"]!.AsArray()[0]!["Item"]=egg;data[^1]!["Item"]=egg;break;}
                case 9:state["avatar_inventory"]!.AsArray()[0]!.AsArray()[4]=2;break;
                case 10:data[0]!["Item"]=0;break;
                case 11:data[0]!["Slot"]=65536;break;
                case 12:{var value=state[SkillSwitchCN.Key]!.AsObject();value["parts"]=value["Parts"]!.DeepClone();value.Remove("Parts");break;}
                case 14:state["pet_inventory"]="broken-pets";break;
                case 15:state["grow_type"]=300;break;
            }
            row=row with{StateJson=state.ToJsonString()};if(variant==13)row=row with{StateJson=row.StateJson.Replace("\"skill_switch_cn\"","\"\\u0073kill_switch_cn\"",StringComparison.Ordinal)};
            SkillSwitchCN.Loadout? view=null;bool rejected=false;var frames=new List<byte[]>();
            try{view=fixture.Store.ActiveSwitch(row);using var stream=new MemoryStream();var session=new GameSession{Authed=true,Account=row.AccountId,Selected=row,Phase="Dungeon",Stream=stream};await (Task)send.Invoke(game,[stream,session,"switch-reference-source-1361"] )!;stream.Position=0;while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));}
            catch(Exception error)when(error is JsonException or FormatException or InvalidOperationException){rejected=true;}
            references.Add(new{Name=$"skill-switch-reference-{variant}",Variant=variant,Now=now,Row=row,GrowthContract=fixture.Store.PremiumExpirations(row.AccountId).GetValueOrDefault((byte)22)>now,Loadout=view,Frames=frames,Rejected=rejected});
        }
        var pruning=Prune(fixture.Store,prototype);string hash=Convert.ToHexString(SHA256.HashData(JsonSerializer.SerializeToUtf8Bytes(Metadata.Value))).ToLowerInvariant();
        Console.WriteLine($"CSHARP_SKILL_SWITCH_SOURCE_PASS cases={cases.Count} references={references.Count} wear={wearCases.Count} targets=25 stored=actual live-parts=actual publisher=N1361 metadata={hash}");
        return new{Schema=1,SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",MetadataSha256=hash,Cases=cases,WearCases=wearCases,References=references,PruneCases=pruning};
    }
}
