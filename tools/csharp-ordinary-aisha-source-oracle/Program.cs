using FreshRoot;
using MySqlConnector;
using System.Buffers.Binary;
using System.Collections.Concurrent;
using System.Net;
using System.Net.Sockets;
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;
// Fixed original source. Only the read-only ordinary Aisha guidance.
// Controlled role level only; source original past-quest Plan and C1449
// must really produce prerequisite 3156 before ordinary town entry.
// No direct position/quest/asset seed, lesson acceptance, challenge or reward.
const BindingFlags Hidden=BindingFlags.Instance|BindingFlags.NonPublic;
const string phrase="爱莎指引";
const string guidance="爱莎 · 35级决斗和称号独胜/双胜/助阵、45级单挑/擂台/配合/个人、50级修炼、85级进阶。完成修炼或进阶后可练勇士。名称加接取，例如“单挑接取”。";
string phase="arguments";
try{
    if(args.Length!=1)throw new ArgumentException("Private evidence path");
    const string pin="fd72e69992bcdf9cf46257469944832420df8a28";
    string rust=Environment.GetEnvironmentVariable("RUST_COMMIT")!;
    if(Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=pin||!Regex.IsMatch(rust,"^[a-f0-9]{40}$"))throw new InvalidDataException("Fixed source pin");
    phase="fixture-config";
    string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")!;
    string dbUser=Environment.GetEnvironmentVariable("RUST_AUTH_TEST_USER")!;
    string[] subjects=["ADULT","LOW"];
    var owners=subjects.ToDictionary(s=>s,s=>Environment.GetEnvironmentVariable("CN100_AISHA_"+s+"_OWNER")!);
    var macs=subjects.ToDictionary(s=>s,s=>Environment.GetEnvironmentVariable("CN100_AISHA_"+s+"_MAC")!);
    var password=Environment.GetEnvironmentVariable("CN100_TEST_GAME_PASSWORD")!;
    var options=new MySqlConnectionStringBuilder(connection);
    if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=dbUser||!Regex.IsMatch(dbUser,"^cn100_audit_[0-9a-f]{12}$")||
        !Regex.IsMatch(options.Database,"^dnf100_ordinary_aisha_source_[0-9]+$")||!Regex.IsMatch(options.Password,"^[0-9a-f]{48}$")||
        !Regex.IsMatch(password,"^[0-9a-f]{48}$")||owners.Values.Distinct().Count()!=2||owners.Values.Any(v=>!Regex.IsMatch(v,"^fixture_[0-9a-f]{12}$"))||
        macs.Values.Distinct().Count()!=2||macs.Values.Any(v=>!Regex.IsMatch(v,"^[0-9a-f]{12}$")))throw new InvalidDataException("Local fixture only");
    void Need(bool ok){if(!ok)throw new InvalidDataException("Original Aisha guidance observation");}
    Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
    phase="source-init";
    var dir=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;Directory.CreateDirectory(dir);
    var config=new AppConfig();CharStore.InitializeMySql(config);var log=new FileLog(Path.Combine(dir,"source-log"));var worldDir=Path.Combine(dir,"source-world");var store=new CharStore(config,log,worldDir);
    Need(store.Counts()==(0,0));
    phase="source-roles";
    var roles=new Dictionary<string,int>();
    foreach(var label in subjects){
        Need(store.CreateAccount(owners[label],password));var row=store.CreateCharacter(owners[label],"Guide"+label,0,0,0)!;
        roles[label]=row.Id;Need(row.Job==0&&row.Level==1&&!CharStore.GetCompletedQuests(row).Contains(3156u));
        row=store.SetLevel(owners[label],row.Id,label=="ADULT"?35:34)!;
        Need(row.Level==(label=="ADULT"?35:34)&&!CharStore.GetCompletedQuests(row).Contains(3156u)&&!TownResume.RegionAccessAllowed(row,39,0));
    }
    CharRow Row(string label)=>store.FindCharacter(roles[label])??throw new InvalidDataException("Current owned role");
    phase="source-sql";
    using var sql=new MySqlConnection(connection);sql.Open();
    string Scalar(string command){using var q=new MySqlCommand(command,sql);return q.ExecuteScalar()?.ToString()??throw new InvalidDataException("Source scalar");}
    string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}
    object Capture(){var accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id");var chars=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id");var docs=new List<object>();using(var q=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))using(var r=q.ExecuteReader())while(r.Read())docs.Add(new{Key=r.GetString(0),Revision=r.GetInt64(1),Raw=r.GetString(2)});return new{Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),Globals=Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"),Accounts=accounts,Characters=chars,Documents=docs};}
    string Physical()=>JsonSerializer.Serialize(Capture());long Revision()=>long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1"));
    phase="source-listeners";
    var pending=new AuthPending();var stop=new CancellationTokenSource();var auth=new AuthHttpHost(store,log,pending,IPAddress.Loopback);var authLoop=auth.RunAsync(stop.Token);
    var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();var game=new GameServer(config,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
    var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Hidden)!.GetValue(game)!;
    var initial=Capture();var cases=new List<object>();LessonClient? peer=null;
    bool Key(byte[] frame,byte cls,ushort op)=>frame[0]==cls&&BitConverter.ToUInt16(frame,1)==op;
    GameSession Current(string label){
        Need(online.Count==1&&online.TryGetValue(roles[label],out var session)&&session.Account==owners[label]&&session.Selected?.Id==roles[label]);
        return online[roles[label]];
    }
