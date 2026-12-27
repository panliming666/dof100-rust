using System.Collections;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

internal static class NativePremiumStateOracle
{
    internal const int Count=16;
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private const string Other="premium-other-owner";
    private sealed record Scenario(int Job,byte Grow,int Level,int Primary,int Dependent,int[][] Skills,long Spent,string Kind);
    private static readonly Lazy<Scenario> Cascade=new(FindCascade);
    private static readonly Lazy<Scenario> Branch=new(FindBranch);
    private static object File(CharStore store)=>typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;
    private static object Property(CharStore store,string name)=>File(store).GetType().GetProperty(name)!.GetValue(File(store))!;
    private static Dictionary<int,(int Level,int Slot)> Floors(int job,byte grow,int level)=>SkillBranches.Initial(grow,level,job).ToDictionary(r=>r[0],r=>(r[1],r[2]));
    private static void Set(Dictionary<int,(int Level,int Slot)> skills,int job,byte grow,int id,int rank){var def=SkillBranches.Get(job,id,grow);int slot=skills.TryGetValue(id,out var prior)?prior.Slot:SkillCatalog.AllocateSlot(skills.Values.Select(s=>s.Slot).ToHashSet(),def.Active);skills[id]=(rank,slot);}
    private static long Price(int job,byte grow,Dictionary<int,(int Level,int Slot)> skills,Dictionary<int,(int Level,int Slot)> floors){long cost=0;foreach(var (id,s) in skills){if(ExpertJobs.IsSkill(id))continue;var def=SkillBranches.Get(job,id,grow);if(def==null||def.UsesTp)continue;for(int rank=floors.GetValueOrDefault(id).Level+1;rank<=s.Level;rank++)cost+=SkillCatalog.Cost(def,rank);}return cost;}
    private static Scenario Pack(int job,byte grow,int level,int primary,int dependent,Dictionary<int,(int Level,int Slot)> skills,long spent,string kind)=>new(job,grow,level,primary,dependent,skills.OrderBy(p=>p.Key).Select(p=>new[]{p.Key,p.Value.Level,p.Value.Slot}).ToArray(),spent,kind);
    private static Scenario FindCascade(){
        foreach(bool legacy in new[]{false,true})for(int job=0;job<16;job++)if(job is not (9 or 10))for(int branch=1;branch<=5;branch++)if(SkillBranches.HasBranch(job,branch))foreach(int stage in new[]{1,2,3,0}){
            byte grow=(byte)(stage*16+branch);int awakening=FixedSkillLevels.Awakening(job,grow);
            var defs=NativePremiumMetadata.SkillIds(job).Select(id=>(id,def:SkillBranches.Get(job,id,grow))).Where(p=>p.def!=null).ToDictionary(p=>p.id,p=>p.def);
            for(int level=1;level<=100;level++){
                var floors=Floors(job,grow,level);
                foreach(var (dependent,def) in defs){if(dependent is 174||dependent==awakening||ExpertJobs.IsSkill(dependent))continue;int free=floors.GetValueOrDefault(dependent).Level;int learned=legacy?SkillCatalog.Cap(def,level+5)+1:free+1;
                    if(learned<=free||learned>255||!legacy&&learned>SkillCatalog.Cap(def,level))continue;
                    for(int edge=0;edge+1<def.Prereq.Length;edge+=2){int pre=def.Prereq[edge],required=def.Prereq[edge+1];if(pre==174||ExpertJobs.IsSkill(pre)||!defs.TryGetValue(pre,out var basis))continue;
                        int before=pre==awakening?Math.Max(1,floors.GetValueOrDefault(pre).Level):SkillCatalog.Cap(basis,level+5);int after=pre==awakening?before:Math.Max(floors.GetValueOrDefault(pre).Level,SkillCatalog.Cap(basis,level));
                        if(before<=0||FixedSkillLevels.Rank(pre,after,awakening,level,false)>=required||FixedSkillLevels.Rank(pre,before,awakening,level,true)<required)continue;
                        var skills=new Dictionary<int,(int Level,int Slot)>(floors);Set(skills,job,grow,pre,before);Set(skills,job,grow,dependent,learned);
                        long spent=Price(job,grow,skills,floors);if(spent<=0)continue;return Pack(job,grow,level,pre,dependent,skills,spent,legacy?"legacy-dependent-cascade":"natural-dependent-cascade");
                    }
                }
            }
        }throw new InvalidDataException("No actual contract prerequisite cascade in the pinned skill tables");
    }
    private static Scenario FindBranch(){
        for(int job=0;job<16;job++)for(int branch=1;branch<=5;branch++)if(SkillBranches.HasBranch(job,branch)){
            byte grow=(byte)branch;const int level=100;var floors=Floors(job,grow,level);var shared=Floors(job,0,level);
            foreach(int id in NativePremiumMetadata.SkillIds(job)){if(id==174||ExpertJobs.IsSkill(id))continue;var current=SkillBranches.Get(job,id,grow);var prior=SkillBranches.Get(job,id,0);if(current==null||prior==null||current.UsesTp)continue;int cap=Math.Max(current.GrowMax0,floors.GetValueOrDefault(id).Level);int free=Math.Max(shared.GetValueOrDefault(id).Level,cap);int learned=Math.Max(cap+1,free+1);if(prior.GrowMax0<=cap||learned>Math.Max(shared.GetValueOrDefault(id).Level,SkillCatalog.Cap(prior,level+5)))continue;
                var skills=new Dictionary<int,(int Level,int Slot)>(floors);Set(skills,job,grow,id,learned);var ledger=floors.ToDictionary(p=>p.Key,p=>(Math.Max(p.Value.Level,shared.GetValueOrDefault(p.Key).Level),p.Value.Slot));foreach(var (skill,s) in shared)if(!ledger.ContainsKey(skill))ledger[skill]=s;
                long price=Price(job,grow,skills,ledger);if(price<=0)continue;return Pack(job,grow,level,id,0,skills,price,"legacy-base-branch-refund");
            }
        }throw new InvalidDataException("No actual branch-limit refund in the pinned skill tables");
    }
    private static CharRow Row(CharRow prototype,int variant){
        Scenario? scenario=variant>=8?variant==14?Branch.Value:Cascade.Value:null;
        if(variant is 6 or 7){var floors=Floors(0,0x11,60);scenario=Pack(0,0x11,60,0,0,floors,0,"fixed-awakening-contract-display");}
        var baseRow=scenario==null?prototype:prototype with{Job=scenario.Job,Level=scenario.Level};var row=NativeAppearanceOracle.Row(baseRow,0);var state=JsonNode.Parse(row.StateJson)!.AsObject();
        state["inventory"]=new JsonArray(new JsonArray(177,1065,5));
        if(scenario!=null){state["job"]=scenario.Job;state["level"]=scenario.Level;state["exp"]=CharStore.TotalExpForLevel(scenario.Level);state["grow_type"]=scenario.Grow;state["skills"]=JsonSerializer.SerializeToNode(scenario.Skills);state["sp_spent"]=scenario.Spent;state["tp_spent"]=0;
            if(variant==10){var done=CharStore.GetCompletedQuests(row).Append(6413u).Distinct();state["completed_quests"]=JsonSerializer.SerializeToNode(done);}
            if(variant==15)state["skills"]!.AsArray()[0]!.AsArray()[2]=255;
        }return row with{StateJson=state.ToJsonString()};
    }
    private static Dictionary<byte,long>? Contracts(int variant,long now){
        if(variant==1)return null;
        if(variant is 0 or 12)return new();
        if(variant==3)return new(){{97,now+9000},{84,now+8000},{22,now+7000}};
        if(variant==5)return new(){{255,now+9000},{0,now+7000},{130,long.MaxValue},{129,long.MaxValue},{128,long.MaxValue},{56,long.MaxValue},{97,now-60},{84,0},{27,now+3600},{22,now+7200}};
        if(variant==6)return new(){{254,now+9000},{127,now+8000},{27,now+3600},{1,long.MaxValue}};
        if(variant==15)return Enumerable.Range(0,256).Reverse().ToDictionary(kind=>(byte)kind,kind=>kind==27?now-60:now+600+kind*10);
        return new(){{27,variant is 4 or 7 or 9 or 10?now-60:variant==11?now:variant is 13 or 14?0:now+3600}};
    }
    private static CharStore.PcClaimDay? Claim(CharRow row,int variant,DateTimeOffset now){string day=CharStore.FatigueDay(now);return variant switch{
        0 or 1=>null,2=>new(day,true,false,[row.Id]),3=>new(day,true,true),4=>new(CharStore.FatigueDay(now.AddDays(-2)),true,true),5=>new(CharStore.FatigueDay(now.AddDays(2)),true,false,[row.Id+1]),6=>new(day,false,false,[row.Id+1]),7=>new("zzzzzzzz",true,false,[row.Id]),8=>new(day),9=>new(day,true),10=>new(CharStore.FatigueDay(now.AddDays(-2)),false,true),11=>new(day,false,true),12=>new(CharStore.FatigueDay(now.AddDays(2)),false,false,[row.Id,row.Id+1]),13=>new("",true,true),14=>new(null!,true,true),_=>new(day,false,false,[int.MinValue,-1,row.Id,row.Id,int.MaxValue])};}
    internal static CharRow Seed(CharStore store,CharRow prototype,int variant){
        if(variant is <0 or >=Count)throw new ArgumentOutOfRangeException(nameof(variant));var row=Row(prototype,variant);var now=DateTimeOffset.UtcNow;var old=File(store);var next=old.GetType().GetMethod("StageRoster")!.Invoke(old,null)!;
        var premium=new Dictionary<string,Dictionary<byte,long>>((Dictionary<string,Dictionary<byte,long>>)Property(store,"PremiumExpirations"));
        if(variant is 0 or 12)premium.Remove(row.AccountId);else premium[row.AccountId]=Contracts(variant,now.ToUnixTimeSeconds())!;premium[Other]=new(){{27,long.MaxValue},{255,long.MaxValue}};
        var claims=new Dictionary<string,CharStore.PcClaimDay>((Dictionary<string,CharStore.PcClaimDay>)Property(store,"PcRoomClaims"));
        if(variant==0)claims.Remove(row.AccountId);else claims[row.AccountId]=Claim(row,variant,now)!;claims[Other]=new("99991231",true,true,[row.Id]);
        next.GetType().GetProperty("PremiumExpirations")!.SetValue(next,premium);next.GetType().GetProperty("PcRoomClaims")!.SetValue(next,claims);
        foreach(string name in new[]{"SocialAccounts","AccountTutorialFlags"}){var property=next.GetType().GetProperty(name)!;var saved=property.GetValue(old);var copy=saved==null?Activator.CreateInstance(property.PropertyType)!:Activator.CreateInstance(property.PropertyType,saved)!;((IDictionary)copy).Remove(row.AccountId);property.SetValue(next,copy);}
        var rows=((List<CharRow>)Property(store,"Characters")).Select(r=>r.Id==row.Id&&r.AccountId==row.AccountId?row:r).ToList();next.GetType().GetProperty("Characters")!.SetValue(next,rows);typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);return row;
    }
    private static JsonElement Globals(CharStore store)=>JsonSerializer.SerializeToElement(new{PremiumExpirations=Property(store,"PremiumExpirations"),PcRoomClaims=Property(store,"PcRoomClaims")});
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype){
        var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"premium-preview"));NativeGuildOracle.Seed(fixture.Store,prototype,0);var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());var cases=new List<object>();
        for(int variant=0;variant<Count;variant++){
            var input=Seed(fixture.Store,prototype,variant);var before=Globals(fixture.Store);var row=fixture.Store.ReconcileGrowthAtSelection(input);using var stream=new MemoryStream();var session=new GameSession{Authed=true,Account=row.AccountId,Selected=row,Roster=fixture.Store.ListCharacters(row.AccountId),Perks=SoloPerks.Legacy,Phase="Town",GamePort=10019,Stream=stream};
            long now=0;var packets=new List<object>();
            for(int attempt=0;attempt<5;attempt++){
                stream.SetLength(0);stream.Position=0;var start=DateTimeOffset.UtcNow;
                await (Task)typeof(GameServer).GetMethod("SendPremiumContractsAsync",Private)!.Invoke(game,[stream,session])!;var end=DateTimeOffset.UtcNow;if(start.ToUnixTimeSeconds()!=end.ToUnixTimeSeconds())continue;now=end.ToUnixTimeSeconds();stream.Position=0;
                while(stream.Position<stream.Length){var frame=await Wire.ReadServerFrameAsync(stream,CancellationToken.None);packets.Add(new{Opcode=BitConverter.ToUInt16(frame,1),Body=frame.AsSpan(16).ToArray()});}break;
            }
            if(now==0)throw new InvalidOperationException("Could not capture a complete same-second premium publisher");
            byte[] Invoke(string name,params object[] extra)=>(byte[])typeof(GameServer).GetMethod(name,Private)!.Invoke(game,new object[]{session}.Concat(extra).ToArray())!;
            var adventure=fixture.Store.AdventureFor(row.AccountId);var graph=variant>=8&&variant!=14?Cascade.Value:variant==14?Branch.Value:null;
            cases.Add(new{Name=$"premium-{variant}",Variant=variant,Now=now,Input=input,Row=row,Globals=before,AfterGlobals=Globals(fixture.Store),Expirations=fixture.Store.PremiumExpirations(row.AccountId),Receipt=fixture.Store.PcDay(row.AccountId,DateTimeOffset.FromUnixTimeSeconds(now)),Packets=packets,Skill19=Invoke("SkillPacketFor"),Scene=Invoke("UserInfo637For",(byte)1,false),Selected=Invoke("SelectedUserInfo549For"),Town=Invoke("TownUserInfo549For"),AdventureLevel=adventure.Level,Scenario=graph});
        }
        var receipts=new List<object>();var flagCases=new List<object>();var current=typeof(CharStore).GetMethod("CurrentPcDay",BindingFlags.Static|BindingFlags.NonPublic)!;
        foreach(var at in new[]{new DateTimeOffset(2026,12,31,21,59,59,TimeSpan.Zero),new DateTimeOffset(2026,12,31,22,0,0,TimeSpan.Zero),new DateTimeOffset(2000,2,29,22,0,0,TimeSpan.Zero)})
            foreach(string? day in new[]{null,"","00000000","99999999","zzzzzzzz",CharStore.FatigueDay(at.AddDays(-1)),CharStore.FatigueDay(at),CharStore.FatigueDay(at.AddDays(1))})foreach(bool box in new[]{false,true}){
                var saved=new CharStore.PcClaimDay(day!,true,box,[prototype.Id,prototype.Id+1]);var receipt=(CharStore.PcClaimDay)current.Invoke(null,[saved,CharStore.FatigueDay(at)])!;
                receipts.Add(new{Now=at.ToUnixTimeSeconds(),Globals=new{PcRoomClaims=new Dictionary<string,CharStore.PcClaimDay>{{prototype.AccountId,saved}}},Owner=prototype.AccountId,Receipt=receipt});
                foreach(int room in new[]{0,1,2,3})foreach(int? selected in new int?[]{null,prototype.Id,prototype.Id+2}){
                    using var published=new MemoryStream();var session=new GameSession{Authed=true,Account=prototype.AccountId,Selected=selected.HasValue?prototype with{Id=selected.Value}:null!,Perks=new SoloPerks(room,false),Stream=published};
                    await (Task)typeof(GameServer).GetMethod("SendPcClaimStateAsync",Private)!.Invoke(game,[published,session,receipt])!;published.Position=0;
                    var login=await Wire.ReadServerFrameAsync(published,CancellationToken.None);var rental=await Wire.ReadServerFrameAsync(published,CancellationToken.None);
                    flagCases.Add(new{Now=at.ToUnixTimeSeconds(),Globals=new{PcRoomClaims=new Dictionary<string,CharStore.PcClaimDay>{{prototype.AccountId,saved}}},Owner=prototype.AccountId,Selected=selected,HasRewardGrade=session.Perks.HasRewardGrade,Epic=session.Perks.Epic,Login=login.AsSpan(16).ToArray(),Rental=rental.AsSpan(16).ToArray()});
                }
            }
        var bodyCases=new List<object>();var premiumList=typeof(GameServer).GetMethod("PremiumList",BindingFlags.Static|BindingFlags.NonPublic)!;
        foreach(int count in new[]{0,1,2,254,255,256}){
            var entries=Enumerable.Range(0,count).Select(i=>((byte)i,(i%5) switch{0=>0UL,1=>1UL,2=>(ulong)uint.MaxValue,3=>(ulong)uint.MaxValue+1,_=>ulong.MaxValue})).ToList();byte[]? body=null;bool rejected=false;
            try{body=(byte[])premiumList.Invoke(null,[entries])!;}catch(TargetInvocationException error)when(error.InnerException is OverflowException){rejected=true;}
            bodyCases.Add(new{Entries=entries.Select(e=>new{Type=e.Item1,Remaining=e.Item2}).ToArray(),Body=body,Rejected=rejected});
        }
        var failures=new List<object>();
        foreach(string raw in new[]{"null","{}","[]","42","{\"27\":1}","{\"027\":1}","{\"+27\":1}","{\" 27\":1}","{\"256\":1}","{\"-1\":1}","{\"27\":9223372036854775808}","{\"27\":1.0}","{\"27\":\"1\"}"}){
            bool rejected=false;Dictionary<byte,long>? decoded=null;try{decoded=JsonSerializer.Deserialize<Dictionary<byte,long>>(raw)??new();}catch(JsonException){rejected=true;}
            failures.Add(new{Globals=new JsonObject{["PremiumExpirations"]=new JsonObject{[prototype.AccountId]=JsonNode.Parse(raw)}},Owner=prototype.AccountId,Rejected=rejected,Expirations=decoded});
        }
        Console.WriteLine($"CSHARP_PREMIUM_STATE_SOURCE_PASS profiles={cases.Count} receipts={receipts.Count} flags={flagCases.Count} type-boundary={bodyCases.Count} contracts=actual claims=owner,character skill-reconcile=actual cascade={Cascade.Value.Job},{Cascade.Value.Grow},{Cascade.Value.Level},{Cascade.Value.Primary},{Cascade.Value.Dependent} branch={Branch.Value.Job},{Branch.Value.Grow},{Branch.Value.Primary}");
        return new{Schema=1,SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Cases=cases,ReceiptCases=receipts,FlagCases=flagCases,BodyCases=bodyCases,ParseCases=failures};
    }
}
