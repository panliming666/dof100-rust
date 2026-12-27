using System.Reflection;
using System.Text.Json;
using FreshRoot;
using MySqlConnector;

// Transport faults are thrown by the real source stream, after the original
// six-room walk. No response, save, round or experience method is replaced.
internal static class NativeOrdinaryThreeSettlementPublishOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private sealed class FaultStream:MemoryStream
    {
        internal ushort? Opcode;
        internal int Attempts;
        public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){
            token.ThrowIfCancellationRequested();
            if(buffer.Span[0]==0&&Opcode==BitConverter.ToUInt16(buffer.Span[1..3])){Attempts++;throw new IOException("original C46 transport boundary");}
            base.Write(buffer.Span);return ValueTask.CompletedTask;
        }
        internal void Clear(){SetLength(0);Position=0;}
    }
    private static JsonElement World(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",db);return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);}
    private static long Revision(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",db);return Convert.ToInt64(cmd.ExecuteScalar());}
    private static CharRow Physical(string connection,int id){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id",db);cmd.Parameters.AddWithValue("id",id);return JsonSerializer.Deserialize<CharRow>((string)cmd.ExecuteScalar()!)!;}
    // SendToSession catches the N32 failure after the source disposes the
    // stream. Decode its preserved bytes without reopening the failed transport.
    private static async Task<byte[][]> Frames(MemoryStream stream){using var captured=new MemoryStream(stream.ToArray(),writable:false);var frames=new List<byte[]>();while(captured.Position<captured.Length)frames.Add(await Wire.ReadServerFrameAsync(captured,CancellationToken.None));return frames.ToArray();}
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;
        foreach(var fault in new (ushort Opcode,int Seed)[]{(32,6),(34,6),(37,6),(35,6),(34,4),(37,4),(35,4),(34,5),(37,5),(35,5)}){
            ushort failed=fault.Opcode;
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"ordinary-three-settlement-publish-preview"));var seed=NativeOrdinaryThreeSettlementOracle.Seed(fixture.Store,prototype,fault.Seed);string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new FaultStream();var s=new GameSession{Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            async Task Call(ushort opcode,byte[] body){stream.Clear();await(Task)dispatch.Invoke(game,[stream,s,"ordinary-three-settlement-publish-setup",opcode,body])!;}
            try{
                await Call(4,BitConverter.GetBytes(checked((ushort)s.Roster.FindIndex(r=>r.Id==seed.Id))));s.Phase="Town";s.Town=38;s.Area=2;s.X=300;s.Y=250;s.Dir=5;await Call(16,[3,0,0,0,0]);await Call(37,[]);
                foreach(int index in new[]{0,1,3,4,2,4,5}){var rooms=Packets.DungeonRooms(3);uint map=rooms[index];if(s.MapId!=map){Packets.TryOrdinaryRoomCoordinates(3,index,map,out var x,out var y);await Call(45,[x,y]);await Call(37,[]);if(s.MapId!=map||s.Phase!="Dungeon")throw new InvalidDataException("Original C46 publish fixture room walk failed");}foreach(var actor in Packets.BaseRoomMonsters(map)){if(s.KilledByMap.TryGetValue(map,out var dead)&&dead.Contains(actor.Item1))continue;await Call(39,BitConverter.GetBytes((uint)actor.Item1));}}
                if(!s.SettlementStarted||s.SettlementPublished||s.MapId!=58553)throw new InvalidDataException("Original C46 publish fixture did not establish room clear");
                if(failed==32)s.PlayerDead=true;
                var row=s.Selected!;var physical=Physical(sql,seed.Id);var world=World(sql);long revision=Revision(sql);ulong masteryBefore=s.LastMasteryExperience;ulong masteryAuthorityBefore=fixture.Store.CharacterMastery(row);bool masteryEligible=AdventureMastery.Eligible(row);if(masteryEligible!=(fault.Seed==5))throw new InvalidDataException("Original C46 mastery eligibility fixture mismatch");var runtime=NativeRoomLoadingOracle.View(s);var cards=NativeOrdinaryThreeSettlementOracle.Cards(s);var mailbox=JsonSerializer.Deserialize<JsonElement>(fixture.Store.ReadNativeDocument("auction-mailbox")??"null"u8.ToArray());var at=DateTimeOffset.UtcNow;
                var inputs=new{ActivitiesMasterEnabled=game.Activities.Read().MasterEnabled,GuildPresent=fixture.Store.GuildFor(row,at)!=null,GuildSolo=GuildCN.Solo,AdventureLevel=s.Adventure.Level,s.Perks.HasRewardGrade,s.Perks.BlackDiamond,Fruit=SummerFruit.HasClearElixir(row,at),Assault=(bool)typeof(GameServer).GetMethod("AssaultPotionActive",Private)!.Invoke(game,[s])!,Joann=(bool)typeof(GameServer).GetMethod("JoannBonus",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[s,Packets.ExperienceDungeonLevel(s.DungeonId)])!,OpalActive=(bool)typeof(GameServer).GetMethod("OpalExp",Private)!.Invoke(game,[s])!,CurrentOwner=(bool)current.Invoke(game,[s])!,RemainingFatigue=CharStore.GetFatigue(row),FatigueLimit=CharStore.GetFatigueLimit(row)};
                stream.Clear();stream.Opcode=failed;var clock=DateTimeOffset.UtcNow;string? error=null;try{var args=new object?[core.GetParameters().Length];args[0]=stream;args[1]=s;args[2]="ordinary-three-settlement-publish-source";args[3]=(ushort)46;args[4]=Array.Empty<byte>();await(Task)core.Invoke(game,args)!;}catch(Exception ex){error=ex.GetBaseException().GetType().FullName;}finally{stream.Opcode=null;}var after=DateTimeOffset.UtcNow;
                if(error!=typeof(IOException).FullName||stream.Attempts!=1)throw new InvalidDataException("Original C46 did not hit exactly one real stream failure");
                cases.Add(new{Name=$"ordinary3-settlement-publish-{failed}-{row.Level}-seed{fault.Seed}",Seed=fault.Seed,Opcode=46,Body=Array.Empty<byte>(),FailedPublishOpcode=failed,TransportException=error,FailedWriteAttempts=stream.Attempts,TransportFailedAfter=s.TransportFailed,StreamWritableAfter=stream.CanWrite,NowMilliseconds=clock.ToUnixTimeMilliseconds(),ClockAfterMilliseconds=after.ToUnixTimeMilliseconds(),NowTicks=clock.UtcTicks,ClockAfterTicks=after.UtcTicks,Inputs=inputs,Row=row,PhysicalBeforeRow=physical,PhysicalAfterRow=Physical(sql,seed.Id),SelectedAfter=s.Selected,BeforeWorld=world,AfterWorld=World(sql),RevisionBefore=revision,RevisionAfter=Revision(sql),BeforeRuntime=runtime,AfterRuntime=NativeRoomLoadingOracle.View(s),CardsBefore=cards,CardsAfter=NativeOrdinaryThreeSettlementOracle.Cards(s),MailboxBefore=mailbox,MasteryBefore=masteryBefore,MasteryAuthorityBefore=masteryAuthorityBefore,MasteryEligible=masteryEligible,MasteryAfter=s.LastMasteryExperience,MasteryAuthorityAfter=fixture.Store.CharacterMastery(s.Selected!),Frames=await Frames(stream),CoreOnly=true});
            }finally{s.Stream=null;unregister.Invoke(game,[s]);}
        }
        Console.WriteLine($"CSHARP_ORDINARY3_SETTLEMENT_PUBLISH_SOURCE_PASS cases={cases.Count} fail32-caught-then-EXP-save=true fail34-37-35-after-save=true eligible-and-ineligible-mastery=true transport=original-stream core-only=true");return new{Cases=cases};
    }
}
