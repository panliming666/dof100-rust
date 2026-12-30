using FreshRoot;
using MySqlConnector;
using System.Collections.Concurrent;
using System.Reflection;
using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

// Fixed original account overview, no Destiny entry, allocation, reward,
// activity completion or state injection. A controlled Lv100 ordinary role
// and a naturally created Lv1 alternate share one generated private owner.
// The actual original ActivityControl.Update is used only in this isolated
// disposable source root; no production activity settings are touched.
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
const ushort Event=4171;
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
string stage="preflight";
void Need(bool ok,string label){if(!ok){Console.Error.WriteLine("Source F219 check: "+label);throw new InvalidDataException("Original Destiny default: "+label);}}
try
{
    Need(args.Length==1&&Environment.Version.Major==10&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"fixed original source");
    string rust=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
    string owner=Environment.GetEnvironmentVariable("F219_OWNER")??"",password=Environment.GetEnvironmentVariable("F219_PASSWORD")??"",mac=Environment.GetEnvironmentVariable("F219_MAC")??"";
    Need(Regex.IsMatch(rust,"^[a-f0-9]{40}$")&&Regex.IsMatch(owner,"^f219_[a-f0-9]{12}$")&&Regex.IsMatch(password,"^[a-f0-9]{48}$")&&Regex.IsMatch(mac,"^[a-f0-9]{12}$"),"disposable identity");
    string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??"";
    var options=new MySqlConnectionStringBuilder(connection);
    Need(options.Server=="127.0.0.1"&&options.Port==33360&&Regex.IsMatch(options.UserID,"^cn100_f219_[a-f0-9]{12}$")&&Regex.IsMatch(options.Database,"^dnf100_f219_destiny_source_[0-9]{23}$"),"dedicated private schema");
    string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
    Need(Path.GetFileName(output)=="source.json"&&!File.Exists(output),"exclusive private receipt");
    Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
    var config=new AppConfig();CharStore.InitializeMySql(config);
    var log=new FileLog(Path.Combine(dir,"source-log"));var store=new CharStore(config,log,Path.Combine(dir,"source-world"));
    Need(store.Counts()==(0,0),"empty isolated schema");
    Need(store.CreateAccount(owner,password),"actual original account");
    var high=store.CreateCharacter(owner,"DestinyHigh",0,0,0)??throw new InvalidDataException("Original high-role creation");
    byte grow=CharStore.NormalizeCareer(2,1);Need(grow==1&&SkillBranches.HasBranch(2,grow),"original ordinary low-role creation branch");
    var low=store.CreateCharacter(owner,"DestinyLow",2,1,grow)??throw new InvalidDataException("Original low-role creation");
    // Original controlled-level public operation; do not seed tutorial, quest or Destiny state.
    var staged=store.SetLevel(owner,high.Id,100)??throw new InvalidDataException("Controlled source level only");
    Need(staged.Level==100&&low.Level==1&&staged.AccountId==owner&&low.AccountId==owner&&staged.Id!=low.Id,"two actual own roles with controlled level only");
    CharRow Row(int id)=>store.FindCharacter(id)??throw new InvalidDataException("Missing current original role");
    Need(CharStore.GetCera(Row(high.Id))==0&&CharStore.GetCera(Row(low.Id))==0&&store.AdventureMaterials(owner).Festival==default,"no prior reward or festival material");

    using var sql=new MySqlConnection(connection);sql.Open();
    string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
    JsonElement[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var result=new List<JsonElement>();while(r.Read())result.Add(JsonSerializer.Deserialize<JsonElement>(r.GetString(0)));return result.ToArray();}
    object[] Documents(){using var q=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql);using var r=q.ExecuteReader();var a=new List<object>();while(r.Read())a.Add(new{Key=r.GetString(0),Revision=r.GetInt64(1),Raw=r.GetString(2)});return a.ToArray();}
    JsonNode Snapshot()=>JsonSerializer.SerializeToNode(new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id"),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id"),Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),Globals=JsonSerializer.Deserialize<JsonElement>(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1")),Documents=Documents()})!;
    JsonNode? OwnDestiny()
    {
        byte[]? raw=store.ReadNativeDocument("auction-mailbox");
        if(raw==null)return null;
        var state=JsonNode.Parse(raw)??throw new InvalidDataException("Original account document malformed");
        return state["Festivals"]?[owner]?["Destiny"]?.DeepClone();
    }
    JsonNode Assets()=>JsonSerializer.SerializeToNode(new{High=new{Gold=CharStore.GetGold(Row(high.Id)),Cera=CharStore.GetCera(Row(high.Id)),Bag=CharStore.GetInventory(Row(high.Id)).Select(r=>new{r.Slot,r.ItemId,r.Count})},Low=new{Gold=CharStore.GetGold(Row(low.Id)),Cera=CharStore.GetCera(Row(low.Id)),Bag=CharStore.GetInventory(Row(low.Id)).Select(r=>new{r.Slot,r.ItemId,r.Count})},Festival=store.AdventureMaterials(owner).Festival})!;
    Need(OwnDestiny()==null,"no persisted Destiny state before original read");
    var initialPhysical=Snapshot();
    AuthPending pending=new();var auth=new AuthHttpHost(store,log,pending);using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
    var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();var game=new GameServer(config,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
    ushort seq=0;
    byte[] Packet(ushort op,byte[] body){var f=new byte[13+body.Length];f[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(f.AsSpan(1),op);BinaryPrimitives.WriteInt32LittleEndian(f.AsSpan(3),f.Length);BinaryPrimitives.WriteUInt16LittleEndian(f.AsSpan(11),seq++);body.CopyTo(f,13);BinaryPrimitives.WriteUInt32LittleEndian(f.AsSpan(7),Wire.Checksum(f.AsSpan(11)));return f;}
    bool Key(byte[] f,byte cls,ushort op)=>f[0]==cls&&BitConverter.ToUInt16(f,1)==op;
    async Task<byte[]> Frame(NetworkStream wire){using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));return await Wire.ReadServerFrameAsync(wire,timeout.Token);}
    async Task<byte[][]> Barrier(NetworkStream wire,ushort op,byte[] body,int notices=1)
    {
        await wire.WriteAsync(Packet(op,body).Concat(Packet(469,[])).ToArray());var frames=new List<byte[]>();int seen=0;
        for(int i=0;i<500;i++){var f=await Frame(wire);frames.Add(f);if(Key(f,0,402)&&++seen==notices)break;}
        Need(seen==notices&&Key(frames[^1],0,402),"actual original barrier");return frames.Take(frames.Count-1).ToArray();
    }
    var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
    GameSession Current(int id)
    {
        Need(online.TryGetValue(id,out var actor)&&actor.Account==owner&&actor.Selected?.Id==id&&actor.Selected.AccountId==owner&&actor.Phase=="Town"&&actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&!actor.ChannelEntryAreaPending&&actor.SpecialRunKind==0&&actor.SpecialRunPartyId==0&&actor.DungeonId==0&&actor.ActiveDungeonRoute==null&&!actor.PlayerDead,"actual current ordinary owner Town no run");
        return actor!;
    }
    async Task<(TcpClient Client,byte[][] Selection,byte[][] Readiness)> Join(ushort slot,int id)
    {
        seq=0;byte[] loginBody=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac});
        using(var http=new TcpClient()){await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=http.GetStream();await wire.WriteAsync(Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {loginBody.Length}\r\nConnection: close\r\n\r\n"));await wire.WriteAsync(loginBody);using var response=new MemoryStream();await wire.CopyToAsync(response);Need(Encoding.ASCII.GetString(response.ToArray()).StartsWith("HTTP/1.1 200"),"actual source password auth");}
        var client=new TcpClient();await client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var stream=client.GetStream();Need(Key(await Frame(stream),1,1),"source greeting");
        await stream.WriteAsync(Packet(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray()).Concat(Packet(8,[])).ToArray());
        var roster=new List<byte[]>();for(int i=0;i<30;i++){var f=await Frame(stream);roster.Add(f);if(Key(f,0,1767))break;}
        Need(roster.Any(f=>Key(f,0,2))&&Key(roster[^1],0,1767),"actual source roster");
        var login=new List<byte>();var name=Encoding.ASCII.GetBytes(owner);Wire.PutU32(login,(uint)name.Length);login.AddRange(name);login.Add(0);Wire.PutU32(login,0);login.Add(0);Wire.PutU32(login,0);Wire.PutU32(login,512);login.AddRange(new byte[512+12+2]);
        await stream.WriteAsync(Packet(1,login.ToArray()));var accepted=await Frame(stream);Need(Key(accepted,1,1)&&accepted[16]==1,"source C1");
        var selection=await Barrier(stream,4,BitConverter.GetBytes(slot),2);Need(selection.Any(f=>Key(f,1,4)&&f[16]==1),"actual source C4");
        var readiness=await Barrier(stream,1715,new byte[16]);Current(id);return (client,selection,readiness);
    }
    async Task Exit(TcpClient client,int id)
    {
        var stream=client.GetStream();await stream.WriteAsync(Packet(3,[0]));
        for(int i=0;i<128;i++){var frame=await Frame(stream);if(Key(frame,1,3)){using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(15));Need(await stream.ReadAsync(new byte[1],timeout.Token)==0,"source socket closed");return;}}
        throw new InvalidDataException("Original clean exit not observed");
    }
    byte[] Expected()
    {
        var expected=new byte[178]; // original BuildDestinyStatus2055 default book, no awards
        for(int i=0;i<7;i++){BinaryPrimitives.WriteInt32LittleEndian(expected.AsSpan(0x11+8*i,4),i+1);BinaryPrimitives.WriteInt32LittleEndian(expected.AsSpan(0x4d+8*i,4),i+1);}
        expected[151]=1;return expected;
    }
    var expectedDefault=Expected();var observations=new List<object>();
    async Task Observe(string label,ushort slot,int id,bool visible,bool packet,JsonNode? assets=null,JsonNode? book=null)
    {
        stage=label;Need(game.Activities.VisibleEventIds().Contains(Event)==visible,"source activity visibility before select");
        var before=Snapshot();var entered=await Join(slot,id);
        using var client=entered.Client;
        // Both barriers are actual source command boundaries. Retain only
        // fixed opcode order metadata, never any unrelated packet bodies.
        var selectionProfiles=entered.Selection.Select((frame,index)=>(frame,index)).Where(x=>Key(x.frame,0,2055)).ToArray();
        var readyProfiles=entered.Readiness.Where(f=>Key(f,0,2055)).ToArray();
        var ackIndex=Array.FindIndex(entered.Selection,f=>Key(f,1,4)&&f[16]==1);
        Need(ackIndex>=0,"actual source C4 ACK order");
        Need(selectionProfiles.Length==(packet?1:0)&&readyProfiles.Length==0,"original default N2055 occurs exactly once in C4, never readiness");
        if(packet)Need(selectionProfiles[0].index>ackIndex,"original N2055 follows successful C4 ACK");
        var actual=entered.Selection.Concat(entered.Readiness).Where(f=>Key(f,0,2055)).ToArray();
        Need(packet?actual.Length>0:actual.Length==0,"actual source owner profile gated");
        byte[]? profile=null;
        if(packet)
        {
            foreach(var frame in actual)
            {
                Need(frame[15] is 0 or 1,"original profile frame encoding");
                var observed=frame[15]==1?Wire.ZlibDecompress(frame[16..]):frame[16..];
                Need(observed.Length==178&&observed.SequenceEqual(expectedDefault),"exact default original profile 178 bytes no rewards");
                profile=observed;
            }
        }
        Current(id);Need(store.AdventureMaterials(owner).Festival==default&&CharStore.GetCera(Row(id))==0,"no generated Destiny material or wallet");
        Need(OwnDestiny()==null,"default profile did not create persisted Destiny grant");
        await Exit(client,id);
        var after=Snapshot();
        if(assets!=null)Need(JsonNode.DeepEquals(assets,Assets()),"all own assets unchanged across controlled visibility");
        Need(JsonNode.DeepEquals(book,OwnDestiny()),"no persisted Destiny book change");
        observations.Add(new{Label=label,Role=id,Level=Row(id).Level,Visible=visible,ProfileCount=actual.Length,Profile=profile,
            SelectionProfileCount=selectionProfiles.Length,ReadinessProfileCount=readyProfiles.Length,SelectionAckIndex=ackIndex,
            SelectionProfileIndices=selectionProfiles.Select(x=>x.index).ToArray(),
            SelectionOrder=entered.Selection.Select(f=>new{Class=f[0],Opcode=BitConverter.ToUInt16(f,1)}).ToArray(),
            ReadinessOrder=entered.Readiness.Select(f=>new{Class=f[0],Opcode=BitConverter.ToUInt16(f,1)}).ToArray(),
            Before=before,After=after});
    }
    var original=game.Activities.Read();
    try
    {
        Need(!original.MasterEnabled&&!game.Activities.VisibleEventIds().Contains(Event),"original closed default control");
        await Observe("closed-high",0,high.Id,false,false);
        await Observe("closed-low",1,low.Id,false,false);
        var assets=Assets();var book=OwnDestiny();Need(book==null,"original default no persisted book");
        stage="private-visible";
        Need(original.Events.Any(e=>e.Id==Event),"original configured event exists");
        var configured=game.Activities.Update(original.Revision,true,original.Events.Select(e=>e with{Enabled=e.Id==Event}).ToArray());
        Need(configured.Revision==original.Revision+1&&configured.MasterEnabled&&configured.Events.Count(e=>e.Enabled)==1&&configured.Events.Single(e=>e.Enabled).Id==Event&&game.Activities.VisibleEventIds().Contains(Event),"explicit isolated original source visibility only");
        await Observe("visible-high",0,high.Id,true,true,assets,book);
        await Observe("visible-low",1,low.Id,true,false,assets,book);
        await Observe("visible-high-reselect",0,high.Id,true,true,assets,book);
        stage="private-close";
        var opened=game.Activities.Read();
        var restored=game.Activities.Update(opened.Revision,original.MasterEnabled,original.Events);
        Need(!restored.MasterEnabled&&!game.Activities.VisibleEventIds().Contains(Event),"original explicit private activity closed");
        await Observe("closed-again",0,high.Id,false,false,assets,book);
        Need(observations.Count==6&&OwnDestiny()==null&&store.AdventureMaterials(owner).Festival==default,"actual default only no grant");
        using var file=new FileStream(output,FileMode.CreateNew,FileAccess.Write,FileShare.None);
        JsonSerializer.Serialize(file,new{SourceCommit=Pin,RustCommit=rust,Owner=owner,Scope="original-private-destiny-default-profile-read",ControlledLevelOnly=true,ExplicitDisposableVisibility=true,NoGrant=true,NoRun=true,Initial=initialPhysical,Observations=observations,Final=Snapshot(),Complete=true});
        Console.WriteLine("CSHARP_FD72_DESTINY_DEFAULT_PASS source_tcp=1 default178=2 closed=3 low=1 reselect=1 no_book_write=1 no_grant=1 no_run=1");
        Console.WriteLine("CSHARP_FD72_DESTINY_STAGE_PASS c4_after_ack=2 readiness=0 default178=2");
    }
    finally
    {
        var now=game.Activities.Read();if(now.MasterEnabled||game.Activities.VisibleEventIds().Contains(Event))game.Activities.Update(now.Revision,false,original.Events);
        auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;
    }
}
catch(Exception failure)
{
    Console.Error.WriteLine("Source F219 stage: "+stage);Console.Error.WriteLine("Source exception type: "+failure.GetBaseException().GetType().Name);
    if(args.Length==1)File.WriteAllText(Path.Combine(Path.GetDirectoryName(Path.GetFullPath(args[0]))!,"source-exception.log"),failure.ToString());
    Environment.ExitCode=1;
}
