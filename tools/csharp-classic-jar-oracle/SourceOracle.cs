using FreshRoot;
using MySqlConnector;
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

internal static class NativeClassicJarSourceOracle
{
    const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal static string Stage{get;private set;}="preflight";
    private sealed class FaultStream(int failAt):MemoryStream
    {
        internal readonly List<byte[]> Attempted=[];
        internal Action<byte[]>? Observe;
        public override ValueTask WriteAsync(ReadOnlyMemory<byte> bytes,CancellationToken token=default)
        {
            var frame=bytes.ToArray();Attempted.Add(frame);Observe?.Invoke(frame);
            if(Attempted.Count==failAt)throw new IOException("isolated classic publication failure");
            return base.WriteAsync(bytes,token);
        }
    }
    internal static async Task<object> Read(string directory,bool publication=false,bool legacy=false)
    {
        Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
        string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??"";var options=new MySqlConnectionStringBuilder(connection);
        if(options.Server!="127.0.0.1"||options.Port!=33360||!Regex.IsMatch(options.UserID,"^cn100_classic_[a-f0-9]{12}$")||!Regex.IsMatch(options.Database,"^dnf100_classic_source_[0-9]{23}$"))throw new InvalidDataException("Explicit isolated classic source database");
        var config=new AppConfig();CharStore.InitializeMySql(config);var log=new FileLog(Path.Combine(directory,"source-log"));
        var store=new CharStore(config,log,Path.Combine(directory,"source-world"));if(store.Counts()!=(0,0))throw new InvalidDataException("Fresh classic source");
        using var sql=new MySqlConnection(connection);sql.Open();
        void Sql(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
        string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
        JsonElement[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<JsonElement>();while(r.Read())rows.Add(JsonSerializer.Deserialize<JsonElement>(r.GetString(0)));return rows.ToArray();}
        object Snapshot()=>new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value"),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value"),Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),Globals=JsonSerializer.Deserialize<JsonElement>(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1")),Documents=Rows("SELECT JSON_OBJECT('Key',document_key,'Revision',revision,'Payload',CAST(payload AS JSON)) FROM cn100_documents ORDER BY document_key")};
        const string owner="classic_owner";
        if(!store.CreateAccount(owner,"economy-test-only"))throw new InvalidDataException("Classic account");
        var created=store.CreateCharacter(owner,"Classic",job:0,slot:0)??throw new InvalidDataException("Classic role");
        var peer=store.CreateCharacter(owner,"ClassicPeer",job:0,slot:1)??throw new InvalidDataException("Classic peer");
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
        var saveRow=typeof(CharStore).GetMethod("SaveRosterRow",Private)!;
        var apply=typeof(GameServer).GetMethod("ApplyTicketRow",BindingFlags.Static|BindingFlags.NonPublic)!;
        var dispatch=typeof(GameServer).GetMethod("DispatchTestSerializedAsync",Private)!;
        var ensure=typeof(GameServer).GetMethod("EnsureAuctionStateAsync",Private)!;
        var auction=typeof(GameServer).GetField("_auctionState",Private)!;
        var clock=typeof(GameServer).GetMethod("Clock03",Private)!;
        var remind=typeof(GameServer).GetMethod("RemindClassicMailAsync",Private)!;
        var game=new GameServer(config,store,log,new AuthPending());
        var defaults=game.Activities.Read();var settings=game.Activities.Update(defaults.Revision,true,defaults.Events.Select(e=>e with{Enabled=e.Id==2636}).ToArray());
        if(!ActivityControl.VisibleEventIds(settings).Contains((ushort)2636))throw new InvalidDataException("Original classic operator schedule");
        MemoryStream wire=new();
        GameSession Session()=>new(){Authed=true,Account=owner,Roster=store.ListCharacters(owner),Phase="CharacterList",Town=38,Area=1,Stream=wire,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
        var actor=Session();
        async Task<byte[][]> Frames(){using var input=new MemoryStream(wire.ToArray(),false);var frames=new List<byte[]>();while(input.Position<input.Length)frames.Add(await Wire.ReadServerFrameAsync(input,CancellationToken.None));return frames.ToArray();}
        async Task<byte[][]> Dispatch(ushort opcode,byte[] body){wire.SetLength(0);wire.Position=0;var args=new object?[dispatch.GetParameters().Length];args[0]=wire;args[1]=actor;args[2]="classic-source";args[3]=opcode;args[4]=body;await(Task)dispatch.Invoke(game,args)!;return await Frames();}
        JsonElement? Cache()=>auction.GetValue(game) is {} value?JsonSerializer.SerializeToElement(value):null;
        object ClockView(object timer)=>new{Character=(int)timer.GetType().GetField("Character")!.GetValue(timer)!,QueuedBytes=(int)timer.GetType().GetField("ClassicQueuedBytes")!.GetValue(timer)!,BeforeReply=(bool)timer.GetType().GetField("ClassicBeforeReply")!.GetValue(timer)!,Reminder=(long)timer.GetType().GetField("ClassicReminder")!.GetValue(timer)!};
        void Seed(Action<JsonObject>? mutate=null){var row=store.FindCharacter(created.Id)!;var state=JsonNode.Parse(row.StateJson)!.AsObject();foreach(string key in new[]{"equipment_lock","sort_lock","inventory_locks","unsealed","durability","equipment_craft","change_ability","skill_switch_cn"})state.Remove(key);state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["inventory"]=new JsonArray(new JsonArray(65,DanjinClassic.Jar,25));mutate?.Invoke(state);var saved=commit.Invoke(store,[row,state.ToJsonString()]) as CharRow??throw new InvalidDataException("Classic original seed");if(actor.Selected!=null)apply.Invoke(null,[actor,saved]);}
        Seed();await Dispatch(4,[0,0]);await Dispatch(7,[]);
        await(Task)ensure.Invoke(game,[])!;
        if(!(bool)typeof(GameServer).GetMethod("SaveAuctionState",Private)!.Invoke(game,[auction.GetValue(game)])!)throw new InvalidDataException("Original classic initial document fixture");
        actor=Session();var initial=Snapshot();var entry=await Dispatch(4,[0,0]);var selected=Snapshot();
        Sql("CREATE TABLE classic_doc_trace (ordinal_value BIGINT NOT NULL AUTO_INCREMENT PRIMARY KEY,revision BIGINT NOT NULL,payload LONGTEXT NOT NULL)");
        Sql("CREATE TRIGGER classic_trace AFTER UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' THEN INSERT INTO classic_doc_trace(revision,payload) VALUES(NEW.revision,NEW.payload); END IF; END");
        var cases=new List<object>();
        byte[] Body(byte mode=0,ushort slot=65,uint item=(uint)DanjinClassic.Jar){var body=new byte[20];body[13]=mode;BitConverter.TryWriteBytes(body.AsSpan(14),slot);BitConverter.TryWriteBytes(body.AsSpan(16),item);return body;}
        async Task Step(string name,byte[] body,bool reset=true,Action<JsonObject>? mutate=null,string fault="",bool stale=false,bool beforeReply=false)
        {
            Stage="classic-case-"+cases.Count;if(reset)Seed(mutate);
            if(stale){var row=store.FindCharacter(created.Id)!;var file=typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;var rows=(System.Collections.IList)file.GetType().GetProperty("Characters")!.GetValue(file)!;int index=Enumerable.Range(0,rows.Count).First(i=>((CharRow)rows[i]!).Id==row.Id);saveRow.Invoke(store,[index,row with{StateJson=JsonSerializer.Serialize(JsonSerializer.Deserialize<JsonElement>(row.StateJson),new JsonSerializerOptions{WriteIndented=true})}]);if(store.FindCharacter(row.Id)!.StateJson==actor.Selected!.StateJson)throw new InvalidDataException("Original stale raw witness");}
            var timer=clock.Invoke(game,[actor,created.Id])!;timer.GetType().GetField("ClassicBeforeReply")!.SetValue(timer,beforeReply);
            var clockBefore=ClockView(timer);
            var before=Snapshot();var cacheBefore=Cache();var rowBefore=actor.Selected!;Sql("DELETE FROM classic_doc_trace");
            CharRow? cost=null;
            if(body.Length==20&&body[13]<=1&&BitConverter.ToUInt32(body,16)==DanjinClassic.Jar)
                cost=store.FestivalExchange(rowBefore,[(DanjinClassic.Jar,body[13]==0?1:10,(int?)BitConverter.ToUInt16(body,14))])?.After;
            if(JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(Snapshot()))throw new InvalidDataException("Classic direct cost must remain read-only");
            if(fault=="document")Sql("CREATE TRIGGER classic_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated classic document failure'");
            if(fault=="role")Sql("CREATE TRIGGER classic_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated classic role failure'");
            if(fault=="flatten")Sql("CREATE TRIGGER classic_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' AND JSON_EXTRACT(NEW.payload,'$.Pending') IS NULL THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated classic flatten failure'; END IF; END");
            if(fault=="role+flatten"){
                Sql("CREATE TRIGGER classic_fault_role BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated classic unpaid role failure'");
                Sql("CREATE TRIGGER classic_fault_flatten BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' AND JSON_EXTRACT(NEW.payload,'$.Pending') IS NULL THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated classic unpaid cleanup failure'; END IF; END");
            }
            while(DateTimeOffset.UtcNow.Millisecond>100)await Task.Delay(2);long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();byte[][] frames=[];string? error=null;
            try{frames=await Dispatch(1956,body);}catch(Exception failure){error=failure.GetType().Name;frames=await Frames();}finally{if(fault=="role+flatten"){Sql("DROP TRIGGER classic_fault_role");Sql("DROP TRIGGER classic_fault_flatten");}else if(fault!="")Sql("DROP TRIGGER classic_fault");}
            long after=DateTimeOffset.UtcNow.ToUnixTimeSeconds();if(now!=after)throw new InvalidDataException("Original classic trusted second boundary");
            var checkpoint=Snapshot();var cacheAfter=Cache();
            var traces=Rows("SELECT JSON_OBJECT('Revision',revision,'Payload',CAST(payload AS JSON)) FROM classic_doc_trace ORDER BY ordinal_value");
            var result=frames.SingleOrDefault(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==1956);
            if(result==null||error!=null)throw new InvalidDataException("Classic actual source result");
            bool saved=result[16]==1;
            if(fault=="flatten"&&!saved||fault is "document" or "role" or "role+flatten"&&saved||stale&&saved||beforeReply&&saved)throw new InvalidDataException("Classic failure committed prefix");
            if(saved&&(result.Length!=192||cacheAfter==null))throw new InvalidDataException("Classic fixed native result body");
            cases.Add(new{Name=name,Body=body,Now=now,ClockAfter=after,Before=before,After=checkpoint,CacheBefore=cacheBefore,CacheAfter=cacheAfter,ClockBefore=clockBefore,ClockAfterCommand=ClockView(timer),Row=rowBefore,SelectedAfter=actor.Selected,FixedRevision=rowBefore.FixedMaterialRevision,Cost=cost,Fault=fault,Stale=stale,BeforeReply=beforeReply,Saved=saved,Trace=traces,Frames=frames,Error=error});
        }
        Action<JsonObject> full=s=>{var bag=s["inventory"]!.AsArray();for(int i=66;i<=96;i++)bag.Add(new JsonArray(i,8474,1));for(int i=3;i<=8;i++)bag.Add(new JsonArray(i,8474,1));for(int i=121;i<=152;i++)bag.Add(new JsonArray(i,8474,1));};
        if(legacy)
        {
            await Step("legacy-original-classic",Body(),mutate:full);
            var current=store.FindCharacter(created.Id)!;
            var file=typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;
            var rows=(System.Collections.IList)file.GetType().GetProperty("Characters")!.GetValue(file)!;
            int index=Enumerable.Range(0,rows.Count).First(i=>((CharRow)rows[i]!).Id==created.Id);
            saveRow.Invoke(store,[index,current with{Level=100}]);apply.Invoke(null,[actor,store.FindCharacter(created.Id)!]);
            var input=Snapshot();var inputRow=actor.Selected!;var cache=Cache();
            var publish=typeof(GameServer).GetMethod("PublishGraveAsync",Private)!;
            wire.SetLength(0);wire.Position=0;
            long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            await(Task)publish.Invoke(game,[wire,actor,true])!;
            var graveFrames=await Frames();var graveAfter=Snapshot();var graveCache=Cache();
            if(graveFrames.Length!=1||BitConverter.ToUInt16(graveFrames[0],1)!=2052||JsonSerializer.Serialize(input)!=JsonSerializer.Serialize(graveAfter))throw new InvalidDataException("Original high-level independent Grave read");
            await Dispatch(7,[]);actor=Session();
            if(JsonSerializer.Serialize(input)!=JsonSerializer.Serialize(Snapshot()))throw new InvalidDataException("Original high-level return roster read-only");
            var send=typeof(GameServer).GetMethod("SendAsync",Private)!;
            byte channel=(byte)typeof(GameServer).GetMethod("LoginChannelType",Private|BindingFlags.Static)!.Invoke(game,[actor])!;
            await(Task)send.Invoke(game,[wire,actor,(byte)1,(ushort)1,Packets.LoginBody(1,config.PublicAddress,config.RelayPort,channel),"classic-fixture-connect",false])!;
            await Dispatch(8,[]);await Dispatch(637,[]);
            if(JsonSerializer.Serialize(input)!=JsonSerializer.Serialize(Snapshot()))throw new InvalidDataException("Original high-level C8 settings/roster read-only");
            wire.SetLength(0);wire.Position=0;var selectFrames=await Dispatch(4,[0,0]);
            if(!selectFrames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1))throw new InvalidDataException("Original high-level existing classic C4");
            Console.WriteLine("CSHARP_FD72_CLASSIC_JAR_LEGACY_PASS grave=1 c4=1 prior-classic=true");
            return new{Owner=owner,Settings=settings,Input=input,Row=inputRow,Cache=cache,Now=now,GraveFrames=graveFrames,GraveAfter=graveAfter,GraveCacheAfter=graveCache,SelectFrames=selectFrames,SelectAfter=Snapshot(),SelectCacheAfter=Cache()};
        }
        if(publication)
        {
            var faults=new List<object>();
            for(int failAt=0;failAt<=5;failAt++)
            {
                Stage="classic-publication-"+failAt;
                wire=new MemoryStream();game=new GameServer(config,store,log,new AuthPending());actor=Session();
                await Dispatch(4,[0,0]);Seed(full);
                var output=new FaultStream(failAt);wire=output;actor.Stream=output;
                var timer=clock.Invoke(game,[actor,created.Id])!;
                var before=Snapshot();var cacheBefore=Cache();var rowBefore=actor.Selected!;var clockBefore=ClockView(timer);
                var captures=new List<object>();
                output.Observe=frame=>captures.Add(new{Frame=frame,Image=Snapshot(),Cache=Cache(),Selected=actor.Selected,Clock=ClockView(timer),TransportFailed=actor.TransportFailed});
                while(DateTimeOffset.UtcNow.Millisecond>100)await Task.Delay(2);
                long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();string? error=null;
                try{await Dispatch(1956,Body());}catch(Exception failure){error=failure.GetBaseException().GetType().Name;}
                long after=DateTimeOffset.UtcNow.ToUnixTimeSeconds();if(after!=now)throw new InvalidDataException("Original classic publication second boundary");
                var frames=await Frames();
                if(failAt==0&&(error!=null||frames.Length!=5||output.Attempted.Count!=5))throw new InvalidDataException("Original classic complete publication");
                if(failAt>0&&(error!="IOException"||frames.Length!=failAt-1))throw new InvalidDataException("Original classic failed publication prefix");
                faults.Add(new{FailAt=failAt,Now=now,Body=Body(),Before=before,After=Snapshot(),CacheBefore=cacheBefore,CacheAfter=Cache(),Row=rowBefore,SelectedAfter=actor.Selected,ClockBefore=clockBefore,ClockAfterCommand=ClockView(timer),TransportFailed=actor.TransportFailed,Attempted=output.Attempted,Captures=captures,Frames=frames,Error=error});
            }
            Console.WriteLine("CSHARP_FD72_CLASSIC_JAR_PUBLICATION_PASS cases=6 source-io=5");
            return new{Owner=owner,Settings=settings,Cases=faults};
        }
        await Step("single",Body());await Step("repeat-single",Body(),reset:false);
        await Step("ten-split-priority",Body(1,66),mutate:s=>s["inventory"]=new JsonArray(new JsonArray(65,DanjinClassic.Jar,2),new JsonArray(66,DanjinClassic.Jar,3),new JsonArray(67,DanjinClassic.Jar,5)));
        await Step("spent-ten",Body(1,66),reset:false);
        await Step("full-ten-mail",Body(1),mutate:full);
        await Step("locked-source",Body(),mutate:s=>s["sort_lock"]=new JsonObject{["65"]=false});
        await Step("duplicate-source",Body(),mutate:s=>s["inventory"]!.AsArray().Add(new JsonArray(65,DanjinClassic.Jar,1)));
        await Step("wrong-slot",Body(0,9),mutate:s=>s["inventory"]=new JsonArray(new JsonArray(9,DanjinClassic.Jar,25)));
        await Step("short",Body()[..19]);await Step("mode-invalid",Body(2));await Step("item-invalid",Body(item:31));
        await Step("before-reply",Body(),beforeReply:true);
        await Step("insufficient-ten",Body(1),mutate:s=>s["inventory"]=new JsonArray(new JsonArray(65,DanjinClassic.Jar,9)));
        await Step("stale-raw",Body(),stale:true);
        await Step("initial-document-fault",Body(),fault:"document");await Step("receipt-role-fault",Body(),fault:"role");
        await Step("final-flatten-fault",Body(1),mutate:full,fault:"flatten");
        var recoveryBefore=Snapshot();var recoveryCacheBefore=Cache();game=new GameServer(config,store,log,new AuthPending());
        typeof(GameServer).GetMethod("RegisterOnline",Private)!.Invoke(game,[actor]);
        await(Task)ensure.Invoke(game,[])!;var recoveryAfter=Snapshot();var recoveryCacheAfter=Cache();
        wire.SetLength(0);wire.Position=0;await(Task)remind.Invoke(game,[wire,actor])!;var reminder=await Frames();var reminderAfter=Snapshot();
        wire.SetLength(0);wire.Position=0;await(Task)remind.Invoke(game,[wire,actor])!;var repeatReminder=await Frames();
        if(reminder.Length==0||repeatReminder.Length!=0||JsonSerializer.Serialize(reminderAfter)!=JsonSerializer.Serialize(Snapshot()))throw new InvalidDataException("Classic read-only reminder/repeat witness");
        await Step("unpaid-pending-cleanup-fault",Body(1),mutate:full,fault:"role+flatten");
        var unpaidBefore=Snapshot();var unpaidCacheBefore=Cache();game=new GameServer(config,store,log,new AuthPending());
        await(Task)ensure.Invoke(game,[])!;var unpaidAfter=Snapshot();var unpaidCacheAfter=Cache();
        if(cases.Count!=18)throw new InvalidDataException("Classic source case accounting");
        Console.WriteLine("CSHARP_FD72_CLASSIC_JAR_SOURCE_PASS cases=18 recovery=2 reminder=1");
        return new{Owner=owner,Peer=peer.Id,Settings=settings,Initial=initial,Entry=entry,Selected=selected,Cases=cases,
            Recovery=new{Before=recoveryBefore,After=recoveryAfter,CacheBefore=recoveryCacheBefore,CacheAfter=recoveryCacheAfter},UnpaidRecovery=new{Before=unpaidBefore,After=unpaidAfter,CacheBefore=unpaidCacheBefore,CacheAfter=unpaidCacheAfter},Reminder=new{Frames=reminder,RepeatedFrames=repeatReminder,After=reminderAfter}};
    }
}
