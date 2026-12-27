using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

// Actual full dispatcher evidence. Core packet ordering is not reconstructed
// by this oracle, and server-side ground inputs are labelled separately.
internal static class NativeOrdinaryThreeNetworkOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal const int Count=16;
    private static JsonElement World(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",db);return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);}
    private static long Revision(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",db);return Convert.ToInt64(cmd.ExecuteScalar());}
    private static CharRow Physical(string connection,int id){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id",db);cmd.Parameters.AddWithValue("id",id);return JsonSerializer.Deserialize<CharRow>((string)cmd.ExecuteScalar()!)!;}
    private static CharRow[] Roster(string connection,string owner){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE account_id=@owner ORDER BY ordinal_value,character_id",db);cmd.Parameters.AddWithValue("owner",owner);using var reader=cmd.ExecuteReader();var rows=new List<CharRow>();while(reader.Read())rows.Add(JsonSerializer.Deserialize<CharRow>(reader.GetString(0))!);return rows.ToArray();}
    private static JsonNode? Mailbox(CharStore store)=>JsonNode.Parse(store.ReadNativeDocument("auction-mailbox")??"null"u8.ToArray());
    private static object Adventure(GameSession s)=>new{s.AdventureOwner,s.AdventureDay,s.Adventure,s.LastMasteryExperience,s.ChallengeMasteryLevel,s.LastChallengeState,s.ChallengeRows,s.FeaturedChallenge,s.AradRefreshAt};
    private sealed class ObservedStream:MemoryStream
    {
        internal Func<object>? Observe;
        internal readonly List<object> Published=new();
        public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){token.ThrowIfCancellationRequested();base.Write(buffer.Span);if(Observe!=null)Published.Add(new{Class=buffer.Span[0],Opcode=BitConverter.ToUInt16(buffer.Span[1..3]),Frame=buffer.ToArray(),State=Observe()});return ValueTask.CompletedTask;}
        internal void Clear(){SetLength(0);Position=0;Published.Clear();}
    }
    private static async Task<byte[][]> Frames(MemoryStream stream){stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();}
    private static void PrepareMailbox(CharStore store,CharRow row){var mailbox=Mailbox(store);if(mailbox is not JsonObject document)return;if(document["Level100Deliveries"] is JsonArray receipts)for(int i=receipts.Count-1;i>=0;i--)if(receipts[i]?.GetValue<string>()==$"{row.AccountId}/{row.Id}")receipts.RemoveAt(i);if(document["Mails"] is JsonArray mails)for(int i=mails.Count-1;i>=0;i--)if(mails[i]?["ToCharId"]?.GetValue<int>()==row.Id&&mails[i]?["ToAccount"]?.GetValue<string>()==row.AccountId)mails.RemoveAt(i);store.SaveNativeDocument("auction-mailbox",JsonSerializer.SerializeToUtf8Bytes(document));}
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype)
    {
        var cases=new List<object>();var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        var input=JsonSerializer.SerializeToElement(NativeOrdinaryThreeCombatOracle.Metadata());long gear=input.GetProperty("Items").EnumerateArray().First(r=>r.GetProperty("Equipment").GetBoolean()&&r.GetProperty("WornSlot").GetInt32()>=0).GetProperty("Item").GetInt64();
        for(int variant=0;variant<Count;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"ordinary-three-network-preview"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;var seed=NativeOrdinaryThreeCombatOracle.Seed(fixture.Store,prototype,variant);
            if(variant is 14 or 15){int level=variant==14?49:59;var state=JsonNode.Parse(seed.StateJson)!.AsObject();state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level+1)-1;state["expert_job"]=new JsonObject{["id"]=variant-13,["level"]=1,["exp"]=1195,["machine_level"]=1,["durability"]=37,["recipes"]=new JsonArray()};seed=(CharRow?)commit.Invoke(fixture.Store,[seed,state.ToJsonString(),level])??throw new InvalidDataException("Original ordinary network expert setup rejected");}
            PrepareMailbox(fixture.Store,seed);var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new ObservedStream();var s=new GameSession{Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            async Task Call(ushort op,byte[] body){stream.Clear();await(Task)dispatch.Invoke(game,[stream,s,"ordinary-three-network-source",op,body])!;}
            async Task<object> Step(string kind,ushort op,byte[] body,bool injected=false){stream.Clear();var selected=s.Selected!;var physical=Physical(sql,seed.Id);var world=World(sql);var roster=Roster(sql,seed.AccountId);var before=NativeRoomLoadingOracle.View(s);var adventure=Adventure(s);var mailbox=Mailbox(fixture.Store);long revision=Revision(sql);var keys=s.GroundDrops.Keys.ToHashSet();bool owns=(bool)current.Invoke(game,[s])!;bool journey=(bool)typeof(GameServer).GetMethod("VisibleTogether",Private)!.Invoke(game,[new ushort[]{389}])!;long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
                stream.Observe=()=>new{PhysicalRow=Physical(sql,seed.Id),Selected=s.Selected,WorldRevision=Revision(sql),Runtime=NativeRoomLoadingOracle.View(s),Adventure=Adventure(s)};
                try{await(Task)dispatch.Invoke(game,[stream,s,"ordinary-three-network-source",op,body])!;}finally{stream.Observe=null;}
                return new{Name=$"ordinary3-network-{variant}-{kind}",Variant=variant,Kind=kind,Opcode=op,Body=body,Now=now,ClockAfter=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),SelectedBefore=selected,SelectedAfter=s.Selected,PhysicalBeforeRow=physical,PhysicalAfterRow=Physical(sql,seed.Id),BeforeWorld=world,AfterWorld=World(sql),BeforeRevision=revision,AfterRevision=Revision(sql),SourceOwnerRoster=roster,RuntimeBefore=before,RuntimeAfter=NativeRoomLoadingOracle.View(s),AdventureBefore=adventure,AdventureAfter=Adventure(s),MailboxBefore=mailbox,MailboxAfter=Mailbox(fixture.Store),CurrentOwner=owns,JourneyVisible=journey,BattlePassOpen=(bool)typeof(GameServer).GetMethod("BattlePassOpen",Private)!.Invoke(game,[])!,PickupRules=fixture.Store.OperatingRules().Pickup,ExpertDetails205=ExpertJobs.Details(s.Selected),Frames=await Frames(stream),PublishTrace=stream.Published.ToArray(),ObservedLoot=s.GroundDrops.Values.Where(d=>!keys.Contains(d.Key)).Select(d=>new{d.Item,d.Count}).ToArray(),InjectedGroundAuthority=injected};}
            try{
                await Call(4,BitConverter.GetBytes(checked((ushort)s.Roster.FindIndex(r=>r.Id==seed.Id))));s.Phase="Town";s.Town=38;s.Area=2;s.X=300;s.Y=250;s.Dir=5;await Call(16,[3,0,0,0,0]);await Call(37,[]);
                if(s.Phase!="Dungeon"||s.DungeonId!=3||s.ActiveDungeonRoute!=null||s.SirocoChainQuest!=0||s.AcceptedQuests.Count!=0||CharStore.GetAcceptedQuests(s.Selected!).Count!=0)throw new InvalidDataException("Original ordinary full network did not enter empty six-room scope");
                var commands=new List<object>();uint actor=Packets.BaseRoomMonsters(s.MapId).First().Item1;commands.Add(await Step("first",39,BitConverter.GetBytes(actor)));commands.Add(await Step("repeat",39,BitConverter.GetBytes(actor)));
                uint key=300000;ushort scene=3000;foreach(long item in new long[]{0,gear}){s.GroundDrops[key]=new(key,scene,item,item==0?44:1,s.MapId);commands.Add(await Step(item==0?"gold-first":"gear-first",43,BitConverter.GetBytes(key),true));commands.Add(await Step(item==0?"gold-repeat":"gear-repeat",43,BitConverter.GetBytes(key),true));key++;scene++;}
                cases.Add(new{Name=$"ordinary3-network-family-{variant}",Variant=variant,Commands=commands});
            }finally{stream.Observe=null;s.Stream=null;unregister.Invoke(game,[s]);}
        }
        Console.WriteLine($"CSHARP_ORDINARY3_NETWORK_SOURCE_PASS families={cases.Count} commands={cases.Count*6} dispatch=actual default-activities=unchanged publish-boundaries=observed");return new{Cases=cases};
    }
    private const string Audit="ordinary_network_fault_audit";
    private static void Sql(string connection,string statement){using var db=new MySqlConnection(connection);db.Open();using var command=new MySqlCommand(statement,db);command.ExecuteNonQuery();}
    private static long FaultCount(string connection){using var db=new MySqlConnection(connection);db.Open();using var command=new MySqlCommand($"SELECT COUNT(*) FROM {Audit}",db);return Convert.ToInt64(command.ExecuteScalar());}
    private static void ClearFault(string connection){Sql(connection,"DROP TRIGGER IF EXISTS ordinary_network_role_fault");Sql(connection,"DROP TRIGGER IF EXISTS ordinary_network_world_fault");}
    private static void InstallFault(string connection,int id,string table,string field){
        ClearFault(connection);Sql(connection,$"CREATE TABLE IF NOT EXISTS {Audit} (field_name VARCHAR(32) NOT NULL) ENGINE=MyISAM");
        string Extract(string value)=>$"COALESCE(CAST(JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT({value},'$.StateJson')),'$.{field}') AS CHAR),'null')";
        string baseline;using(var db=new MySqlConnection(connection)){db.Open();using var read=new MySqlCommand($"SELECT {Extract("snapshot_json")} FROM cn100_characters WHERE character_id=@id",db);read.Parameters.AddWithValue("id",id);baseline=(string)read.ExecuteScalar()!;}
        string literal=$"CONVERT(0x{Convert.ToHexString(System.Text.Encoding.UTF8.GetBytes(baseline))} USING utf8mb4)";
        string condition=table=="role"?$"NEW.character_id={id} AND {Extract("NEW.snapshot_json")} <> {literal}":$"EXISTS(SELECT 1 FROM cn100_characters WHERE character_id={id} AND {Extract("snapshot_json")} <> {literal})";
        string target=table=="role"?"cn100_characters":"cn100_world";
        Sql(connection,$"CREATE TRIGGER ordinary_network_{table}_fault BEFORE UPDATE ON {target} FOR EACH ROW BEGIN IF {condition} THEN INSERT INTO {Audit} VALUES ('{field}'); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='ordinary network {field} {table} boundary'; END IF; END");
    }
    internal static async Task<object> ReadFailures(string connection,FileLog log,string output,CharRow prototype){
        var families=new List<object>();var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
        foreach(string field in new[]{"exp","durability"})foreach(string target in new[]{"role","world"}){
            bool found=false;int searched=0;
            for(int attempt=0;attempt<(field=="exp"?1:64)&&!found;attempt++){
                searched++;var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"ordinary-three-network-failure-preview"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;ClearFault(sql);Sql(sql,$"DROP TABLE IF EXISTS {Audit}");var seed=NativeOrdinaryThreeCombatOracle.Seed(fixture.Store,prototype,6);
                var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new ObservedStream();var s=new GameSession{Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
                async Task Call(ushort op,byte[] body){stream.Clear();await(Task)dispatch.Invoke(game,[stream,s,"ordinary-three-network-failure-setup",op,body])!;}
                async Task<JsonElement> Hit(string name,uint actor){stream.Clear();var row=Physical(sql,seed.Id);var selected=s.Selected;var world=World(sql);var runtime=NativeRoomLoadingOracle.View(s);var adventure=Adventure(s);var roster=Roster(sql,seed.AccountId);long revision=Revision(sql),faults=FaultCount(sql),now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var keys=s.GroundDrops.Keys.ToHashSet();string? failure=null;
                    stream.Observe=()=>new{PhysicalRow=Physical(sql,seed.Id),Selected=s.Selected,WorldRevision=Revision(sql),Runtime=NativeRoomLoadingOracle.View(s),Adventure=Adventure(s)};
                    try{await(Task)dispatch.Invoke(game,[stream,s,"ordinary-three-network-failure-source",(ushort)39,BitConverter.GetBytes(actor)])!;}catch(Exception error){failure=$"{error.GetType().Name}: {error.Message}";}finally{stream.Observe=null;}
                    return JsonSerializer.SerializeToElement(new{Name=name,Field=field,Target=target,Opcode=39,Body=BitConverter.GetBytes(actor),Now=now,ClockAfter=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Failure=failure,DiagnosticContinuationAfterCaughtException=field=="exp"&&name.EndsWith("repeat-after-fault",StringComparison.Ordinal),FaultBefore=faults,FaultAfter=FaultCount(sql),PhysicalBeforeRow=row,PhysicalAfterRow=Physical(sql,seed.Id),SelectedBefore=selected,SelectedAfter=s.Selected,BeforeWorld=world,AfterWorld=World(sql),BeforeRevision=revision,AfterRevision=Revision(sql),SourceOwnerRoster=roster,RuntimeBefore=runtime,RuntimeAfter=NativeRoomLoadingOracle.View(s),AdventureBefore=adventure,AdventureAfter=Adventure(s),CurrentOwner=(bool)typeof(GameServer).GetMethod("CurrentPlayer",Private)!.Invoke(game,[s])!,BattlePassOpen=(bool)typeof(GameServer).GetMethod("BattlePassOpen",Private)!.Invoke(game,[])!,Frames=await Frames(stream),PublishTrace=stream.Published.ToArray(),ObservedLoot=s.GroundDrops.Values.Where(d=>!keys.Contains(d.Key)).Select(d=>new{d.Item,d.Count}).ToArray()});}
                try{
                    await Call(4,BitConverter.GetBytes(checked((ushort)s.Roster.FindIndex(r=>r.Id==seed.Id))));s.Phase="Town";s.Town=38;s.Area=2;s.X=300;s.Y=250;s.Dir=5;await Call(16,[3,0,0,0,0]);await Call(37,[]);
                    if(s.Phase!="Dungeon"||s.DungeonId!=3||s.MapId!=58548)throw new InvalidDataException("Original failure fixture failed ordinary3 entry");
                    if(field=="durability"&&!CharStore.GetEquipment(s.Selected!).Any(e=>(e.EquipSlot is 11 or >=12 and <=16)&&e.ItemId<=int.MaxValue&&RepairCatalog.MaxDurability((int)e.ItemId)>0))throw new InvalidDataException("Original wear boundary fixture has no repairable worn equipment");
                    foreach(int index in new[]{0,1,3,4,2,4,5}){
                        if(found)break;uint map=Packets.DungeonRooms(3)[index];if(s.MapId!=map){Packets.TryOrdinaryRoomCoordinates(3,index,map,out var x,out var y);await Call(45,[x,y]);await Call(37,[]);if(s.MapId!=map||s.Phase!="Dungeon")throw new InvalidDataException("Original boundary walk denied");}
                        InstallFault(sql,seed.Id,target,field);
                        foreach(var actor in Packets.BaseRoomMonsters(map)){
                            if(s.KilledByMap.TryGetValue(map,out var killed)&&killed.Contains(actor.Item1))continue;
                            var command=await Hit($"ordinary3-{field}-{target}-attempt-{attempt}-map-{map}-actor-{actor.Item1}",actor.Item1);
                            if(command.GetProperty("FaultAfter").GetInt64()>command.GetProperty("FaultBefore").GetInt64()){
                                ClearFault(sql);var repeat=await Hit($"ordinary3-{field}-{target}-repeat-after-fault",actor.Item1);families.Add(new{Name=$"ordinary3-{field}-{target}-boundary",Field=field,Target=target,SearchSessions=searched,Commands=new[]{command,repeat}});found=true;break;
                            }
                            if(command.GetProperty("Failure").ValueKind!=JsonValueKind.Null)throw new InvalidDataException($"Unrelated original boundary failure: {command}");
                            if(field=="exp")throw new InvalidDataException("Original AddExp did not hit selective SQL trigger");
                        }
                        ClearFault(sql);
                    }
                }finally{stream.Observe=null;ClearFault(sql);Sql(sql,$"DROP TABLE IF EXISTS {Audit}");s.Stream=null;unregister.Invoke(game,[s]);}
            }
            if(!found)throw new InvalidDataException($"Actual Random.Shared never reached repairable durability save: {field}/{target}");
        }
        Console.WriteLine($"CSHARP_ORDINARY3_NETWORK_FAILURE_SOURCE_PASS families={families.Count} commands={families.Count*2} actual-selective-exp-wear-SQL=true audit=nontransactional-observation rng=original");return new{Cases=families};
    }
    internal static async Task<object> ReadPickupFailures(string connection,FileLog log,string output,CharRow prototype){
        var families=new List<object>();var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;var input=JsonSerializer.SerializeToElement(NativeOrdinaryThreeCombatOracle.Metadata());long gear=input.GetProperty("Items").EnumerateArray().First(r=>r.GetProperty("Equipment").GetBoolean()&&r.GetProperty("WornSlot").GetInt32()>=0).GetProperty("Item").GetInt64();
        int variant=0;foreach(string target in new[]{"role","world","document"})foreach(bool equipment in new[]{false,true}){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,$"ordinary-three-pickup-network-failure-{variant}"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;var seed=NativeOrdinaryThreePickupOracle.Seed(fixture.Store,prototype,0);Sql(sql,"DROP TRIGGER IF EXISTS ordinary_network_pickup_fault");Sql(sql,$"DROP TABLE IF EXISTS {Audit}");Sql(sql,$"CREATE TABLE {Audit} (field_name VARCHAR(32) NOT NULL) ENGINE=MyISAM");
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());var defaults=game.Activities.Read();if(target=="document")game.Activities.Update(defaults.Revision,true,defaults.Events.Select(entry=>entry with{Enabled=entry.Id==389}).ToArray());using var stream=new ObservedStream();var s=new GameSession{Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            async Task Call(ushort op,byte[] body){stream.Clear();await(Task)dispatch.Invoke(game,[stream,s,"ordinary-three-pickup-network-failure-setup",op,body])!;}
            async Task<object> Pick(uint key,bool fault){stream.Clear();var row=Physical(sql,seed.Id);var selected=s.Selected;var world=World(sql);var roster=Roster(sql,seed.AccountId);var runtime=NativeRoomLoadingOracle.View(s);var adventure=Adventure(s);var doc=Mailbox(fixture.Store);var shown=typeof(GameSession).GetField("JourneyShown",Private)!.GetValue(s);long revision=Revision(sql),faults=FaultCount(sql),now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();bool visible=(bool)typeof(GameServer).GetMethod("VisibleTogether",Private)!.Invoke(game,[new ushort[]{389}])!;
                if(fault){string table=target=="role"?"cn100_characters":target=="world"?"cn100_world":"cn100_documents";string condition=target=="document"?"NEW.document_key='auction-mailbox'":"TRUE";Sql(sql,$"CREATE TRIGGER ordinary_network_pickup_fault BEFORE UPDATE ON {table} FOR EACH ROW BEGIN IF {condition} THEN INSERT INTO {Audit} VALUES ('{target}'); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='ordinary full pickup {target} failure'; END IF; END");}
                stream.Observe=()=>new{PhysicalRow=Physical(sql,seed.Id),Selected=s.Selected,WorldRevision=Revision(sql),Runtime=NativeRoomLoadingOracle.View(s),Adventure=Adventure(s)};
                try{await(Task)dispatch.Invoke(game,[stream,s,"ordinary-three-pickup-network-failure-source",(ushort)43,BitConverter.GetBytes(key)])!;}finally{stream.Observe=null;if(fault)Sql(sql,"DROP TRIGGER IF EXISTS ordinary_network_pickup_fault");}
                return new{Name=$"ordinary3-pickup-network-{variant}-{(fault?"fault":"repeat-or-retry")}",Variant=variant,Target=target,Equipment=equipment,Fault=fault,FaultBefore=faults,FaultAfter=FaultCount(sql),Opcode=43,Body=BitConverter.GetBytes(key),Now=now,ClockAfter=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),PhysicalBeforeRow=row,PhysicalAfterRow=Physical(sql,seed.Id),SelectedBefore=selected,SelectedAfter=s.Selected,BeforeWorld=world,AfterWorld=World(sql),BeforeRevision=revision,AfterRevision=Revision(sql),SourceOwnerRoster=roster,RuntimeBefore=runtime,RuntimeAfter=NativeRoomLoadingOracle.View(s),AdventureBefore=adventure,AdventureAfter=Adventure(s),MailboxBefore=doc,MailboxAfter=Mailbox(fixture.Store),ShownBefore=shown,ShownAfter=typeof(GameSession).GetField("JourneyShown",Private)!.GetValue(s),JourneyVisible=visible,CurrentOwner=(bool)typeof(GameServer).GetMethod("CurrentPlayer",Private)!.Invoke(game,[s])!,PickupRules=fixture.Store.OperatingRules().Pickup,Frames=await Frames(stream),PublishTrace=stream.Published.ToArray(),InjectedGroundAuthority=true};}
            try{
                await Call(4,BitConverter.GetBytes(checked((ushort)s.Roster.FindIndex(r=>r.Id==seed.Id))));s.Phase="Town";s.Town=38;s.Area=2;s.X=300;s.Y=250;s.Dir=5;await Call(16,[3,0,0,0,0]);await Call(37,[]);if(s.Phase!="Dungeon"||s.DungeonId!=3)throw new InvalidDataException("Original full pickup failure did not enter ordinary3");uint key=300000;s.GroundDrops[key]=new(key,3000,equipment?gear:0,equipment?1:44,s.MapId);
                families.Add(new{Name=$"ordinary3-pickup-network-failure-family-{variant}",Variant=variant,Target=target,Equipment=equipment,DefaultSchedule=defaults,Schedule=game.Activities.Read(),Commands=new[]{await Pick(key,true),await Pick(key,false)}});
            }finally{stream.Observe=null;Sql(sql,"DROP TRIGGER IF EXISTS ordinary_network_pickup_fault");Sql(sql,$"DROP TABLE IF EXISTS {Audit}");s.Stream=null;unregister.Invoke(game,[s]);}
            variant++;
        }
        Console.WriteLine($"CSHARP_ORDINARY3_PICKUP_NETWORK_FAILURE_SOURCE_PASS families={families.Count} commands={families.Count*2} grants=role-world-rejection journey=after-role-failure full-dispatch=true");return new{Cases=families};
    }
}
