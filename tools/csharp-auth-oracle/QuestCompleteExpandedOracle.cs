using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class NativeQuestCompleteExpandedOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private const string SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
    private sealed record Specification(string Name, ushort Quest, int Job, byte Grow, int Level, ushort Choice, bool Success, int Variant=0);
    private static long Revision(string connection){
        using var db=new MySqlConnection(connection);db.Open();
        using var cmd=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",db);return Convert.ToInt64(cmd.ExecuteScalar());
    }
    private static JsonElement ReadJson(string connection,string query){
        using var db=new MySqlConnection(connection);db.Open();
        using var cmd=new MySqlCommand(query,db);return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);
    }
    private static JsonElement[] Rows(string connection){
        using var db=new MySqlConnection(connection);db.Open();
        using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters ORDER BY slot_value,character_id",db);
        using var reader=cmd.ExecuteReader();var rows=new List<JsonElement>();
        while(reader.Read())rows.Add(JsonSerializer.Deserialize<JsonElement>(reader.GetString(0)));
        return rows.ToArray();
    }
    private static void Sql(string connection,string query){
        using var db=new MySqlConnection(connection);db.Open();
        using var cmd=new MySqlCommand(query,db);cmd.ExecuteNonQuery();
    }
    private static byte[] Request(ushort quest,ushort choice)=>[34,0,(byte)quest,(byte)(quest>>8),(byte)choice,(byte)(choice>>8)];
    internal static async Task Run(string outputFile){
        var options=new MySqlConnectionStringBuilder(Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION"));
        if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||
            !Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$")||string.IsNullOrEmpty(options.Password))
            throw new InvalidOperationException("Dedicated quest C34 expanded fixture required");
        if(Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=SourceCommit)throw new InvalidOperationException("Source commit mismatch");
        string rustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
        if(!Regex.IsMatch(rustCommit,"^[0-9a-f]{40}$"))throw new InvalidOperationException("Rust commit mismatch");
        string workspace=Environment.GetEnvironmentVariable("GITHUB_WORKSPACE")??throw new InvalidOperationException("Action workspace required");
        string resource=Path.Combine(workspace,"apps/native-host/resources/native-entry");
        var reward=JsonNode.Parse(File.ReadAllText(Path.Combine(resource,"quest-complete-rewards.json")))!.AsObject();
        var data=reward["Quests"]!.AsObject();
        if(data.Count!=112)throw new InvalidDataException("Exact ordinary expanded ID set");
        var quest=JsonNode.Parse(File.ReadAllText(Path.Combine(resource,"quest-catalog.json")))!.AsObject()["Rows"]!.AsArray()
            .ToDictionary(x=>x!["Id"]!.GetValue<ushort>(),x=>x!.AsObject());
        // Independently compare source runtime item rules, not just extracted PVF categories.
        var stack=typeof(CharStore).GetMethod("StackCapacity",BindingFlags.Static|BindingFlags.NonPublic)!;
        int checkedItems=0;
        foreach(var kv in reward["ItemCats"]!.AsObject()){
            long item=long.Parse(kv.Key);int cat=kv.Value!.GetValue<int>();
            var range=CharStore.CategoryRange(item);
            bool gear=QuestRewards.IsEquipment(item)||EquipmentMetadata.WornSlot(item)>=0;
            if(range.Start!= (gear?9:cat switch{2=>65,3=>121,4=>177,_=>-1}) ||
                (!gear&&(CharStore.SeparateCopies(item)||(long)stack.Invoke(null,[item])! != int.MaxValue)) ||
                EquipmentMetadata.Rarity(item)>=7 || CharStore.IsRune(item)||CharStore.IsTalisman(item)||CharStore.FixedCubeSlot(item)>=0)
                throw new InvalidDataException($"Unverified source reward placement item={item} cat={cat} range={range} gear={gear}");
            checkedItems++;
        }
        string output=Path.GetFullPath(outputFile);Directory.CreateDirectory(Path.GetDirectoryName(output)!);
        var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"quest-expanded-source-log"));
        var config=new AppConfig();CharStore.InitializeMySql(config);
        var initial=new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"quest-expanded-source"));
        if(initial.Counts()!=(0,0)||!initial.CreateAccount("quest_account",FixtureCredentials.LoginSecret))throw new InvalidOperationException("Source seed");
        // Job9 starts at roster index0 for the real TCP follow-up.
        int[] jobs=[9,..Enumerable.Range(0,16).Where(j=>j!=9)];
        for(int slot=0;slot<jobs.Length;slot++)
            _=initial.CreateCharacter("quest_account","Quest"+jobs[slot],jobs[slot],slot,0)??throw new InvalidOperationException("Source career "+jobs[slot]);
        var account=ReadJson(options.ConnectionString,"SELECT snapshot_json FROM cn100_accounts WHERE account_id='quest_account'");
        var specs=new List<Specification>{
            new("tcp-selectable",3921,9,0,40,0,true),
        };
        var selectedIds=new HashSet<ushort>();
        var careerIds=new HashSet<ushort>();
        var selectableIds=new HashSet<ushort>();
        foreach(var (key,value) in data){
            ushort id=ushort.Parse(key);var meta=quest[id];int level=Math.Max(2,meta["Min"]!.GetValue<int>());
            if(meta["AccountWide"]!.GetValue<bool>()||meta["Awakening"]!.GetValue<int>()!=0||meta["EquipSlotBit"]!.GetValue<int>()!=0||
                meta["Event"]!.GetValue<int>()!=0||meta["EventOnly"]!.GetValue<bool>()||meta["Chain"]!.GetValue<int>() is 10 or 20 ||
                EpicQuests.IsMapStep(id) || LevelStory.EventStep(id) || id is 3158 or 3187 or 3181 or 3182 or 3209)
                throw new InvalidDataException("Nonordinary candidate "+id);
            var fix=value?["Fix"]?.AsArray();var sel=value?["Sel"]?.AsArray();
            bool filtered=fix!=null&&fix.Any(x=>x![2]!.GetValue<int>()>=0);
            if(filtered)careerIds.Add(id);
            if(sel?.Count>0)selectableIds.Add(id);
            specs.Add(new("catalog-"+id,id,9,0,level,sel?.Count>0?(ushort)0:ushort.MaxValue,true));
            if(filtered){
                for(int job=0;job<16;job++){
                    // Branch0 and branch1 cover the original base/promoted filters.
                    // Jobs9/10 deliberately retain the source normalization of raw1.
                    specs.Add(new($"career-{id}-{job}-0",id,job,0,level,ushort.MaxValue,true));
                    specs.Add(new($"career-{id}-{job}-1",id,job,1,level,ushort.MaxValue,true));
                }
            }
            if(sel?.Count>0){
                for(int job=0;job<16;job++){
                    bool Matches(JsonNode? x)=>x![2]!.GetValue<int>() is -1||x[2]!.GetValue<int>()==job;
                    var allowed=sel.Select((x,index)=>(x,index)).Where(v=>Matches(v.x)).ToArray();
                    if(allowed.Length==0)throw new InvalidDataException($"Missing source selection for {id}/{job}");
                    specs.Add(new($"choice-{id}-{job}-first",id,job,0,level,0,true));
                    specs.Add(new($"choice-{id}-{job}-last",id,job,0,level,(ushort)(allowed.Length-1),true));
                    var fallback=allowed.FirstOrDefault(v=>v.index>=allowed.Length);
                    if(fallback.x!=null)specs.Add(new($"choice-{id}-{job}-raw",id,job,0,level,(ushort)fallback.index,true));
                }
                specs.Add(new($"choice-{id}-absent",id,9,0,level,ushort.MaxValue,false));
                specs.Add(new($"choice-{id}-out-of-range",id,9,0,level,65000,false));
                specs.Add(new($"choice-{id}-full",id,9,0,level,0,false,1));
            }
            selectedIds.Add(id);
        }
        specs.Add(new("repeat-completed",3921,9,0,40,0,false,2));
        specs.Add(new("missing-hunt",3921,9,0,40,0,false,3));
        specs.Add(new("locked-material",5928,9,0,65,0,false,4));
        specs.Add(new("fault",3921,9,0,40,0,false,5));
        specs.Add(new("stale",3921,9,0,40,0,false,6));
        var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;
        var register=typeof(GameServer).GetMethod("RegisterOnline",Private)!;
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        var cases=new List<object>();int successes=0;
        foreach(var spec in specs){
            var fixture=NativeGameOracle.PreviewStore(options.ConnectionString,log,Path.Combine(Path.GetDirectoryName(output)!,"quest-expanded-preview"));
            string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var row=fixture.Store.ListCharacters("quest_account").Single(r=>r.Job==spec.Job);
            var state=JsonNode.Parse(row.StateJson)!.AsObject();
            state["level"]=spec.Level;state["exp"]=CharStore.TotalExpForLevel(spec.Level);
            state["grow_type"]=spec.Grow;
            state["skills"]=JsonSerializer.SerializeToNode(SkillBranches.Initial(CharStore.NormalizeCareer(spec.Job,spec.Grow),spec.Level,spec.Job));
            state["tutorial_finished"]=true;
            var meta=quest[spec.Quest];var done=meta["Previous"]!.AsArray().Select(x=>x!.GetValue<uint>()).ToList();
            var active=new List<uint>{spec.Quest};
            uint parent=EpicQuests.ParentOf(spec.Quest);
            if(parent!=0){active.Insert(0,parent);
                foreach(uint child in EpicQuests.RequiredSubs(parent)){if(child==spec.Quest)break;done.Add(child);}
            }
            if(EpicQuests.NeedsAllSteps(spec.Quest))done.AddRange(EpicQuests.RequiredSubs(spec.Quest));
            if(spec.Variant==2){active.Remove(spec.Quest);done.Add(spec.Quest);}
            state["completed_quests"]=JsonSerializer.SerializeToNode(done.Distinct());
            state["accepted_quests"]=JsonSerializer.SerializeToNode(active);
            if(spec.Variant!=3){
                state["wisdom_map_ready"]=JsonSerializer.SerializeToNode(new Dictionary<uint,bool>{{spec.Quest,true}});
                state["npc_quest_ready"]=JsonSerializer.SerializeToNode(new Dictionary<uint,bool>{{spec.Quest,true}});
                state["epic_hunt_counts"]=JsonSerializer.SerializeToNode(new Dictionary<uint,int[]>{{spec.Quest,new[]{1000,1000,1000,1000,1000,1000}}});
                state["quest_clear_counts"]=JsonSerializer.SerializeToNode(new Dictionary<uint,int>{{spec.Quest,1000}});
            }
            int[] costs=NpcQuests.Handles(spec.Quest)?NpcQuests.Items(spec.Quest):QuestCollectionDrops.Get(spec.Quest)?.Requirements??[];
            var bag=new List<long[]>();var used=new HashSet<int>();int gold=1000000;
            for(int i=0;i<costs.Length;i+=2){
                int item=costs[i],count=costs[i+1];
                if(item==0){gold=checked(gold+count);continue;}
                var range=CharStore.CategoryRange(item);
                if(range.Start>=363)throw new InvalidDataException("Shared material excluded "+spec.Quest);
                int slot=Enumerable.Range(range.Start,32).First(s=>used.Add(s));
                bag.Add([slot,item,count]);
            }
            if(spec.Variant==1){foreach(int slot in Enumerable.Range(9,32)){if(used.Add(slot))bag.Add([slot,20002,1]);}}
            if(spec.Variant==4){int slot=(int)bag[0][0];state["inventory_locks"]=JsonSerializer.SerializeToNode(new Dictionary<int,bool>{{slot,true}});}
            state["inventory"]=JsonSerializer.SerializeToNode(bag);state["gold"]=gold;
            row=(CharRow)commit.Invoke(fixture.Store,[row,state.ToJsonString(),spec.Level])!;
            using var stream=new MemoryStream();
            var s=new GameSession{Authed=true,Account=row.AccountId,Selected=row,Roster=fixture.Store.ListCharacters(row.AccountId),Phase="Town",Perks=SoloPerks.Legacy,GamePort=10019,Stream=stream};
            s.AcceptedQuests.AddRange(CharStore.GetAcceptedQuests(row));
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());register.Invoke(game,[s]);
            if(spec.Variant==6){var concurrent=JsonNode.Parse(row.StateJson)!.AsObject();concurrent["gm_sp"]=7;_=commit.Invoke(fixture.Store,[row,concurrent.ToJsonString(),row.Level]);}
            var before=Rows(sql);var globals=ReadJson(sql,"SELECT globals_json FROM cn100_world");long rev=Revision(sql);
            if(spec.Variant==5)Sql(sql,"CREATE TRIGGER quest_expanded_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='quest expanded save failed'");
            byte[] body=Request(spec.Quest,spec.Choice);
            try{var args=new object?[core.GetParameters().Length];args[0]=stream;args[1]=s;args[2]="quest-expanded-fixture";args[3]=(ushort)34;args[4]=body;await (Task)core.Invoke(game,args)!;}
            finally{if(spec.Variant==5)Sql(sql,"DROP TRIGGER quest_expanded_fault");}
            stream.Position=0;var frames=new List<byte[]>();
            while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
            var ack=frames.SingleOrDefault(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==34)??throw new InvalidDataException("Source C34 missing "+spec.Name);
            if((ack[16]==1)!=spec.Success)throw new InvalidDataException($"Expected source {spec.Success} but got {ack[16]}: {spec.Name}, objective={CharStore.QuestRemaining(row,spec.Quest)}");
            if(spec.Success)successes++;
            cases.Add(new{spec.Name,spec.Quest,spec.Job,spec.Grow,spec.Choice,spec.Success,Body=body,Fault=spec.Variant==5,SelectedBefore=row,SelectedAfter=s.Selected,
                BeforeRows=before,AfterRows=Rows(sql),BeforeRevision=rev,AfterRevision=Revision(sql),BeforeGlobals=globals,AfterGlobals=ReadJson(sql,"SELECT globals_json FROM cn100_world"),
                Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Frames=frames});
        }
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit,RustCommit=rustCommit,Account=account,ItemRules=checkedItems,CatalogIds=selectedIds,CareerIds=careerIds,SelectableIds=selectableIds,Cases=cases}));
        Console.WriteLine($"CSHARP_QUEST_EXPANDED_SOURCE_PASS ids={selectedIds.Count} career-ids={careerIds.Count} selectable-ids={selectableIds.Count} item-rules={checkedItems} cases={cases.Count} successful={successes} careers=16");
    }
}
