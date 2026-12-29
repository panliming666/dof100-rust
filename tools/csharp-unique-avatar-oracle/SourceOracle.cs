using FreshRoot;
using MySqlConnector;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

// Real original Store entry. No Random.Shared patch, supplied reward, or
// reconstructed response is injected into the original implementation.
internal static class NativeUniqueAvatarSourceOracle
{
    private const BindingFlags Private = BindingFlags.Instance | BindingFlags.NonPublic;
    internal static string Stage { get; private set; } = "preflight";
    internal static object Read(string directory)
    {
        string connection = Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION") ?? "";
        var options = new MySqlConnectionStringBuilder(connection);
        if (options.Server != "127.0.0.1" || options.Port != 33360 ||
            !Regex.IsMatch(options.UserID, "^cn100_unique_[a-f0-9]{12}$") ||
            !Regex.IsMatch(options.Database, "^dnf100_unique_source_[0-9]{23}$"))
            throw new InvalidDataException("Explicit isolated unique-avatar Source database");
        var config = new AppConfig(); CharStore.InitializeMySql(config);
        var log = new FileLog(Path.Combine(directory,"source-log"));
        var store = new CharStore(config,log,Path.Combine(directory,"source-world"));
        if (store.Counts() != (0,0)) throw new InvalidDataException("Fresh unique-avatar Source database");
        using var sql = new MySqlConnection(connection); sql.Open();
        string Scalar(string command) { using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!; }
        void Sql(string command) {using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
        long Revision()=>long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1"));
        JsonElement World()=>JsonSerializer.Deserialize<JsonElement>(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"));
        JsonElement Physical(int id)=>JsonSerializer.Deserialize<JsonElement>(Scalar($"SELECT snapshot_json FROM cn100_characters WHERE character_id={id}"));
        JsonElement[] Rows(string command){using var q=new MySqlCommand(command,sql);using var reader=q.ExecuteReader();var rows=new List<JsonElement>();while(reader.Read())rows.Add(JsonSerializer.Deserialize<JsonElement>(reader.GetString(0)));return rows.ToArray();}
        object Snapshot()=>new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value"),
            Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value"),Revision=Revision(),Globals=World(),
            Documents=Rows("SELECT JSON_OBJECT('Key',document_key,'Revision',revision,'Payload',CAST(payload AS JSON)) FROM cn100_documents ORDER BY document_key")};
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
        var data=typeof(CharStore).GetMethod("AdventureData",Private)!;
        var saveAccount=typeof(CharStore).GetMethod("SaveAdventureData",Private)!;
        var saveRow=typeof(CharStore).GetMethod("SaveRosterRow",Private)!;
        var rules=typeof(AvatarServices).GetProperty("Ranges",BindingFlags.Static|BindingFlags.NonPublic)!.GetMethod!.CreateDelegate<RangeReader>()().ToArray();
        var catalogLazy=typeof(AvatarCraftCatalog).GetField("Data",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;
        var catalog=catalogLazy.GetType().GetProperty("Value")!.GetValue(catalogLazy)!;
        var entries=(System.Collections.IDictionary)catalog.GetType().GetProperty("Entries")!.GetValue(catalog)!;
        var cases=new List<object>();int commits=0, failures=0;
        for(int job=0;job<16;job++)
        {
            string owner="unique_owner_"+job;
            if(!store.CreateAccount(owner,"economy-test-only"))throw new InvalidDataException("Unique source account");
            var created=store.CreateCharacter(owner,"Unique"+job,job:job,slot:0)??throw new InvalidDataException("Unique source character");
            var rare=entries.Keys.Cast<object>().Select(Convert.ToInt64).Order().First(item=>
                AvatarCraftCatalog.Find(job,item) is {Grade:3,Part:>=0 and <=7} && !MayRewardsCN.PandaOutfit(item));
            var primary=AvatarCraftCatalog.Find(job,rare)!;
            var advanced=new List<long>();for(int offset=0;offset<rules.Length;offset+=6)
                if(rules[offset+4]==2 && (rules[offset+2]&(1<<job))!=0 && !MayRewardsCN.PandaOutfit(rules[offset]))advanced.Add(rules[offset]);
            if(advanced.Count<2)throw new InvalidDataException("Original advanced source inputs");
            void Step(int mode,int roll,int gauge,string name,Action<JsonObject>? mutate=null,Action<int[]>? request=null,
                bool saved=true,bool sqlFault=false,bool stale=false,bool shorten=false)
            {
                Stage="unique-case-"+cases.Count;
                var current=store.FindCharacter(created.Id)!;
                var state=JsonNode.Parse(current.StateJson)!.AsObject();
                foreach(string key in new[]{"avatar_dyes","avatar_locks","avatar_emblems","avatar_sockets","equipment_lock","inventory_locks","sort_lock",
                    "unsealed","durability","equipment_craft","change_ability","skill_switch_cn","avatar_expansion_stage"})state.Remove(key);
                state["tutorial_finished"]=true;state["worn_avatars"]=new JsonArray();state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();
                state["inventory"]=new JsonArray(new JsonArray(121,490706388L,12));
                var avatars=new JsonArray(new JsonArray(0,rare,3,123,1,-987));
                if(mode==2)avatars.Add(new JsonArray(1,rare,3,124,1,99999));
                if(mode==1){avatars.Add(new JsonArray(1,advanced[0],3,124,1,-123));avatars.Add(new JsonArray(2,advanced[1],3,125,1,99999));}
                state["avatar_inventory"]=avatars;
                state["avatar_dyes"]=new JsonObject{["0"]=new JsonObject{["Item"]=rare,["Period"]=3,["Started"]=123,["Color"]=500,["OldField"]=true}};
                mutate?.Invoke(state);
                if(commit.Invoke(store,[current,state.ToJsonString()])==null)throw new InvalidDataException("Original unique source seed");
                object account=data.Invoke(store,[owner])!;
                var accountJson=JsonSerializer.SerializeToNode(account)!.AsObject();accountJson["UniqueGauge"]=gauge;
                saveAccount.Invoke(store,[owner,accountJson.Deserialize(account.GetType())]);
                var row=store.FindCharacter(created.Id)!;
                int product=(int)UniqueAvatarRules.Product(1,job,primary.Part,primary.CloneItem==0);
                int ability=Enumerable.Range(0,255).First(option=>AvatarOptionRules.CanPurchase(row,product,option)&&
                    (AvatarOptionRules.TryDefinition(product,out _)||AvatarCraftCatalog.For(job,primary.Part)?.Abilities.Contains(option)==true));
                int[] values=[mode,mode==1?-1:121,mode==1?1:0,mode==1?2:1,0,product,ability,1];request?.Invoke(values);
                byte[] body=Enumerable.Repeat((byte)0x66,13).Concat(values.SelectMany(BitConverter.GetBytes)).ToArray();
                if(shorten)body=body[..44];
                if(stale)
                {
                    var altered=row with {StateJson=JsonSerializer.Serialize(JsonSerializer.Deserialize<JsonElement>(row.StateJson),new JsonSerializerOptions{WriteIndented=true})};
                    // SaveRosterRow uses the complete global roster index.
                    var file=typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;
                    var all=(System.Collections.IList)file.GetType().GetProperty("Characters")!.GetValue(file)!;
                    int index=Enumerable.Range(0,all.Count).First(i=>((CharRow)all[i]!).Id==row.Id);
                    saveRow.Invoke(store,[index,altered]);
                    if(store.FindCharacter(row.Id)!.StateJson==row.StateJson)throw new InvalidDataException("Source real raw stale witness");
                }
                var before=Physical(row.Id);var worldBefore=World();long revision=Revision();var databaseBefore=Snapshot();
                if(sqlFault)Sql("CREATE TRIGGER unique_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated unique failure'");
                // Start at the real second's leading edge, without replacing
                // the clock the original method reads. Keep the strict range
                // check below: an unexpectedly slow operation still fails.
                while(DateTimeOffset.UtcNow.Millisecond>100)Thread.Sleep(2);
                long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();CharStore.UniqueResult? result;
                try{result=store.UpgradeAvatar(row,body,roll);}finally{if(sqlFault)Sql("DROP TRIGGER unique_fault");}
                long after=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
                if(result!=null && result.Upgraded && now!=after)throw new InvalidDataException("Unique success crossed trusted second; rerun fresh isolated fixture");
                if((result!=null)!=saved || Revision()!=revision+(saved?1:0))throw new InvalidDataException("Original unique save witness");
                if(!saved && (Physical(row.Id).GetRawText()!=before.GetRawText()||World().GetRawText()!=worldBefore.GetRawText()))
                    throw new InvalidDataException("Original unique rejection changed authority");
                if(result!=null){commits++;if(!result.Upgraded)failures++;}
                cases.Add(new{Name=name,Job=job,Mode=mode,Roll=roll,Gauge=gauge,Now=now,ClockAfter=after,Body=body,
                    Row=row,Before=before,After=Physical(row.Id),WorldBefore=worldBefore,WorldAfter=World(),RevisionBefore=revision,
                    RevisionAfter=Revision(),Saved=saved,SqlFault=sqlFault,Stale=stale,Result=result,
                    DatabaseBefore=databaseBefore,DatabaseAfter=Snapshot()});
            }
            for(int mode=0;mode<3;mode++)foreach(int roll in new[]{0,9999})Step(mode,roll,job%5,$"job{job}-mode{mode}-roll{roll}");
            if(job!=0)continue;
            Step(0,9999,-1,"negative-gauge",saved:false);Step(0,9999,5,"overflow-gauge",saved:false);
            Step(0,9999,0,"short-body",shorten:true,saved:false);
            Step(0,9999,0,"invalid-mode",request:v=>v[0]=3,saved:false);
            Step(0,9999,0,"invalid-ability",request:v=>v[6]=255,saved:false);
            Step(0,9999,0,"invalid-season",request:v=>v[7]=3,saved:false);
            Step(0,9999,0,"invalid-product",request:v=>v[5]++,saved:false);
            Step(0,9999,0,"invalid-slot",request:v=>v[2]=480,saved:false);
            Step(1,9999,0,"advanced-material-present",request:v=>v[1]=121,saved:false);
            Step(1,9999,0,"advanced-reused-target",request:v=>v[2]=0,saved:false);
            Step(2,9999,0,"same-rare-slot",request:v=>v[3]=0,saved:false);
            Step(0,9999,0,"avatar-locked",mutate:s=>s["avatar_locks"]=new JsonObject{["0"]=false},saved:false);
            Step(0,9999,0,"crystal-locked",mutate:s=>s["inventory_locks"]=new JsonObject{["121"]=false},saved:false);
            Step(0,9999,0,"null-tint",mutate:s=>s["avatar_dyes"]!["0"]=null,saved:false);
            Step(0,9999,0,"wrong-tint",mutate:s=>s["avatar_dyes"]!["0"]!["Started"]=124,saved:false);
            Step(0,9999,0,"emblems-present",mutate:s=>s["avatar_emblems"]=new JsonObject(),saved:false);
            Step(0,9999,0,"sockets-present",mutate:s=>s["avatar_sockets"]=new JsonArray(),saved:false);
            Step(0,9999,0,"stacked-avatar",mutate:s=>s["avatar_inventory"]![0]![4]=2,saved:false);
            Step(0,9999,0,"timed-avatar",mutate:s=>s["avatar_inventory"]![0]![2]=1,saved:false);
            Step(0,9999,0,"duplicate-avatar",mutate:s=>s["avatar_inventory"]!.AsArray().Add(s["avatar_inventory"]![0]!.DeepClone()),saved:false);
            Step(2,9999,4,"sql-rollback",sqlFault:true,saved:false);
            Step(2,9999,4,"raw-stale",stale:true,saved:false);
            Step(1,9999,3,"emblem-capacity",mutate:s=>s["inventory_locks"]=new JsonObject(Enumerable.Range(289,56).Select(slot=>new KeyValuePair<string,JsonNode?>(slot.ToString(),JsonValue.Create(false)))),saved:false);
            Step(0,0,4,"legacy-quick-crystal",mutate:s=>s["inventory"]![0]![0]=3,request:v=>v[1]=3);
            Step(2,9999,4,"consumed-attributes",mutate:s=>{s["unsealed"]=new JsonObject{["121"]=1};s["durability"]=new JsonObject{["121"]=7};s["equipment_craft"]=new JsonObject{["121"]=new JsonObject{["Old"]=true}};});
        }
        if(cases.Count!=121||commits!=98||failures!=32)throw new InvalidDataException("Unique source case accounting");
        Console.WriteLine($"CSHARP_FD72_UNIQUE_AVATAR_STORE_PASS cases={cases.Count} commits={commits} failures={failures}");
        return new{Cases=cases,Commits=commits,Failures=failures};
    }
}
