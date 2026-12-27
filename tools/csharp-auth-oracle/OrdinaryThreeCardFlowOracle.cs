using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeOrdinaryThreeCardFlowOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal const int Count=24;
    // Observe the actual successful C72 write before the source's goto C42.
    // The original dispatcher continues normally and its complete tail is kept.
    internal sealed class CheckpointStream:MemoryStream {
        internal Action<byte[]>? Frame;
        internal readonly List<byte[]> Seen=new();
        private int scanned;
        internal void Reset(){Frame=null;SetLength(0);Position=0;scanned=0;Seen.Clear();}
        private void Inspect(){var bytes=ToArray();while(bytes.Length-scanned>=16){int length=BitConverter.ToInt32(bytes,scanned+3);if(length<16)throw new InvalidDataException("Original wire length");if(bytes.Length-scanned<length)return;var frame=bytes.AsSpan(scanned,length).ToArray();scanned+=length;Seen.Add(frame);Frame?.Invoke(frame);}}
        public override void Write(byte[] buffer,int offset,int count){base.Write(buffer,offset,count);Inspect();}
        public override void Write(ReadOnlySpan<byte> buffer){base.Write(buffer);Inspect();}
        public override Task WriteAsync(byte[] buffer,int offset,int count,CancellationToken cancellationToken){Write(buffer,offset,count);return Task.CompletedTask;}
        public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken cancellationToken=default){Write(buffer.Span);return ValueTask.CompletedTask;}
    }
    private static JsonElement World(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",db);return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);}
    private static CharRow Physical(string connection,int id){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id",db);cmd.Parameters.AddWithValue("id",id);return JsonSerializer.Deserialize<CharRow>((string)cmd.ExecuteScalar()!)!;}
    private static JsonElement? Mailbox(CharStore store){var bytes=store.ReadNativeDocument("auction-mailbox");return bytes==null?null:JsonSerializer.Deserialize<JsonElement>(bytes);}
    private static long Revision(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",db);return Convert.ToInt64(cmd.ExecuteScalar()!);}
    private static long DocumentRevision(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT revision FROM cn100_documents WHERE document_key='auction-mailbox'",db);var value=cmd.ExecuteScalar();return value==null?0:Convert.ToInt64(value);}
    private static JsonElement? Cache(GameServer game){var cache=typeof(GameServer).GetField("_auctionState",Private)!.GetValue(game);return cache==null?null:JsonSerializer.SerializeToElement(cache);}
    internal static CharRow Seed(CharStore store,CharRow prototype,int variant){if(variant is <0 or >=Count)throw new ArgumentOutOfRangeException(nameof(variant));return NativeOrdinaryThreeCardClaimOracle.Seed(store,prototype,variant is 6 or 17 or 23?5:0);}
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;var automatic=typeof(GameServer).GetMethod("AutomaticCardsCoreAsync",Private)!;var exit=typeof(GameServer).GetMethod("ClaimFreeCardOnExitAsync",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;var ensure=typeof(GameServer).GetMethod("EnsureAuctionStateAsync",Private)!;var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
        for(int variant=0;variant<Count;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"ordinary-three-card-flow-preview"));var seed=Seed(fixture.Store,prototype,variant);string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new CheckpointStream();var s=new GameSession{Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            async Task Call(ushort op,byte[] body){stream.Reset();await(Task)dispatch.Invoke(game,[stream,s,"ordinary-three-card-flow-setup",op,body])!;}
            object View()=>new{Row=s.Selected,PhysicalRow=Physical(sql,seed.Id),Revision=Revision(sql),DocumentRevision=DocumentRevision(sql),World=World(sql),Runtime=NativeRoomLoadingOracle.View(s),Cards=NativeOrdinaryThreeSettlementOracle.Cards(s),Mailbox=Mailbox(fixture.Store),Cache=Cache(game)};
            try{
                await Call(4,BitConverter.GetBytes(checked((ushort)s.Roster.FindIndex(r=>r.Id==seed.Id))));s.Phase="Town";s.Town=38;s.Area=2;s.X=300;s.Y=250;s.Dir=5;await Call(16,[3,0,0,0,0]);await Call(37,[]);
                // Explicit actual solo-round input. The separate settlement
                // oracle covers the complete six-room kill/result sequence.
                s.SettlementStarted=s.SettlementPublished=true;s.CardScrollReady=s.CardLayoutReady=true;s.CardEquipment=DungeonRewards.Card(s.Selected!.Level);s.CardRound=new SettlementCardRound([s]);s.CardRound.Deadline=DateTimeOffset.UtcNow.AddSeconds(8);s.AutoCardDue=s.CardRound.Deadline;
                await(Task)ensure.Invoke(game,[])!;fixture.Store.SaveNativeDocument("auction-mailbox",JsonSerializer.SerializeToUtf8Bytes(typeof(GameServer).GetField("_auctionState",Private)!.GetValue(game)));
                if(variant is 7 or 18){var root=JsonNode.Parse(s.Selected.StateJson)!.AsObject();root["inventory"]=new JsonArray(Enumerable.Range(9,32).Select(slot=>(JsonNode)new JsonArray(slot,s.CardEquipment,1)).ToArray());s.Selected=(CharRow?)commit.Invoke(fixture.Store,[fixture.Store.FindCharacter(seed.Id),root.ToJsonString()])??throw new InvalidDataException("Original full-bag flow seed rejected");}
                if(variant is 8 or 22)s.SettlementPublished=false;if(variant==9)s.Phase="Town";if(variant is 11 or 19 or 20)s.CardLayoutReady=false;
                if(variant is 10 or 16 or 21){s.FreeCardClaimed=true;s.FreeCardIndex=0;s.CardRound.FreeOwners[0]=0;}
                string kind=variant<12?"Choice":variant<20?"Automatic":"Exit";byte[] body=variant switch{0=>[2,1,1],1=>[],2=>[9],3=>[1,1],4=>[1,0,7],5=>[1,4],6=>[2,1,1],7=>[1,3],8=>[1,1],9=>[2,1,1],10=>[2,3,1],11=>[1,1],_=>[]};
                var poll=s.CardRound.Deadline;
                if(variant==12)poll=poll.AddTicks(-1);if(variant==14){s.CardRound.Deadline=default;poll=s.AutoCardDue.AddSeconds(1);}if(variant==15)s.AutoCardDue=poll.AddSeconds(5);
                var before=View();var beforeClock=DateTimeOffset.UtcNow;bool owner=(bool)current.Invoke(game,[s])!;object? prefix=null;byte[][]? prefixFrames=null;stream.Reset();
                stream.Frame=frame=>{if(prefix==null&&frame[0]==1&&BitConverter.ToUInt16(frame,1)==72&&frame.AsSpan(16).StartsWith(new byte[]{1,1})){prefix=View();prefixFrames=stream.Seen.Select(f=>f.ToArray()).ToArray();}};
                string? error=null;try{if(kind=="Automatic")await(Task)automatic.Invoke(game,[stream,s,poll])!;else if(kind=="Exit")await(Task)exit.Invoke(game,[stream,s,"source-exit"])!;else{var args=new object?[core.GetParameters().Length];args[0]=stream;args[1]=s;args[2]="ordinary-three-card-flow-core";args[3]=(ushort)72;args[4]=body;await(Task)core.Invoke(game,args)!;}}catch(Exception e){error=e.GetBaseException().GetType().FullName;}
                var afterClock=DateTimeOffset.UtcNow;var final=View();var frames=stream.Seen.Select(f=>f.ToArray()).ToArray();
                cases.Add(new{Name=$"ordinary3-card-flow-{variant}",Variant=variant,FixtureKind="original-frozen-solo-round",Kind=kind,Body=body,PollTicks=poll.UtcTicks,CurrentOwner=owner,Before=before,After=prefix??final,Final=final,Frames=prefixFrames??frames,TailFrames=frames.Skip(prefixFrames?.Length??frames.Length).ToArray(),TownExitRequested=prefix!=null,Now=beforeClock.ToUnixTimeSeconds(),ClockAfter=afterClock.ToUnixTimeSeconds(),NowTicks=beforeClock.UtcTicks,ClockAfterTicks=afterClock.UtcTicks,Exception=error});
            }finally{s.Stream=null;unregister.Invoke(game,[s]);}
        }
        Console.WriteLine($"CSHARP_ORDINARY3_CARD_FLOW_SOURCE_PASS cases={cases.Count} choice=72 automatic=source exit-free=source complete-town-tail=retained");return new{Cases=cases};
    }
}
