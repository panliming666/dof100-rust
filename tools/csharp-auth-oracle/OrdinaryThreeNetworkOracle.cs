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
        public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){base.Write(buffer.Span);if(Observe!=null)Published.Add(new{Class=buffer.Span[0],Opcode=BitConverter.ToUInt16(buffer.Span[1..3]),Frame=buffer.ToArray(),State=Observe()});return ValueTask.CompletedTask;}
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
}
