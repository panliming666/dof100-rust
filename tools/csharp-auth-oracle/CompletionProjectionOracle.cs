using System.Collections;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeCompletionProjectionOracle
{
    internal const int Count=17;
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private static object File(CharStore store)=>typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;
    private static (long Revision,JsonElement Globals) World(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",db);using var r=cmd.ExecuteReader();if(!r.Read())throw new InvalidDataException("Completion world missing");return(r.GetInt64(0),JsonSerializer.Deserialize<JsonElement>(r.GetString(1)));}
    private static CharRow Physical(string connection,CharRow row){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id AND account_id=@owner",db);cmd.Parameters.AddWithValue("id",row.Id);cmd.Parameters.AddWithValue("owner",row.AccountId);return JsonSerializer.Deserialize<CharRow>((string)cmd.ExecuteScalar()!)!;}
    private static CharRow[] Roster(string connection,string owner){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE account_id=@owner ORDER BY ordinal_value,character_id",db);cmd.Parameters.AddWithValue("owner",owner);using var reader=cmd.ExecuteReader();var rows=new List<CharRow>();while(reader.Read())rows.Add(JsonSerializer.Deserialize<CharRow>(reader.GetString(0))!);return rows.ToArray();}
    private static uint Terminal(int job,byte grow,int route=0){var profile=AwakeningProfiles.Get(job,grow&15,grow>>4);var routes=profile?.Routes?.Where(r=>r.Length>0).ToArray()??[];return routes.Length==0?0:routes[Math.Min(route,routes.Length-1)][^1];}
    internal static CharRow Row(CharRow prototype,int variant){
        if(variant is <0 or >=Count)throw new ArgumentOutOfRangeException(nameof(variant));
        byte grow=variant switch{<=6=>0,9=>33,10=>49,_=>17};int level=variant==10?100:90;
        var row=NativeAppearanceOracle.Row(prototype with{Job=0,Level=level},0);var s=JsonNode.Parse(row.StateJson)!.AsObject();
        foreach(string key in new[]{"watched_cutscenes","skill_commands","gm_sp","gm_tp","solo_duel_tp","skill_switch","skill_presets"})s.Remove(key);
        s["job"]=0;s["level"]=level;s["exp"]=CharStore.TotalExpForLevel(level);s["grow_type"]=grow;s["tutorial_finished"]=true;s["inventory"]=new JsonArray(new JsonArray(177,1065,5));s["ex_equip_slot_stat"]=0;s["sp_spent"]=variant==13?1234:73;s["tp_spent"]=0;
        uint[] completed=variant switch{
            1=>[674],2=>[649],3=>[649,674,649],4=>[675,650],5=>[2636],6=>[2636,674,649,675,650,2635,649],
            8 or 9 or 10 or 15=>[Terminal(0,grow)],11=>[Terminal(0,grow,1)],16=>[3345],_=>[]};
        s["completed_quests"]=JsonSerializer.SerializeToNode(completed.Where(q=>q!=0).ToArray());
        s["accepted_quests"]=JsonSerializer.SerializeToNode(variant==3?new uint[]{649,674,3145,3145}:variant==6?new uint[]{674,649,650,2636,3145,3145}:new uint[]{3145});
        if(variant==16)s["accepted_quests"]=new JsonArray(3346);
        // The source planner grants its own floors. An absent stored list uses
        // its normal StartingSkills fallback, never a copied expected result.
        s["skills"]=JsonSerializer.SerializeToNode(SkillBranches.Initial(grow,level,0));
        if(variant is 7 or 8 or 9 or 10 or 11 or 15)s["skills"]=new JsonArray(new JsonArray(174,1,1));
        if(variant==12)s.Remove("skills");
        if(variant==13)s["skills"]=new JsonArray(new JsonArray(174,1,1),new JsonArray(86,20,25));
        if(variant==15)s["worn_talisman"]=JsonSerializer.SerializeToNode(new CharStore.TalismanItem[]{new(36,100400000,[1,2,3,4,5]),new(34,100400002,[5,4]),new(35,100400617,[])});
        return row with{StateJson=s.ToJsonString()};
    }
    internal static CharRow Seed(CharStore store,CharRow prototype,int variant){
        var row=Row(prototype,variant);var old=File(store);var next=old.GetType().GetMethod("StageRoster")!.Invoke(old,null)!;
        foreach(string name in new[]{"PremiumExpirations","PcRoomClaims","SocialAccounts","AccountTutorialFlags"}){
            var property=next.GetType().GetProperty(name)!;var saved=property.GetValue(old);var copy=saved==null?Activator.CreateInstance(property.PropertyType)!:Activator.CreateInstance(property.PropertyType,saved)!;((IDictionary)copy).Remove(row.AccountId);
            if(name=="PremiumExpirations")((Dictionary<string,Dictionary<byte,long>>)copy)[row.AccountId]=new(){{27,variant==15?DateTimeOffset.UtcNow.ToUnixTimeSeconds()+7200:DateTimeOffset.UtcNow.ToUnixTimeSeconds()-7200}};
            property.SetValue(next,copy);
        }
        var rows=((List<CharRow>)old.GetType().GetProperty("Characters")!.GetValue(old)!).Select(r=>r.Id==row.Id&&r.AccountId==row.AccountId?row:r).ToList();
        if(!rows.Any(r=>r.Id==row.Id&&r.AccountId==row.AccountId))rows.Add(row);
        next.GetType().GetProperty("Characters")!.SetValue(next,rows);typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);
        row=store.FindCharacter(row.Id)??throw new InvalidDataException("Completion seed missing");
        if(variant==16){
            // Move real canonical fixed materials through the authority writer.
            // MySQL strips this stack from physical character JSON into the
            // account pool, while FindCharacter restores it to runtime reads.
            var state=JsonNode.Parse(row.StateJson)!.AsObject();state["inventory"]=JsonSerializer.SerializeToNode(CharStore.GetInventory(row).Where(i=>i.ItemId!=3033).Select(i=>new long[]{i.Slot,i.ItemId,i.Count}).Append(new long[]{363,3033,30}).ToArray());
            row=(CharRow?)typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!.Invoke(store,[row,state.ToJsonString()])??throw new InvalidDataException("Completion fixed-material seed rejected");
            row=store.FindCharacter(row.Id)??throw new InvalidDataException("Completion fixed-material runtime row missing");
        }
        if(variant==14)row=store.ReconcileCompletionTickets(row)??throw new InvalidDataException("Completion stable seed rejected");
        return row;
    }
    private static async Task<byte[][]> Frames(MemoryStream stream){stream.Position=0;var result=new List<byte[]>();while(stream.Position<stream.Length)result.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return result.ToArray();}
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();var hook=typeof(GameServer).GetMethod("ReconcileTicketProjectionAsync",Private)!;
        for(int variant=0;variant<Count;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"completion-projection-preview"));NativeGuildOracle.Seed(fixture.Store,prototype,0);var row=Seed(fixture.Store,prototype,variant);
            string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;var before=World(sql);var physical=Physical(sql,row);var roster=Roster(sql,row.AccountId);
            var complete=CharStore.GetCompletedQuests(row);var events=AwakeningProfiles.SlotChains.Where(c=>complete.Contains(c[1])).SelectMany(c=>c).ToArray();bool required=(CharStore.GetGrowType(row)>>4)!=0||events.Length!=0;
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new MemoryStream();
            var session=new GameSession{Authed=true,Account=row.AccountId,Selected=row,Roster=fixture.Store.ListCharacters(row.AccountId),Perks=SoloPerks.Legacy,Phase="Town",GamePort=10019,Stream=stream};session.AcceptedQuests.AddRange(CharStore.GetAcceptedQuests(row));
            long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();int adventure=Convert.ToInt32(typeof(GameServer).GetMethod("NativeAdventureLevelFor",Private)!.Invoke(game,[session]));bool contract=fixture.Store.PremiumExpirations(row.AccountId).GetValueOrDefault((byte)27)>now;
            await (Task)hook.Invoke(game,[stream,session,(ushort)1715])!;var frames=await Frames(stream);var final=World(sql);bool marked=session.TicketProjectionCharacter==row.Id;
            stream.SetLength(0);stream.Position=0;await (Task)hook.Invoke(game,[stream,session,(ushort)485])!;var repeated=await Frames(stream);
            object? fixedEvidence=null;
            if(variant==16){
                var definition=QuestCollectionDrops.Get(3346)??throw new InvalidDataException("Actual fixed-material collection objective missing");
                long held=QuestCollectionDrops.Held(session.Selected!,3033),physicalHeld=QuestCollectionDrops.Held(Physical(sql,row),3033);
                uint remaining=QuestCollectionDrops.Remaining(session.Selected!,3346),physicalRemaining=QuestCollectionDrops.Remaining(Physical(sql,row),3346);
                if(!definition.Requirements.SequenceEqual(new[]{3033,30,3166,10})||held!=30||physicalHeld!=0||remaining!=2||physicalRemaining!=3||!QuestCatalog.EffectiveAccepted(session.Selected,session.AcceptedQuests).Contains(3346u))throw new InvalidDataException("Actual fixed-material source projection proof failed");
                var active=frames.Single(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==561);uint? published=null;
                for(int entry=0;entry<BitConverter.ToUInt32(active,16);entry++)if(BitConverter.ToUInt16(active,20+6*entry)==3346)published=BitConverter.ToUInt32(active,22+6*entry);
                if(published!=remaining)throw new InvalidDataException("Actual fixed-material active561 omitted runtime account balance");
                fixedEvidence=new{Quest=3346u,Item=3033,Slot=363,Requirements=definition.Requirements,Held=held,PhysicalHeld=physicalHeld,Remaining=remaining,PhysicalRemaining=physicalRemaining,PublishedRemaining=published};
            }
            cases.Add(new{Name=$"completion-projection-{variant}",Variant=variant,Now=now,Row=row,PhysicalBeforeRow=physical,PhysicalAfterRow=Physical(sql,row),PhysicalBeforeRevision=before.Revision,PhysicalAfterRevision=final.Revision,StorageChanged=before.Revision!=final.Revision,BeforeWorld=before.Globals,AfterWorld=final.Globals,SourceOwnerRoster=roster,FinalRow=session.Selected,Frames=frames,Marked=marked,ProjectionRequired=required,GrowStage=CharStore.GetGrowType(row)>>4,Events=events,RepeatFrames=repeated,RepeatedMarked=session.TicketProjectionCharacter==row.Id,AdventureName=session.AdventureGroup??"",AdventureLevel=adventure,SkillContract=contract,SceneGuild=0,SceneCircle=0,Standing=0,FixedMaterialEvidence=fixedEvidence});
        }
        Console.WriteLine($"CSHARP_COMPLETION_PROJECTION_SOURCE_PASS cases={cases.Count} socket-hook=actual terminals=649,650,2636 awakening=routes skills=grant-only stable=14 repeat=marked");
        return new{Schema=1,SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Cases=cases};
    }
}