async Task<LessonClient> Join(string label){
    var owner=owners[label];var mac=macs[label];var body=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac});
    using(var tcp=new TcpClient()){await tcp.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var stream=tcp.GetStream();var request=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");await stream.WriteAsync(request);await stream.WriteAsync(body);using var response=new MemoryStream();await stream.CopyToAsync(response);Need(Encoding.ASCII.GetString(response.ToArray()).StartsWith("HTTP/1.1 200"));}
    var peer=new LessonClient();await peer.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));Need(Key(await peer.Read(timeout.Token),1,1));
    await peer.Send(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray(),timeout.Token);await peer.Send(8,[],timeout.Token);
    var roster=new List<byte[]>();for(int i=0;i<30;i++){var f=await peer.Read(timeout.Token);roster.Add(f);if(Key(f,0,1767))break;}Need(roster.Any(f=>Key(f,0,2))&&Key(roster[^1],0,1767));
    var mid=new List<byte>();var name=Encoding.ASCII.GetBytes(owner);Wire.PutU32(mid,(uint)name.Length);mid.AddRange(name);mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);await peer.Send(1,mid.ToArray(),timeout.Token);var login=await peer.Read(timeout.Token);Need(Key(login,1,1)&&login[16]==1);
    var selection=await peer.Exchange(4,[0,0]);Need(selection.Any(f=>Key(f,1,4)&&f[16]==1));var ready=await peer.Exchange(1715,new byte[16]);var current=Current(label);Need(current.Phase=="Town"&&current.BackpackInitSent&&!current.EntryQuestSyncPending);return peer;
}
    async Task Leave(){
        Need(peer!=null);
        using(var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30))){
            await peer!.Send(3,[0],timeout.Token);Need(Key(await peer.Read(timeout.Token),1,3));Need(await peer.Client.GetStream().ReadAsync(new byte[1],timeout.Token)==0);
        }
        peer!.Dispose();peer=null;
        for(int i=0;i<100&&online.Count!=0;i++)await Task.Delay(20);
        Need(online.Count==0);
    }
    async Task TutorialReturn(string label){
        phase="tutorial-source-gate";var original=Row(label);var current=Current(label);
        Need(current.Phase=="Town"&&current.Selected?.Id==original.Id&&!CharStore.IsTutorialFinished(original)&&current.BackpackInitSent);
        var route=TutorialCatalog.For(original);
        Need(route.Job==original.Job&&route.Grow==0&&!route.EventOnly&&route.Dungeon==7115);
        var before=Capture();var priorBag=CharStore.GetInventory(original).ToArray();var priorDone=CharStore.GetCompletedQuests(original).ToArray();
        int priorGold=CharStore.GetGold(original),priorCera=CharStore.GetCera(original);ulong priorExp=CharStore.GetExp(original);
        bool NoReward(byte[][] frames)=>!frames.Any(f=>Key(f,0,31)||Key(f,0,34)||Key(f,0,35)||Key(f,0,38)||Key(f,0,39)||Key(f,1,46)||Key(f,1,43));
        phase="tutorial-bootstrap";var entered=await peer!.Exchange(120,[]);
        current=Current(label);
        Need(current.Phase=="DungeonSelect"&&current.DungeonId==route.Dungeon&&current.MapId==Packets.DungeonFirstRoom(route.Dungeon)
            && entered.Any(f=>Key(f,1,16)&&f[16]==1)&&entered.Any(f=>Key(f,0,29))&&NoReward(entered));
        var enteredState=Capture();phase="tutorial-load";var loaded=await peer.Exchange(37,[]);
        current=Current(label);
        Need(current.Phase=="Dungeon"&&current.DungeonId==route.Dungeon&&current.MapId==Packets.DungeonFirstRoom(route.Dungeon)
            && current.RoomKills.Count==0&&current.Kills==0&&current.PickedDrops.Count==0&&!current.Op31Sent&&!current.SettlementStarted&&!current.SettlementPublished
            && !CharStore.IsTutorialFinished(Row(label))&&NoReward(loaded));
        var loadedState=Capture();phase="tutorial-incomplete-exit";long revision=Revision();var returned=await peer.Exchange(42,[]);
        current=Current(label);var saved=Row(label);
        Need(returned.Any(f=>Key(f,1,42)&&f[16]==1)&&returned.Any(f=>Key(f,0,23))&&NoReward(returned)
            && current.Phase=="Town"&&current.Town==route.Town[0]&&current.Area==route.Town[1]
            && current.X==route.Position[0]&&current.Y==route.Position[1]&&CharStore.IsTutorialFinished(saved)
            && current.Kills==0&&!current.Op31Sent&&!current.SettlementStarted&&!current.SettlementPublished&&Revision()>revision);
        Need(saved.Id==original.Id&&saved.AccountId==original.AccountId&&saved.Level==original.Level&&CharStore.GetExp(saved)==priorExp
            && CharStore.GetGold(saved)==priorGold&&CharStore.GetCera(saved)==priorCera&&CharStore.GetInventory(saved).SequenceEqual(priorBag)
            && CharStore.GetCompletedQuests(saved).SequenceEqual(priorDone)&&!CharStore.GetCompletedQuests(saved).Contains(3156u)
            && !TownResume.RegionAccessAllowed(saved,39,0));
        cases.Add(new{Label=label+"-tutorial",ActualOriginalEntry=true,ActualIncompleteReturn=true,NoKillOrReward=true,Before=before,Entered=entered,EnteredState=enteredState,Loaded=loaded,LoadedState=loadedState,Returned=returned,After=Capture()});
    }
    async Task Past(string label){
        // The original tutorial return retains its last dungeon identifier.
        // A normal genuine owner roster reselect resets the runtime, without
        // manufacturing a completion or changing any quest eligibility.
        phase="past-ready-reselect";var returned=Row(label);
        Need(CharStore.IsTutorialFinished(returned)&&!CharStore.GetCompletedQuests(returned).Contains(3156u));
        var roster=await peer!.Exchange(7,[]);Need(roster.Any(f=>Key(f,1,7)&&f[16]==1));
        var selected=await peer.Exchange(4,[0,0]);Need(selected.Any(f=>Key(f,1,4)&&f[16]==1));
        var ready=await peer.Exchange(1715,new byte[16]);var current=Current(label);
        Need(current.Phase=="Town"&&current.DungeonId==0&&current.MapId==0&&current.BackpackInitSent&&!current.EntryQuestSyncPending
            && CharStore.IsTutorialFinished(Row(label))&&!CharStore.GetCompletedQuests(Row(label)).Contains(3156u)&&Row(label).Id==returned.Id);
        var row=Row(label);var old=Physical();long rev=Revision();var physicalBefore=JsonSerializer.SerializeToElement(Capture());
        Need(!CharStore.GetCompletedQuests(row).Contains(3156u)&&!TownResume.RegionAccessAllowed(row,39,0));
        var plan=PastQuests.Plan(row);
        // Fail closed if original Plan does not establish the prerequisite.
        Need(plan.Contains(3156u));
        phase="past-preview";var preview=await peer!.Exchange(1422,new byte[4]);Need(preview.Any(f=>Key(f,1,1422)&&f[16]==1)&&Physical()==old);
        phase="past-invalid";var invalidPreview=await peer.Exchange(1422,[1,0,0,0]);
        var invalidSkip=await peer.Exchange(1449,[1]);Need(invalidPreview.Any(f=>Key(f,1,1422)&&f.AsSpan(16).SequenceEqual(Packets.Fail(7)))&&invalidSkip.All(f=>!Key(f,0,14)&&!Key(f,0,561)&&!Key(f,0,342)&&!Key(f,0,21))&&Physical()==old);
        phase="past-rollback";
        void Sql(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
        byte[][] rollback;
        Sql("CREATE TRIGGER aisha_past_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic Aisha past save failure'");
        try{
            rollback=await peer.Exchange(1449,[]);
            Need(Physical()==old&&rollback.All(f=>!Key(f,0,14))&&rollback.Any(f=>Key(f,0,561))&&rollback.Any(f=>Key(f,0,342))&&rollback.Any(f=>Key(f,0,21)));
        }
        finally{Sql("DROP TRIGGER aisha_past_fault");}
        phase="past-success";var clear=await peer.Exchange(1449,[]);
        var saved=Row(label);Need(Revision()==rev+1&&CharStore.GetCompletedQuests(saved).Contains(3156u)&&TownResume.RegionAccessAllowed(saved,39,0)&&saved.Id==row.Id&&saved.AccountId==row.AccountId&&saved.Level==row.Level);
        Need(clear.Any(f=>Key(f,0,561))&&clear.Any(f=>Key(f,0,342))&&clear.Any(f=>Key(f,0,21)));
        var physicalAfter=JsonSerializer.SerializeToElement(Capture());
        foreach(string key in new[]{"Accounts","Globals","Documents"})
            Need(physicalBefore.GetProperty(key).GetRawText()==physicalAfter.GetProperty(key).GetRawText());
        var oldRows=physicalBefore.GetProperty("Characters").EnumerateArray().Select(v=>v.GetString()!).ToArray();
        var newRows=physicalAfter.GetProperty("Characters").EnumerateArray().Select(v=>v.GetString()!).ToArray();
        Need(oldRows.Length==2&&newRows.Length==2);
        for(int i=0;i<oldRows.Length;i++)
            if(JsonSerializer.Deserialize<CharRow>(oldRows[i])!.Id!=row.Id)Need(oldRows[i]==newRows[i]);
        Need(plan.All(id=>CharStore.GetCompletedQuests(saved).Contains(id)));
        phase="past-repeat";var repeatPlan=PastQuests.Plan(saved);Need(repeatPlan.Length==0);
        string completedPhysical=Physical();var repeat=await peer.Exchange(1449,[]);
        Need(Physical()==completedPhysical&&repeat.All(f=>!Key(f,0,14))&&repeat.Any(f=>Key(f,0,561))&&repeat.Any(f=>Key(f,0,342))&&repeat.Any(f=>Key(f,0,21)));
        cases.Add(new{Label=label+"-past",Plan3156=true,ActualFreshReselect=true,FreshRoster=roster,FreshSelection=selected,FreshReady=ready,Plan=plan,RepeatPlan=repeatPlan,Before=physicalBefore,Preview=preview,InvalidPreview=invalidPreview,InvalidSkip=invalidSkip,Rollback=rollback,Clear=clear,Repeat=repeat,After=Capture()});
    }
    var travel=new List<object>();
    async Task<byte[][]> MoveStep(string label,string visit,ushort op,byte[] body){
        var current=Current(label);var before=Capture();
        var from=(current.Town,current.Area,current.X,current.Y,current.Dir);
        var frames=await peer!.Exchange(op,body);
        var now=Current(label);
        travel.Add(new{Label=label,Visit=visit,Opcode=op,Body=body,Before=before,After=Capture(),Frames=frames,
            From=new{from.Town,from.Area,from.X,from.Y,from.Dir},To=new{now.Town,now.Area,now.X,now.Y,now.Dir}});
        return frames;
    }
    async Task Area(string label,string visit,uint town,byte area,ushort x,ushort y){
        phase="travel-source-gate";var source=Current(label);var origin=(source.Town,source.Area);var row=Row(label);
        var destination=new TownResume(town,area,x,y,5);
        Need(TownResume.RegionAccessAllowed(row,town,area)&&destination.Allowed(row));
        byte[] pre=new byte[17];BitConverter.GetBytes(town).CopyTo(pre,0);pre[4]=area;pre[16]=3;
        phase="travel-precheck";var check=await MoveStep(label,visit,745,pre);Need(check.Any(f=>Key(f,1,745)&&f[16]==1));
        byte[] move=new byte[20];BitConverter.GetBytes(town).CopyTo(move,0);move[4]=area;BitConverter.GetBytes(x).CopyTo(move,5);BitConverter.GetBytes(y).CopyTo(move,7);move[9]=5;
        BitConverter.GetBytes(origin.Town).CopyTo(move,10);move[14]=(byte)origin.Area;
        phase="travel-area";var response=await MoveStep(label,visit,36,move);
        var current=Current(label);Need(current.Phase=="Town"&&current.Town==town&&current.Area==area&&current.X==x&&current.Y==y);
        Need(response.Any(f=>Key(f,0,23)));
    }
    async Task Plaza(string label,string visit){
        var current=Current(label);
        // The default Seria street38/0 is not a remembered-public-town
        // entry. Walk through the exact source room mat, never synthesize
        // a public street entitlement or write the selected position.
        if(current.Town==38&&current.Area==1){
            phase="seria-exit";Need(current.Phase=="Town"&&current.BackpackInitSent&&CharStore.IsTutorialFinished(Row(label)));
            byte[] door=new byte[7];BitConverter.GetBytes((ushort)450).CopyTo(door,0);BitConverter.GetBytes((ushort)340).CopyTo(door,2);door[4]=5;
            var departed=await MoveStep(label,visit,35,door);current=Current(label);
            Need(departed.Any(f=>Key(f,0,23))&&current.Phase=="Town"&&current.Area==0
                && (current.Town==38&&current.X==622&&current.Y==196||current.Town==39&&new TownResume(39,0,current.X,current.Y,current.Dir).Allowed(Row(label))));
        }
        if(current.Town==38&&current.Area==0)await Area(label,visit,39,0,582,188);
        else{
            phase="travel-remembered";Need(current.Town==39&&current.Area==0&&new TownResume(39,0,582,188,5).Allowed(Row(label)));
            byte[] far=new byte[7];BitConverter.GetBytes((ushort)582).CopyTo(far,0);BitConverter.GetBytes((ushort)188).CopyTo(far,2);far[4]=5;
            await MoveStep(label,visit,35,far);current=Current(label);
            Need(current.Town==39&&current.Area==0&&current.X==582&&current.Y==188);
        }
    }
    async Task Near(string label,string visit){
        const ushort x=1934,y=190;
        Need(Current(label).Town==39&&Current(label).Area==0&&new TownResume(39,0,x,y,5).Allowed(Row(label)));
        byte[] walk=new byte[7];BitConverter.GetBytes(x).CopyTo(walk,0);BitConverter.GetBytes(y).CopyTo(walk,2);walk[4]=5;
        await MoveStep(label,visit,35,walk);var now=Current(label);Need(now.X==x&&now.Y==y);
    }
    byte[] Chat(string text){using var ms=new MemoryStream();using var w=new BinaryWriter(ms);w.Write((byte)3);w.Write((ushort)0);w.Write(0u);Need(NativeSocialText.Write(w,text,8));var b=ms.ToArray();Need(b.Length==19);return b;}
    string Feedback(byte[] f){if(!Key(f,0,488)||f.Length<21)return "";int at=17;return NativeSocialText.Read(f,ref at,1000,out var msg)&&at==f.Length?msg:"";}
    async Task Observe(string label,string kind,string text,bool guide){
        await peer!.Probe();await Task.Delay(300);
        string before=Physical();var physicalBefore=Capture();var current=Current(label);var position=(current.Town,current.Area,current.X,current.Y);var row=Row(label);
        var body=Chat(text);var frames=await peer.Exchange(17,body);var now=Current(label);
        Need(Physical()==before&&now.Selected?.Id==row.Id&&(now.Town,now.Area,now.X,now.Y)==position);
        var messages=frames.Where(f=>Key(f,0,488)).ToArray();
        if(guide){
            Need(messages.Length==2&&messages[0][16]==2&&messages[1][16]==3&&messages.All(f=>Feedback(f)==guidance)&&!frames.Any(f=>Key(f,0,12)));
        }else{
            // Original unmatched/insufficient cases remain the ordinary
            // chat path; only this isolated selected owner exists online.
            Need(messages.All(f=>Feedback(f)!=guidance)&&frames.Any(f=>Key(f,0,12)));
        }
        Need(!frames.Any(f=>Key(f,0,14)||Key(f,0,561)||Key(f,0,342)||Key(f,0,118)||Key(f,1,31)||Key(f,1,34)||Key(f,1,16)));
        cases.Add(new{Label=kind,Owner=label,Opcode=17,Body=body,Frames=frames,Before=physicalBefore,After=Capture(),Position=new{now.Town,now.Area,now.X,now.Y,now.Dir},PhysicalZero=true,Guide=guide});
    }
    try{
        phase="selection-adult";peer=await Join("ADULT");Need(Current("ADULT").Selected!.Level==35&&!game.Activities.Read().MasterEnabled);
        await TutorialReturn("ADULT");phase="past-adult";await Past("ADULT");
        phase="ordinary-plaza";await Plaza("ADULT","first-far");
        phase="wrong-location";await Observe("ADULT","wrong-location",phrase,false);
        phase="near-aisha";await Near("ADULT","first-near");
        phase="guide";await Observe("ADULT","guide",phrase,true);await Observe("ADULT","repeat-guide",phrase,true);
        phase="unmatched";await Observe("ADULT","unmatched","普通聊天",false);
        phase="reselect";Need((await peer.Exchange(7,[])).Any(f=>Key(f,1,7)&&f[16]==1));Need((await peer.Exchange(4,[0,0])).Any(f=>Key(f,1,4)&&f[16]==1));await peer.Exchange(1715,new byte[16]);
        Need(CharStore.GetCompletedQuests(Row("ADULT")).Contains(3156u));await Plaza("ADULT","reselect-far");phase="reselect";await Near("ADULT","reselect-near");await Observe("ADULT","reselect-guide",phrase,true);
        phase="relogin";await Leave();peer=await Join("ADULT");await Plaza("ADULT","relogin-far");phase="relogin";await Near("ADULT","relogin-near");await Observe("ADULT","relogin-guide",phrase,true);await Leave();
        phase="selection-low";peer=await Join("LOW");Need(Current("LOW").Selected!.Level==34);
        await TutorialReturn("LOW");phase="past-low";await Past("LOW");
        phase="low-level";await Plaza("LOW","first-far");phase="low-level";await Near("LOW","first-near");await Observe("LOW","low-level",phrase,false);await Leave();
        phase="evidence";File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=pin,RustCommit=rust,Owners=owners,Initial=initial,ControlledLevelsOnly=true,ActualTutorialIncompleteReturn=true,ActualPast3156=true,ActualPastRollbackRepeat=true,ActualNormalTown=true,NoTeachingOrRewards=true,NoOtherRecipients=true,Cases=cases,Travel=travel,Complete=true}));
    }
    finally{peer?.Dispose();auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();}
    Console.WriteLine("CSHARP_ORDINARY_AISHA_PASS controlled-levels=35/34 actual-tutorial-return=2 actual-C1449-3156=2 local-town=2 C17-guide=1 repeats=1 wrong-location=1 low-level=1 unmatched=1 zero-writes=1 reselect=1 relogin=1 no-other-recipient=1");
    Console.WriteLine("CSHARP_ORDINARY_AISHA_PAST_PASS actual-roles=2 dynamic-plan-3156=2 invalid=2 rollback=2 repeat-empty=2 full-state=2 no-seed=1");
    Console.WriteLine("CSHARP_ORDINARY_AISHA_GUIDE_VECTORS_PASS actual-travel=1 own-guide=1 zero-writes=1 physical=1 no-other-recipient=1");
}catch(Exception ex){var kind=ex.GetType().Name.ToLowerInvariant();if(kind is not ("invaliddataexception" or "argumentexception" or "targetinvocationexception" or "nullreferenceexception" or "invalidoperationexception" or "ioexception" or "mysqlexception" or "socketexception" or "operationcanceledexception" or "jsonexception" or "typeinitializationexception"))kind="other";Console.WriteLine($"CSHARP_ORDINARY_AISHA_FAIL phase={phase} kind={kind}");Environment.ExitCode=1;}
sealed class LessonClient:IDisposable{
    public TcpClient Client{get;}=new();ushort sequence;
    public async Task<byte[]> Read(CancellationToken token)=>await Wire.ReadServerFrameAsync(Client.GetStream(),token);
    public async Task Send(ushort opcode,byte[] body,CancellationToken token){byte[] frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),opcode);BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),sequence++);body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));await Client.GetStream().WriteAsync(frame,token);}
    public async Task<byte[][]> Exchange(ushort opcode,byte[] body){using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));await Send(opcode,body,timeout.Token);return await Probe();}
    public async Task<byte[][]> Probe(){using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));await Send(637,[],timeout.Token);var frames=new List<byte[]>();for(int i=0;i<512;i++){var f=await Read(timeout.Token);if(f[0]==1&&BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1))==637)return frames.ToArray();frames.Add(f);}throw new InvalidDataException("Source barrier");}
    public void Dispose()=>Client.Dispose();
}
