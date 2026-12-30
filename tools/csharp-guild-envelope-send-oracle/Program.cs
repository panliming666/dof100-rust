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

// Original fixed fd72 own ordinary guild envelope send only. The starting
// ordinary role/wallet is a controlled eligible fixture, not an earned Cera
// acquisition claim. Actual current-owner C64 and C1297 use real source TCP.
// No recipient claim, reward, or production permission/entry is added.
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
const int Product=103941,Item=490003266,Price=5000,Shares=5,Total=4000;
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
string stage="preflight";
void Need(bool ok,string label){if(!ok){Console.Error.WriteLine("Source F079 check: "+label);throw new InvalidDataException("Original first envelope: "+label);}}
try
{
    Need(args.Length==1&&Environment.Version.Major==10&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"fixed original source");
    string rust=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
    string owner=Environment.GetEnvironmentVariable("F079_OWNER")??"",password=Environment.GetEnvironmentVariable("F079_PASSWORD")??"",mac=Environment.GetEnvironmentVariable("F079_MAC")??"";
    Need(Regex.IsMatch(rust,"^[a-f0-9]{40}$")&&Regex.IsMatch(owner,"^f079_[a-f0-9]{12}$")&&Regex.IsMatch(password,"^[a-f0-9]{48}$")&&Regex.IsMatch(mac,"^[a-f0-9]{12}$"),"disposable identity");
    var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??"";
    var options=new MySqlConnectionStringBuilder(connection);
    Need(options.Server=="127.0.0.1"&&options.Port==33360&&Regex.IsMatch(options.UserID,"^cn100_f079_[a-f0-9]{12}$")&&Regex.IsMatch(options.Database,"^dnf100_f079_envelope_source_[0-9]{23}$"),"dedicated private schema");
    string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
    Need(Path.GetFileName(output)=="source.json"&&!File.Exists(output),"exclusive private receipt");
    Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
    var config=new AppConfig();CharStore.InitializeMySql(config);
    var log=new FileLog(Path.Combine(dir,"source-log"));var store=new CharStore(config,log,Path.Combine(dir,"source-world"));
    Need(store.Counts()==(0,0),"empty isolated schema");
    Need(CashShopCatalog.TryGet((uint)Product,out var offer)&&offer is {Item:Item,Count:1,Cera:Price},"exact original catalog row");
    Need(store.CreateAccount(owner,password),"actual original account");
    var created=store.CreateCharacter(owner,"EnvelopeOwner",0,0,0)??throw new InvalidDataException("Original role creation");
    var initial=JsonNode.Parse(created.StateJson)!.AsObject();
    initial["tutorial_finished"]=true;initial["accepted_quests"]=new JsonArray();initial["completed_quests"]=new JsonArray();
    initial["gold"]=500000;initial["level"]=20;initial["exp"]=CharStore.TotalExpForLevel(20);
    initial["cera"]=Price;
    var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
    var staged=(CharRow?)commit.Invoke(store,[created,initial.ToJsonString(),20])??throw new InvalidDataException("Controlled eligible prior wallet");
    Need(CharStore.GetCera(staged)==Price&&CharStore.GetInventory(staged).All(i=>i.ItemId!=Item),"known existing wallet no preheld envelope");
    int id=created.Id;
    using var sql=new MySqlConnection(connection);sql.Open();
    string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
    JsonElement[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var result=new List<JsonElement>();while(r.Read())result.Add(JsonSerializer.Deserialize<JsonElement>(r.GetString(0)));return result.ToArray();}
    JsonNode Snapshot()=>JsonSerializer.SerializeToNode(new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id"),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id"),Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),Globals=JsonSerializer.Deserialize<JsonElement>(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1")),Documents=Rows("SELECT JSON_OBJECT('Key',document_key,'Revision',revision,'Payload',CAST(payload AS JSON)) FROM cn100_documents ORDER BY document_key")})!;
    long Revision(JsonNode snap)=>snap["Revision"]!.GetValue<long>();
    CharRow Row()=>store.FindCharacter(id)??throw new InvalidDataException("Missing current source role");
    long Held()=>CharStore.GetInventory(Row()).Where(r=>r.ItemId==Item).Sum(r=>r.Count);
    GuildView View()=>store.GuildFor(Row(),DateTimeOffset.UtcNow)??throw new InvalidDataException("Missing actual source guild");
    var beforeAuth=Snapshot();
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
    GameSession Owner()
    {
        Need(online.TryGetValue(id,out var actor)&&actor.Account==owner&&actor.Selected?.Id==id&&actor.Selected.AccountId==owner&&actor.Phase=="Town"&&actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&!actor.ChannelEntryAreaPending&&actor.SpecialRunKind==0&&actor.SpecialRunPartyId==0,"current ordinary owner");
        return actor!;
    }
    async Task<TcpClient> Join()
    {
        seq=0;
        byte[] loginBody=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac});
        using(var http=new TcpClient()){await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=http.GetStream();await wire.WriteAsync(Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {loginBody.Length}\r\nConnection: close\r\n\r\n"));await wire.WriteAsync(loginBody);using var response=new MemoryStream();await wire.CopyToAsync(response);Need(Encoding.ASCII.GetString(response.ToArray()).StartsWith("HTTP/1.1 200"),"actual source authentication");}
        var client=new TcpClient();await client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var stream=client.GetStream();Need(Key(await Frame(stream),1,1),"source greeting");
        await stream.WriteAsync(Packet(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray()).Concat(Packet(8,[])).ToArray());
        var roster=new List<byte[]>();for(int i=0;i<30;i++){var f=await Frame(stream);roster.Add(f);if(Key(f,0,1767))break;}
        Need(roster.Any(f=>Key(f,0,2))&&Key(roster[^1],0,1767),"actual source roster");
        var login=new List<byte>();var name=Encoding.ASCII.GetBytes(owner);Wire.PutU32(login,(uint)name.Length);login.AddRange(name);login.Add(0);Wire.PutU32(login,0);login.Add(0);Wire.PutU32(login,0);Wire.PutU32(login,512);login.AddRange(new byte[512+12+2]);
        await stream.WriteAsync(Packet(1,login.ToArray()));var accepted=await Frame(stream);Need(Key(accepted,1,1)&&accepted[16]==1,"source C1");
        var selection=await Barrier(stream,4,[0,0],2);Need(selection.Any(f=>Key(f,1,4)&&f[16]==1)&&selection.Any(f=>Key(f,0,707))&&selection.Any(f=>Key(f,0,1763)),"actual source C4");
        await Barrier(stream,1715,new byte[16]);Owner();return client;
    }
    async Task Exit(TcpClient client)
    {
        var stream=client.GetStream();await stream.WriteAsync(Packet(3,[0]));Need(Key(await Frame(stream),1,3),"source clean exit");
        using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(15));Need(await stream.ReadAsync(new byte[1],timeout.Token)==0,"actual source closed socket");
    }
    byte[] Text(string text){var raw=Encoding.GetEncoding(54936).GetBytes(text);return [3,0,0,0,0,0,0,..BitConverter.GetBytes(raw.Length),..raw];}
    byte[] Cash(){byte[] body=new byte[19];body[2]=1;BitConverter.GetBytes((uint)Product).CopyTo(body,7);var cart=NativeCashCart.Read(body);Need(cart is {Currency:0,Gift:0,PcRoom:0}&&cart.Lines.Length==1&&cart.Lines[0].Product==Product&&cart.Lines[0].Plain,"ordinary single plain C64");return body;}
    byte[] Give(byte shares){byte[] body=new byte[18];BitConverter.GetBytes((uint)Item).CopyTo(body,13);body[17]=shares;return body;}
    var cases=new List<object>();
    void Sql(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
    async Task<byte[][]> Command(TcpClient client,string label,ushort op,byte[] body,int writes,bool fault=false)
    {
        stage=label;Owner();var before=Snapshot();var at=DateTimeOffset.UtcNow;
        if(fault)Sql("CREATE TRIGGER f079_envelope_fault AFTER UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated source paid envelope rollback'");
        byte[][] frames;
        try{frames=await Barrier(client.GetStream(),op,body);}
        finally{if(fault)Sql("DROP TRIGGER f079_envelope_fault");}
        Owner();var after=Snapshot();
        Need(Revision(after)-Revision(before)==writes,label+" exact world writes");
        foreach(string field in new[]{"Accounts","Documents"})Need(JsonNode.DeepEquals(before[field],after[field]),label+" unrelated tables");
        if(writes==0)Need(JsonNode.DeepEquals(before,after),label+" no state mutation");
        else
        {
            var b=before["Globals"]!.DeepClone().AsObject();var a=after["Globals"]!.DeepClone().AsObject();b.Remove("Guilds");a.Remove("Guilds");
            if(label=="buy")
            {
                // Original CommitMySqlWorld/StageAccountCera atomically
                // projects the same real paid debit to the account wallet.
                var expectedWallet=b["AccountCera"]!.DeepClone().AsObject();
                Need(expectedWallet[owner]!.GetValue<int>()==Price&&a["AccountCera"]![owner]!.GetValue<int>()==0,"exact own account Cera debit");
                expectedWallet[owner]=0;
                Need(JsonNode.DeepEquals(expectedWallet,a["AccountCera"]),"other account wallets unchanged");
                b.Remove("AccountCera");a.Remove("AccountCera");
            }
            Need(JsonNode.DeepEquals(b,a),label+" unrelated globals");
            var br=before["Characters"]!.AsArray().Single()!.DeepClone().AsObject();var ar=after["Characters"]!.AsArray().Single()!.DeepClone().AsObject();
            var bs=JsonNode.Parse(br["StateJson"]!.GetValue<string>())!.AsObject();var az=JsonNode.Parse(ar["StateJson"]!.GetValue<string>())!.AsObject();
            br.Remove("StateJson");ar.Remove("StateJson");Need(JsonNode.DeepEquals(br,ar),label+" unchanged actor identity");
            if(label is "buy" or "send")
            {
                var oldBag=bs["inventory"]!.AsArray().Where(i=>i![1]!.GetValue<long>()!=Item).Select(i=>i!.DeepClone()).ToArray();
                var newBag=az["inventory"]!.AsArray().Where(i=>i![1]!.GetValue<long>()!=Item).Select(i=>i!.DeepClone()).ToArray();
                Need(JsonNode.DeepEquals(JsonSerializer.SerializeToNode(oldBag),JsonSerializer.SerializeToNode(newBag)),label+" unrelated held items");
                bs.Remove("inventory");az.Remove("inventory");
                if(label=="buy"){Need(JsonNode.DeepEquals(before["Globals"]!["Guilds"],after["Globals"]!["Guilds"]),"actual legacy plain C64 no envelope-spend ledger mutation");bs.Remove("cera");az.Remove("cera");}
                else
                {
                    var oldBook=before["Globals"]!["Guilds"]!.DeepClone();var newBook=after["Globals"]!["Guilds"]!.DeepClone();
                    foreach(var book in new[]{oldBook,newBook})
                    {
                        var extension=book["Groups"]![View().Group.Id.ToString()]!["Extension"]!.AsObject();
                        foreach(string key in new[]{"Revision","NextEnvelope","Envelopes","Receipts"})extension.Remove(key);
                    }
                    Need(JsonNode.DeepEquals(oldBook,newBook),"send changed only genuine envelope/receipt metadata");
                }
            }
            if(label=="create"){bs.Remove("gold");az.Remove("gold");}
            Need(JsonNode.DeepEquals(bs,az),label+" unrelated physical role state");
        }
        cases.Add(new{Label=label,Opcode=op,Body=body,At=at.ToUnixTimeSeconds(),Fault=fault,Before=before,After=after,Frames=frames});
        return frames;
    }
    uint envelopeId=0;
    try
    {
        Need(!game.Activities.Read().MasterEnabled,"ordinary source activities off");
        stage="actual-owner";
        using(var founder=await Join())
        {
            Need(store.GuildFor(Row(),DateTimeOffset.UtcNow)==null&&CharStore.GetGold(Row())==500000&&CharStore.GetCera(Row())==Price&&Held()==0,"actual selected eligible prior");
            await Command(founder,"create-quote",17,Text("创建公会 EnvelopeGuild"),0);
            await Task.Delay(2000);
            await Command(founder,"create",17,Text("确认建会 EnvelopeGuild"),1);
            Need(View().Group.Leader==id&&View().Members.Length==1&&CharStore.GetGold(Row())==200000&&CharStore.GetCera(Row())==Price,"actual paid ordinary founder");
            await Exit(founder);
        }
        using(var current=await Join())
        {
            var initialView=View();Need(initialView.Group.Leader==id&&initialView.Members.Length==1&&initialView.Group.Extension.Envelopes.Count==0&&initialView.Group.Extension.NextEnvelope==1&&Held()==0&&CharStore.GetCera(Row())==Price&&store.GuildEnvelopeSpent(owner)==0,"actual fresh own guild after reselect");
            var missing=await Command(current,"unheld-send",1297,Give(Shares),0);Need(missing.Single(f=>Key(f,1,1297))[16]==0,"original unheld rejected");
            var rollback=await Command(current,"buy-rollback",64,Cash(),0,true);Need(rollback.Single(f=>Key(f,1,64))[16]==0&&Held()==0&&CharStore.GetCera(Row())==Price,"actual source C64 rollback");
            var buy=await Command(current,"buy",64,Cash(),1);
            var held=CharStore.GetInventory(Row()).Single(r=>r.ItemId==Item);
            Need(held.Count==1&&Held()==1&&CharStore.GetCera(Row())==0&&CharStore.GetGold(Row())==200000&&store.GuildEnvelopeSpent(owner)==0&&View().Group.Extension.Envelopes.Count==0,"actual legacy paid item and observed unchanged spent ledger");
            Need(buy.Length>=3&&Key(buy[0],1,64)&&buy[0].AsSpan(16).SequenceEqual(GameServer.CartLine((uint)Product,0,1))&&buy.Any(f=>Key(f,0,916))&&buy.Any(f=>Key(f,0,53)&&f.AsSpan(16).SequenceEqual(Packets.CeraWallet53(0))),"actual original C64 ACK/item/wallet");
            var depleted=await Command(current,"buy-depleted",64,Cash(),0);Need(depleted.Single(f=>Key(f,1,64))[16]==0&&Held()==1&&CharStore.GetCera(Row())==0,"no repeated unpaid acquisition");
            var bad=await Command(current,"invalid-shares",1297,Give(4),0);Need(bad.Single(f=>Key(f,1,1297))[16]==0&&Held()==1,"no invalid envelope send");
            var failed=await Command(current,"send-rollback",1297,Give(Shares),0,true);Need(failed.Single(f=>Key(f,1,1297))[16]==0&&Held()==1&&View().Group.Extension.Envelopes.Count==0,"actual send rollback");
            var originalExt=View().Group.Extension;var beforeSend=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            var sent=await Command(current,"send",1297,Give(Shares),1);
            var afterSend=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var afterView=View();var e=afterView.Group.Extension.Envelopes.Single();envelopeId=e.Id;
            Need(e.Id==1&&e.Item==Item&&e.Sender==Row().Name&&e.Shares==Shares&&e.Total==Total&&e.Ends>=beforeSend+86400&&e.Ends<=afterSend+86400&&e.Takes.Length==0&&afterView.Group.Extension.NextEnvelope==2&&afterView.Group.Extension.Revision==originalExt.Revision+1,"exact original held envelope ledger");
            Need(afterView.Group.Extension.Receipts.Count==originalExt.Receipts.Count+1&&afterView.Group.Extension.Receipts.Values.Any(r=>r.Input==Convert.ToHexString(Give(Shares))&&r.Value==1),"actual source receipt not reused");
            Need(Held()==0&&CharStore.GetCera(Row())==0&&CharStore.GetGold(Row())==200000&&store.GuildEnvelopeSpent(owner)==0&&store.GuildTakenToday(owner)==0,"no recipient reward or double charge");
            Need(Key(sent[0],1,1297)&&sent[0].AsSpan(16).SequenceEqual(GuildExtensionPackets.EnvelopeResult((uint)Item,envelopeId)),"exact original source envelope ACK");
            var repeated=await Command(current,"send-repeat",1297,Give(Shares),0);Need(repeated.Single(f=>Key(f,1,1297))[16]==0&&View().Group.Extension.Envelopes.Count==1&&Held()==0,"source fresh repeat no extra envelope");
            await Exit(current);
        }
        using(var fresh=await Join())
        {
            Need(View().Group.Extension.Envelopes.Count==1&&View().Group.Extension.Envelopes[0].Id==envelopeId&&View().Group.Extension.Envelopes[0].Takes.Length==0&&Held()==0&&CharStore.GetCera(Row())==0,"actual reselect retained exact source envelope");
            var list=await Command(fresh,"fresh-list",1294,[],0);Need(list.Single(f=>Key(f,1,1294)).AsSpan(16).SequenceEqual(GuildExtensionPackets.Envelopes(View(),DateTimeOffset.UtcNow.ToUnixTimeSeconds(),0,0)),"actual current own envelope list");
            var historyBody=new byte[17];BitConverter.GetBytes(envelopeId).CopyTo(historyBody,13);
            var history=await Command(fresh,"fresh-history",1296,historyBody,0);Need(history.Single(f=>Key(f,1,1296)).AsSpan(16).SequenceEqual(GuildExtensionPackets.EnvelopeHistory(View().Group.Extension.Envelopes.Single())),"actual current own envelope history");
            var replay=await Command(fresh,"fresh-repeat",1297,Give(Shares),0);Need(replay.Single(f=>Key(f,1,1297))[16]==0,"actual fresh no repeated send");
            await Exit(fresh);
        }
        Need(cases.Count==13&&cases.Count(c=>JsonSerializer.SerializeToNode(c)!["Fault"]!.GetValue<bool>())==2&&envelopeId==1&&Held()==0&&CharStore.GetCera(Row())==0&&View().Group.Extension.Envelopes.Single().Takes.Length==0,"exact paid own source send only");
        using var outputFile=new FileStream(output,FileMode.CreateNew,FileAccess.Write,FileShare.None);
        JsonSerializer.Serialize(outputFile,new{Schema=1,SourceCommit=Pin,RustCommit=rust,Scope="original-plain-paid-own-envelope-send-only",ActualSourceTcp=true,LegacyPlainNoSpentLedger=true,ControlledPriorWallet=Price,Owner=owner,BeforeAuth=beforeAuth,Product,Item,Price,Shares,Total,Cases=cases,Final=Snapshot(),Complete=true});
        Console.WriteLine("CSHARP_FD72_GUILD_ENVELOPE_SEND_PASS paid=5000 held-debit=1 shares=5 locked=4000 writes=3 rollback=2 recipient-claim=false legacy-spent=0");
    }
    finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
}
catch(Exception failure)
{
    Console.Error.WriteLine("Source F079 stage: "+stage);Console.Error.WriteLine("Source exception type: "+failure.GetBaseException().GetType().Name);
    if(args.Length==1)File.WriteAllText(Path.Combine(Path.GetDirectoryName(Path.GetFullPath(args[0]))!,"source-exception.log"),failure.ToString());
    Environment.ExitCode=1;
}
