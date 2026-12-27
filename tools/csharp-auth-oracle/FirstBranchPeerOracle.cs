using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class NativeFirstBranchPeerOracle
{
    private sealed class FaultStream(int failure):MemoryStream
    {
        internal Action<byte[]>? BeforeWrite;
        internal int Attempts;
        private void Record(ReadOnlySpan<byte> bytes){
            Attempts++;BeforeWrite!(bytes.ToArray());
            if(Attempts==failure)throw new IOException("fixture switch send failure");
            base.Write(bytes);
        }
        public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){
            try{Record(buffer.Span);return ValueTask.CompletedTask;}catch(IOException ex){return ValueTask.FromException(ex);}
        }
        public override Task WriteAsync(byte[] buffer,int offset,int count,CancellationToken token){
            try{Record(buffer.AsSpan(offset,count));return Task.CompletedTask;}catch(IOException ex){return Task.FromException(ex);}
        }
    }
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private const string SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
    private static JsonElement Json(string connection,string query)
    {
        using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand(query,db);
        return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);
    }
    private static long Revision(string connection)
    {
        using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",db);
        return Convert.ToInt64(cmd.ExecuteScalar());
    }
    private static void Sql(string connection,string query)
    {
        using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand(query,db);cmd.ExecuteNonQuery();
    }
    private static object[] Docs(string connection)
    {
        using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",db);
        using var rd=cmd.ExecuteReader();var docs=new List<object>();
        while(rd.Read()){var raw=rd.GetString(2);docs.Add(new{Key=rd.GetString(0),Revision=rd.GetInt64(1),Raw=raw,Payload=JsonSerializer.Deserialize<JsonElement>(raw)});}
        return docs.ToArray();
    }
    private static JsonElement Physical(string conn,int id)=>Json(conn,$"SELECT snapshot_json FROM cn100_characters WHERE character_id={id}");
    private static JsonElement World(string conn)=>Json(conn,"SELECT globals_json FROM cn100_world WHERE singleton=1");
    private static async Task<byte[][]> Frames(MemoryStream wire)
    {
        wire.Position=0;var frames=new List<byte[]>();
        while(wire.Position<wire.Length)frames.Add(await Wire.ReadServerFrameAsync(wire,CancellationToken.None));
        wire.SetLength(0);wire.Position=0;return frames.ToArray();
    }
    private static byte[] Body(ushort skill,byte target,byte list,ushort slot)=>[..BitConverter.GetBytes(skill),target,list,..BitConverter.GetBytes(slot)];
    private static ushort Op(byte[] f)=>BitConverter.ToUInt16(f,1);
    internal static async Task Run(string outputFile)
    {
        var options=new MySqlConnectionStringBuilder(Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION"));
        if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||!Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$")||string.IsNullOrEmpty(options.Password))throw new InvalidOperationException("Dedicated source fixture required");
        if(Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=SourceCommit)throw new InvalidOperationException("Wrong CSharp revision");
        var rustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";if(!Regex.IsMatch(rustCommit,"^[0-9a-f]{40}$"))throw new InvalidOperationException("Wrong Rust revision");
        var output=Path.GetFullPath(outputFile);Directory.CreateDirectory(Path.GetDirectoryName(output)!);
        var directory=Path.Combine(Path.GetDirectoryName(output)!,"first-branch-peer");
        var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"first-branch-peer-source-log"));
        var config=new AppConfig();CharStore.InitializeMySql(config);
        var initial=new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"first-branch-peer-source"));
        if(initial.Counts()!=(0,0)||!initial.CreateAccount("branchpeer_account","branchpeer-test-only"))throw new InvalidOperationException("Source account fixture");
        var prototype=initial.CreateCharacter("branchpeer_account","BranchPeer",0,0,0)!;
        var account=Json(options.ConnectionString,"SELECT snapshot_json FROM cn100_accounts WHERE account_id='branchpeer_account'");
        var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
        var daily=typeof(GameServer).GetMethod("RefreshDailyFatigueAsync",Private)!;
        var reconcile=typeof(GameServer).GetMethod("ReconcileTicketProjectionAsync",Private)!;
        var appearance=typeof(GameServer).GetMethod("CompleteInitialTownAppearanceAsync",Private)!;
        var presence=typeof(GameServer).GetMethod("SyncTownPresenceAsync",Private)!;
        var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        async Task Call(GameServer game,GameSession session,MemoryStream wire,ushort op,byte[] body)
        {
            await (Task)daily.Invoke(game,[wire,session])!;
            await (Task)reconcile.Invoke(game,[wire,session,op])!;
            await (Task)dispatch.Invoke(game,[wire,session,"first-branch-peer",op,body])!;
            await (Task)presence.Invoke(game,[session,op,body,false])!;
            await (Task)appearance.Invoke(game,[wire,session,op,body])!;
        }
        GameSession Session(CharStore store,CharRow row,MemoryStream wire)=>new(){Authed=true,Account=row.AccountId,Roster=store.ListCharacters(row.AccountId),Phase="Roster",Stream=wire,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
        byte[] SelectBody(GameSession session,int id)=>BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(r=>r.Id==id)));



        byte[] SelectBranch(byte branch)=>[..Enumerable.Range(1,13).Select(x=>(byte)(x*7)),branch];
        byte[] LearnBase()=>[0,1,12,0,0,2,0];
        var variants=new List<object>();
        foreach(bool positive in new[]{false,true})
        {
            var f=NativeGameOracle.PreviewStore(options.ConnectionString,log,directory);string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var role=NativeGuildOracle.Seed(f.Store,prototype,0);
            var state=JsonNode.Parse(role.StateJson)!.AsObject();
            state["job"]=0;state["level"]=35;state["exp"]=CharStore.TotalExpForLevel(35);state["grow_type"]=0;state["tutorial_finished"]=true;state["sp_spent"]=0;
            state["skills"]=JsonSerializer.SerializeToNode(SkillBranches.Initial(0,35,0));
            state["inventory"]=positive?new JsonArray(new JsonArray(367,3037,60)):new JsonArray();
            role=(CharRow)(commit.Invoke(f.Store,[role,state.ToJsonString(),35])??throw new InvalidDataException("Original account peer branch seed"));
            var sibling=f.Store.CreateCharacter(role.AccountId,"PeerOther",1,1,0)!;
            var sibState=JsonNode.Parse(sibling.StateJson)!.AsObject();sibState["tutorial_finished"]=true;
            sibling=(CharRow)(commit.Invoke(f.Store,[sibling,sibState.ToJsonString(),sibling.Level])??throw new InvalidDataException("Original selected sibling"));
            // Original random account initialization becomes the durable
            // common seed; both real subsequent C4 sessions are exercised.
            var warmGame=new GameServer(f.Config,f.Store,log,new AuthPending());
            using(var warmWire=new MemoryStream()){
                var warm=Session(f.Store,role,warmWire);
                try{await Call(warmGame,warm,warmWire,4,SelectBody(warm,role.Id));_=await Frames(warmWire);}
                finally{warm.Stream=null;unregister.Invoke(warmGame,[warm]);}
            }
            role=f.Store.FindCharacter(role.Id)!;sibling=f.Store.FindCharacter(sibling.Id)!;
            var seed=Physical(sql,role.Id);var sibSeed=Physical(sql,sibling.Id);var seedWorld=World(sql);var seedRev=Revision(sql);var seedDocs=Docs(sql);long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            var game=new GameServer(f.Config,f.Store,log,new AuthPending());
            using var mainWire=new MemoryStream();using var peerWire=new MemoryStream();using var newWire=new MemoryStream();
            var main=Session(f.Store,role,mainWire);var peer=Session(f.Store,sibling,peerWire);var live=Session(f.Store,role,newWire);
            var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;
            try{
                await Call(game,main,mainWire,1880,SelectBranch(1));var unselected=await Frames(mainWire);
                if(unselected.Length!=1||!unselected[0].AsSpan(16).SequenceEqual(new byte[]{0,7,0}))throw new InvalidDataException("Original unselected branch");
                await Call(game,main,mainWire,4,SelectBody(main,role.Id));var mainSelect=await Frames(mainWire);
                await Call(game,peer,peerWire,4,SelectBody(peer,sibling.Id));var peerSelect=await Frames(peerWire);var mainAfterPeer=await Frames(mainWire);
                if(main.Phase!="Town"||peer.Phase!="Town"||!(bool)current.Invoke(game,[main])!||!(bool)current.Invoke(game,[peer])!||main.AdventureOwner!=role.Id||peer.AdventureOwner!=sibling.Id)
                    throw new InvalidDataException("Two real selected same-account owners");
                var steps=new List<object>();
                async Task Step(string name,GameSession actor,MemoryStream own,MemoryStream other,ushort op,byte[] body,byte expectedAck,MemoryStream? third=null)
                {
                    var before=Physical(sql,role.Id);var sib=Physical(sql,sibling.Id);var rev=Revision(sql);var world=World(sql);var docs=Docs(sql);
                    await Call(game,actor,own,op,body);
                    var ownFrames=await Frames(own);var peerFrames=await Frames(other);var thirdFrames=third==null?Array.Empty<byte[]>():await Frames(third);
                    if(ownFrames.Length==0||ownFrames[0][0]!=1||Op(ownFrames[0])!=op||ownFrames[0][16]!=expectedAck)
                        throw new InvalidDataException("Original actual peer branch "+name);
                    steps.Add(new{Name=name,Opcode=op,Body=body,OwnFrames=ownFrames,PeerFrames=peerFrames,ThirdFrames=thirdFrames,BeforeRole=before,AfterRole=Physical(sql,role.Id),BeforeSibling=sib,AfterSibling=Physical(sql,sibling.Id),BeforeRevision=rev,AfterRevision=Revision(sql),BeforeGlobals=world,AfterGlobals=World(sql),BeforeDocuments=docs,AfterDocuments=Docs(sql)});
                }
                await Step("learn",main,mainWire,peerWire,29,LearnBase(),1);
                if(CharStore.GetSkills(main.Selected).GetValueOrDefault(12).Level!=2)throw new InvalidDataException("Actual peer branch paid base rank");
                await Step("change",main,mainWire,peerWire,1880,SelectBranch(1),1);
                var own=steps[^1].GetType().GetProperty("OwnFrames")!.GetValue(steps[^1]) as byte[][];
                var others=steps[^1].GetType().GetProperty("PeerFrames")!.GetValue(steps[^1]) as byte[][];
                if(!own!.Select(Op).SequenceEqual(new ushort[]{1880,2,2,19,21,1880,1879,1331})||!others!.Select(Op).SequenceEqual(new ushort[]{1880,1879,1331})||
                   BitConverter.ToUInt16(others[^1],16)!=(ushort)sibling.Id)throw new InvalidDataException("Original per-recipient hero/Adventure profile fanout");
                if(CharStore.GetGrowType(main.Selected)!=1||CharStore.GetSpSpent(main.Selected)!=0)throw new InvalidDataException("Original branch refund");
                await Step("repeat",main,mainWire,peerWire,1880,SelectBranch(1),1);
                // Source old selected loses current-owner registration, then
                // the actual new C4 selects that same role with sibling live.
                unregister.Invoke(game,[main]);
                await Call(game,live,newWire,4,SelectBody(live,role.Id));var liveSelect=await Frames(newWire);var oldAfterLive=await Frames(mainWire);var peerAfterLive=await Frames(peerWire);
                if((bool)current.Invoke(game,[main])!||!(bool)current.Invoke(game,[live])!||!(bool)current.Invoke(game,[peer])!)
                    throw new InvalidDataException("Original old/new ownership");
                await Step("retired",main,mainWire,peerWire,1880,SelectBranch(1),0,newWire);
                await Step("live-repeat",live,newWire,peerWire,1880,SelectBranch(1),1,mainWire);
                // Actual ordinary game route admission, not a synthetic mode.
                foreach(var pair in new (ushort Op,byte[] Body)[]{
                    (1715,new byte[16]),
                    (36,[38,0,0,0,1,194,1,234,0,5]),
                    (35,[194,1,74,1,2,0,0]),
                    (36,[38,0,0,0,2,44,1,250,0,5])
                }){await Call(game,live,newWire,pair.Op,pair.Body);_=await Frames(newWire);_=await Frames(peerWire);_=await Frames(mainWire);}
                await Call(game,live,newWire,16,[3,0,0,0,0]);var entered=await Frames(newWire);_=await Frames(peerWire);_=await Frames(mainWire);
                if(!entered.Any(p=>p[0]==1&&Op(p)==16&&p[16]==1))throw new InvalidDataException("Actual source ordinary C16");
                await Call(game,live,newWire,37,[]);var loaded=await Frames(newWire);_=await Frames(peerWire);_=await Frames(mainWire);
                var loadAck=loaded.Single(p=>p[0]==1&&Op(p)==37);
                if(live.Phase!="Dungeon"||loadAck[16]!=1)throw new InvalidDataException("Actual source ordinary C37");
                await Step("wrong-phase",live,newWire,peerWire,1880,SelectBranch(1),0,mainWire);
                variants.Add(new{Positive=positive,Now=now,PhysicalBefore=seed,Sibling=sibSeed,BeforeGlobals=seedWorld,BeforeRevision=seedRev,BeforeDocuments=seedDocs,Unselected=unselected,MainSelection=mainSelect,PeerSelection=peerSelect,MainAfterPeer=mainAfterPeer,Steps=steps,LiveSelection=liveSelect,OldAfterLive=oldAfterLive,PeerAfterLive=peerAfterLive,DungeonLoadAck=loadAck});
            }
            finally{main.Stream=null;peer.Stream=null;live.Stream=null;unregister.Invoke(game,[main]);unregister.Invoke(game,[peer]);unregister.Invoke(game,[live]);}
        }
        File.WriteAllText(output,JsonSerializer.Serialize(new{SourceCommit,RustCommit=rustCommit,Account=account,Variants=variants}));
        Console.WriteLine("CSHARP_FIRST_BRANCH_PEER_PASS variants=2 real-owners=actual peer-N1880-1879-1331=actual retired=actual wrong-phase=actual");
    }
}
