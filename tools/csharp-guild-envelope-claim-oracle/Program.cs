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

// Original fixed fd72 ordinary paid envelope and one legitimate guild recipient. The starting
// ordinary role/wallet is a controlled eligible fixture, not an earned Cera
// acquisition claim. Actual current-owner C64 and C1297 use real source TCP.
// Two generated local actors only; no preheld envelope, seeded membership or recipient wallet.
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
const int Product=103941,Item=490003266,Price=5000,Shares=5,Total=4000;
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
string stage="preflight";
void Need(bool ok,string label){if(!ok){Console.Error.WriteLine("Source F080 check: "+label);throw new InvalidDataException("Original first envelope: "+label);}}
try
{
    Need(args.Length==1&&Environment.Version.Major==10&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"fixed original source");
    string rust=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
    string owner=Environment.GetEnvironmentVariable("F080_OWNER")??"",password=Environment.GetEnvironmentVariable("F080_PASSWORD")??"",mac=Environment.GetEnvironmentVariable("F080_MAC")??"";
    Need(Regex.IsMatch(rust,"^[a-f0-9]{40}$")&&Regex.IsMatch(owner,"^f080_[a-f0-9]{12}$")&&Regex.IsMatch(password,"^[a-f0-9]{48}$")&&Regex.IsMatch(mac,"^[a-f0-9]{12}$"),"disposable identity");
    string recipient=Environment.GetEnvironmentVariable("F080_RECIPIENT")??"",recipientPassword=Environment.GetEnvironmentVariable("F080_RECIPIENT_PASSWORD")??"",recipientMac=Environment.GetEnvironmentVariable("F080_RECIPIENT_MAC")??"";
    Need(Regex.IsMatch(recipient,"^f080_[a-f0-9]{12}$")&&recipient!=owner&&Regex.IsMatch(recipientPassword,"^[a-f0-9]{48}$")&&recipientPassword!=password&&Regex.IsMatch(recipientMac,"^[a-f0-9]{12}$")&&recipientMac!=mac,"distinct generated recipient");
    var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??"";
    var options=new MySqlConnectionStringBuilder(connection);
    Need(options.Server=="127.0.0.1"&&options.Port==33360&&Regex.IsMatch(options.UserID,"^cn100_f080_[a-f0-9]{12}$")&&Regex.IsMatch(options.Database,"^dnf100_f080_envelope_source_[0-9]{23}$"),"dedicated private schema");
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
    Need(store.CreateAccount(recipient,recipientPassword),"actual second original account");
    byte grow=CharStore.NormalizeCareer(2,1);
    Need(grow==1&&SkillBranches.HasBranch(2,grow),"normal original second role branch");
    var receiver=store.CreateCharacter(recipient,"EnvelopeMember",2,0,grow)??throw new InvalidDataException("Original recipient creation");
    int recipientId=receiver.Id;
    Need(receiver.AccountId==recipient&&receiver.Level==1&&CharStore.GetCera(receiver)==0&&CharStore.GetInventory(receiver).All(i=>i.ItemId!=Item),"natural newborn recipient no coin or envelope");
    using var sql=new MySqlConnection(connection);sql.Open();
    string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
    JsonElement[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var result=new List<JsonElement>();while(r.Read())result.Add(JsonSerializer.Deserialize<JsonElement>(r.GetString(0)));return result.ToArray();}
    JsonNode Snapshot()=>JsonSerializer.SerializeToNode(new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id"),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id"),Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),Globals=JsonSerializer.Deserialize<JsonElement>(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1")),Documents=Rows("SELECT JSON_OBJECT('Key',document_key,'Revision',revision,'Payload',CAST(payload AS JSON)) FROM cn100_documents ORDER BY document_key")})!;
    long Revision(JsonNode snap)=>snap["Revision"]!.GetValue<long>();
    CharRow Row(bool other=false)=>store.FindCharacter(other?recipientId:id)??throw new InvalidDataException("Missing current source role");
    long Held()=>CharStore.GetInventory(Row()).Where(r=>r.ItemId==Item).Sum(r=>r.Count);
    GuildView View(bool other=false)=>store.GuildFor(Row(other),DateTimeOffset.UtcNow)??throw new InvalidDataException("Missing actual source guild");
    var beforeAuth=Snapshot();
    AuthPending pending=new();var auth=new AuthHttpHost(store,log,pending);using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
    var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();var game=new GameServer(config,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
    var sequences=new Dictionary<NetworkStream,ushort>();
    byte[] Packet(NetworkStream stream,ushort op,byte[] body){var f=new byte[13+body.Length];f[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(f.AsSpan(1),op);BinaryPrimitives.WriteInt32LittleEndian(f.AsSpan(3),f.Length);ushort seq=sequences.GetValueOrDefault(stream);sequences[stream]=unchecked((ushort)(seq+1));BinaryPrimitives.WriteUInt16LittleEndian(f.AsSpan(11),seq);body.CopyTo(f,13);BinaryPrimitives.WriteUInt32LittleEndian(f.AsSpan(7),Wire.Checksum(f.AsSpan(11)));return f;}
    bool Key(byte[] f,byte cls,ushort op)=>f[0]==cls&&BitConverter.ToUInt16(f,1)==op;
    async Task<byte[]> Frame(NetworkStream wire){using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));return await Wire.ReadServerFrameAsync(wire,timeout.Token);}
    async Task<byte[][]> Barrier(NetworkStream wire,ushort op,byte[] body,int notices=1)
    {
        await wire.WriteAsync(Packet(wire,op,body).Concat(Packet(wire,469,[])).ToArray());var frames=new List<byte[]>();int seen=0;
        for(int i=0;i<500;i++){var f=await Frame(wire);frames.Add(f);if(Key(f,0,402)&&++seen==notices)break;}
        Need(seen==notices&&Key(frames[^1],0,402),"actual original barrier");return frames.Take(frames.Count-1).ToArray();
    }
    var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
    GameSession Owner(bool other=false)
    {
        int who=other?recipientId:id;string account=other?recipient:owner;
        Need(online.TryGetValue(who,out var actor)&&actor.Account==account&&actor.Selected?.Id==who&&actor.Selected.AccountId==account&&actor.Phase=="Town"&&actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&!actor.ChannelEntryAreaPending&&actor.SpecialRunKind==0&&actor.SpecialRunPartyId==0,"current ordinary owner");
        return actor!;
    }
    async Task<TcpClient> Join(bool other=false)
    {
        string account=other?recipient:owner,secret=other?recipientPassword:password,device=other?recipientMac:mac;
        byte[] loginBody=JsonSerializer.SerializeToUtf8Bytes(new{account,password=secret,mac=device});
        using(var http=new TcpClient()){await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=http.GetStream();await wire.WriteAsync(Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {loginBody.Length}\r\nConnection: close\r\n\r\n"));await wire.WriteAsync(loginBody);using var response=new MemoryStream();await wire.CopyToAsync(response);Need(Encoding.ASCII.GetString(response.ToArray()).StartsWith("HTTP/1.1 200"),"actual source authentication");}
        var client=new TcpClient();await client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var stream=client.GetStream();Need(Key(await Frame(stream),1,1),"source greeting");
        await stream.WriteAsync(Packet(stream,585,new byte[8].Concat(Encoding.ASCII.GetBytes(device)).ToArray()).Concat(Packet(stream,8,[])).ToArray());
        var roster=new List<byte[]>();for(int i=0;i<30;i++){var f=await Frame(stream);roster.Add(f);if(Key(f,0,1767))break;}
        Need(roster.Any(f=>Key(f,0,2))&&Key(roster[^1],0,1767),"actual source roster");
        var login=new List<byte>();var name=Encoding.ASCII.GetBytes(account);Wire.PutU32(login,(uint)name.Length);login.AddRange(name);login.Add(0);Wire.PutU32(login,0);login.Add(0);Wire.PutU32(login,0);Wire.PutU32(login,512);login.AddRange(new byte[512+12+2]);
        await stream.WriteAsync(Packet(stream,1,login.ToArray()));var accepted=await Frame(stream);Need(Key(accepted,1,1)&&accepted[16]==1,"source C1");
        var selection=await Barrier(stream,4,[0,0],2);Need(selection.Any(f=>Key(f,1,4)&&f[16]==1)&&selection.Any(f=>Key(f,0,707))&&selection.Any(f=>Key(f,0,1763)),"actual source C4");
        await Barrier(stream,1715,new byte[16]);Owner(other);return client;
    }
    async Task Exit(TcpClient client)
    {
        var stream=client.GetStream();await stream.WriteAsync(Packet(stream,3,[0]));
        var reply=await Until(stream,1,3);Need(reply[16]==1,"source clean exit");
        using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(15));Need(await stream.ReadAsync(new byte[1],timeout.Token)==0,"actual source closed socket");
    }
    byte[] Text(string text){var raw=Encoding.GetEncoding(54936).GetBytes(text);return [3,0,0,0,0,0,0,..BitConverter.GetBytes(raw.Length),..raw];}
    byte[] Cash(){byte[] body=new byte[19];body[2]=1;BitConverter.GetBytes((uint)Product).CopyTo(body,7);var cart=NativeCashCart.Read(body);Need(cart is {Currency:0,Gift:0,PcRoom:0}&&cart.Lines.Length==1&&cart.Lines[0].Product==Product&&cart.Lines[0].Plain,"ordinary single plain C64");return body;}
    byte[] Give(byte shares){byte[] body=new byte[18];BitConverter.GetBytes((uint)Item).CopyTo(body,13);body[17]=shares;return body;}
    byte[] Claim(uint envelope){byte[] body=new byte[17];BitConverter.GetBytes(envelope).CopyTo(body,13);return body;}
    async Task<byte[]> Until(NetworkStream wire,byte cls,ushort op)
    {
        for(int i=0;i<500;i++){var frame=await Frame(wire);if(Key(frame,cls,op))return frame;}
        throw new InvalidDataException("Expected original frame not observed");
    }
    var cases=new List<object>();
    void Sql(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
    JsonObject Actor(JsonNode snap,int actor)=>snap["Characters"]!.AsArray().Single(x=>x!["Id"]!.GetValue<int>()==actor)!.DeepClone().AsObject();
    JsonObject State(JsonObject actor)=>JsonNode.Parse(actor["StateJson"]!.GetValue<string>())!.AsObject();
    JsonObject Globals(JsonNode snap)=>snap["Globals"]!.DeepClone().AsObject();
    void SameActorExcept(JsonNode before,JsonNode after,int actor,params string[] keys)
    {
        var old=Actor(before,actor);var next=Actor(after,actor);var a=State(old);var b=State(next);
        old.Remove("StateJson");next.Remove("StateJson");Need(JsonNode.DeepEquals(old,next),"unchanged physical role identity");
        foreach(string key in keys){a.Remove(key);b.Remove(key);}
        Need(JsonNode.DeepEquals(a,b),"no unrelated role state mutation");
    }
    void OtherRows(JsonNode before,JsonNode after,int actor)
    {
        Need(JsonNode.DeepEquals(before["Accounts"],after["Accounts"])&&JsonNode.DeepEquals(before["Documents"],after["Documents"]),"unrelated physical tables unchanged");
        Need(before["Characters"]!.AsArray().Count==2&&after["Characters"]!.AsArray().Count==2,"exact two generated roles");
        Need(JsonNode.DeepEquals(Actor(before,actor==id?recipientId:id),Actor(after,actor==id?recipientId:id)),"other generated role unchanged");
    }
    byte[] Ack(byte[][] frames,ushort op)=>frames.Single(f=>Key(f,1,op));
    void No(byte[][] frames,ushort op)=>Need(Ack(frames,op)[16]==0,"original rejected request");
    async Task<byte[][]> Command(TcpClient client,bool other,string label,ushort op,byte[] body,int writes,bool fault=false)
    {
        stage=label;Owner(other);var before=Snapshot();var at=DateTimeOffset.UtcNow;
        if(fault)Sql("CREATE TRIGGER f080_claim_fault AFTER UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated source envelope claim rollback'");
        byte[][] frames;
        try{frames=await Barrier(client.GetStream(),op,body);}
        finally{if(fault)Sql("DROP TRIGGER f080_claim_fault");}
        Owner(other);var after=Snapshot();
        Need(Revision(after)-Revision(before)==writes,label+" exact write count");
        if(writes==0)Need(JsonNode.DeepEquals(before,after),label+" no write");
        cases.Add(new{Label=label,Opcode=op,Actor=other?recipientId:id,Body=body,At=at.ToUnixTimeSeconds(),EndedAt=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Fault=fault,Before=before,After=after,Frames=frames});
        return frames;
    }
    void WalletOnly(JsonNode before,JsonNode after,string actor,int previous,int next)
    {
        var a=Globals(before);var b=Globals(after);
        var oldWallet=a["AccountCera"]?.DeepClone().AsObject()??new JsonObject();
        Need((oldWallet[actor]?.GetValue<int>()??0)==previous,"actual previous own Cera");
        oldWallet[actor]=next;
        Need(JsonNode.DeepEquals(oldWallet,b["AccountCera"]),"exact own account wallet and all other wallets");
        a.Remove("AccountCera");b.Remove("AccountCera");a.Remove("Guilds");b.Remove("Guilds");
        Need(JsonNode.DeepEquals(a,b),"unrelated global physical fields unchanged");
    }
    void BagOnly(JsonNode before,JsonNode after)
    {
        var old=State(Actor(before,id))["inventory"]!.AsArray().Where(i=>i![1]!.GetValue<long>()!=Item).Select(i=>i!.DeepClone()).ToArray();
        var next=State(Actor(after,id))["inventory"]!.AsArray().Where(i=>i![1]!.GetValue<long>()!=Item).Select(i=>i!.DeepClone()).ToArray();
        Need(JsonNode.DeepEquals(JsonSerializer.SerializeToNode(old),JsonSerializer.SerializeToNode(next)),"other owned bag items unchanged");
    }
    int amount=0;uint envelopeId=0;byte[] inviteNotice=[],inviteResult=[];
    try
    {
        Need(!game.Activities.Read().MasterEnabled,"ordinary source activities off");
        stage="actual-founder";
        using(var founder=await Join())
        {
            Need(store.GuildFor(Row(),DateTimeOffset.UtcNow)==null&&CharStore.GetGold(Row())==500000&&CharStore.GetCera(Row())==Price&&Held()==0,"actual selected original controlled prior wallet");
            await Command(founder,false,"create-quote",17,Text("创建公会 EnvelopeGuild"),0);
            await Task.Delay(2000);
            var before=Snapshot();await Command(founder,false,"create",17,Text("确认建会 EnvelopeGuild"),1);
            OtherRows(before,Snapshot(),id);SameActorExcept(before,Snapshot(),id,"gold");
            Need(View().Group.Leader==id&&View().Members.Length==1&&CharStore.GetGold(Row())==200000&&CharStore.GetCera(Row())==Price,"actual paid ordinary founder");
            await Exit(founder);
        }
        stage="actual-two-owners";
        using(var sender=await Join())
        using(var member=await Join(true))
        {
            var sourceOwner=Owner();var sourceRecipient=Owner(true);
            Need(online.Count==2&&sourceOwner.GamePort==sourceRecipient.GamePort&&sourceOwner.PartyId==0&&sourceRecipient.PartyId==0,"two current ordinary owners same local channel");
            Need(View().Group.Leader==id&&View().Members.Length==1&&GuildExtensionRules.Can(View().Group,id,GuildExtensionRules.Invite)&&store.GuildFor(Row(true),DateTimeOffset.UtcNow)==null&&CharStore.GetCera(Row(true))==0,"actual source invitation eligibility");
            No(await Command(member,true,"unguilded-reject",1298,Claim(1),0),1298);
            // Use the current normal channel observed by the original source; not an injected invitation.
            var regionMethod=typeof(GameServer).GetMethod("ChannelOp1For",Private)!;
            var channel=(byte[])regionMethod.Invoke(game,[sourceOwner])!;
            var label=Encoding.GetEncoding(54936).GetBytes(Row(true).Name);
            var invitation=new byte[]{channel[7]}.Concat(BitConverter.GetBytes(label.Length)).Concat(label).ToArray();
            var expectedInvitation=GuildApplicationPackets.Invitation(View(),Row().Name);
            var invite=await Command(sender,false,"invite",151,invitation,0);
            Need(Ack(invite,151)[16]==1,"actual original invitation");
            var notice=await Until(member.GetStream(),0,147);inviteNotice=notice;
            Need(notice.AsSpan(16).SequenceEqual(expectedInvitation),"actual current recipient invitation notice");
            // Only ordinary source invitation acceptance and GuildLogin first daily contribution can write here.
            var beforeJoin=Snapshot();
            var joined=await Command(member,true,"join",152,[1],2);
            Need(Ack(joined,152)[16]==1&&joined.Any(f=>Key(f,0,58)),"actual original invitation acceptance and guild entry");
            inviteResult=await Until(sender.GetStream(),0,148);Need(inviteResult.AsSpan(16).SequenceEqual(GuildApplicationPackets.InvitationResult(true,Row(true).Name)),"actual original invitation result");
            var afterJoin=Snapshot();OtherRows(beforeJoin,afterJoin,recipientId);SameActorExcept(beforeJoin,afterJoin,recipientId);
            var bg=Globals(beforeJoin);var ag=Globals(afterJoin);bg.Remove("Guilds");ag.Remove("Guilds");Need(JsonNode.DeepEquals(bg,ag),"join no other globals");
            var joinedView=View(true);
            Need(joinedView.Group.Id==View().Group.Id&&joinedView.Group.Leader==id&&joinedView.Members.Length==2&&joinedView.Self.Guild==joinedView.Group.Id&&GuildExtensionRules.Grade(joinedView.Group,recipientId)!=1&&CharStore.GetCera(Row(true))==0,"actual ordinary member, no leader grant or wallet credit");
            Need(Held()==0&&CharStore.GetCera(Row())==Price&&View().Group.Extension.Envelopes.Count==0,"no preheld item or envelope");
            var beforeBuy=Snapshot();var buy=await Command(sender,false,"buy",64,Cash(),1);var bought=Snapshot();
            OtherRows(beforeBuy,bought,id);SameActorExcept(beforeBuy,bought,id,"inventory","cera");WalletOnly(beforeBuy,bought,owner,Price,0);BagOnly(beforeBuy,bought);
            Need(JsonNode.DeepEquals(beforeBuy["Globals"]!["Guilds"],bought["Globals"]!["Guilds"]),"original plain payment no guild ledger change");
            Need(Held()==1&&CharStore.GetCera(Row())==0&&CharStore.GetCera(Row(true))==0&&store.GuildEnvelopeSpent(owner)==0&&Ack(buy,64).AsSpan(16).SequenceEqual(GameServer.CartLine((uint)Product,0,1))&&buy.Any(f=>Key(f,0,916))&&buy.Any(f=>Key(f,0,53)&&f.AsSpan(16).SequenceEqual(Packets.CeraWallet53(0))),"actual original paid one held envelope");
            var beforeSend=Snapshot();var originalExt=View().Group.Extension;long start=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            var send=await Command(sender,false,"send",1297,Give(Shares),1);var sent=Snapshot();
            OtherRows(beforeSend,sent,id);SameActorExcept(beforeSend,sent,id,"inventory");BagOnly(beforeSend,sent);
            var sg=Globals(beforeSend);var ng=Globals(sent);sg.Remove("Guilds");ng.Remove("Guilds");Need(JsonNode.DeepEquals(sg,ng),"send unrelated globals");
            var e=View().Group.Extension.Envelopes.Single();envelopeId=e.Id;
            Need(e.Id==1&&e.Item==Item&&e.Sender==Row().Name&&e.Shares==Shares&&e.Total==Total&&e.Ends>=start+86400&&e.Ends<=DateTimeOffset.UtcNow.ToUnixTimeSeconds()+86400&&e.Takes.Length==0&&View().Group.Extension.Revision==originalExt.Revision+1&&Held()==0&&CharStore.GetCera(Row())==0&&CharStore.GetCera(Row(true))==0&&Ack(send,1297).AsSpan(16).SequenceEqual(GuildExtensionPackets.EnvelopeResult((uint)Item,envelopeId)),"actual paid source envelope, no recipient reward yet");
            No(await Command(member,true,"invalid-envelope",1298,Claim(envelopeId+1),0),1298);
            No(await Command(member,true,"claim-rollback",1298,Claim(envelopeId),0,true),1298);
            Need(View(true).Group.Extension.Envelopes.Single().Takes.Length==0&&CharStore.GetCera(Row(true))==0&&store.GuildTakenToday(recipient)==0,"actual failed original claim remains unclaimed");
            stage="actual-claim";var beforeClaim=Snapshot();var priorView=View(true);var beforeAt=DateTimeOffset.UtcNow;
            var actual=await Command(member,true,"claim",1298,Claim(envelopeId),1);var afterClaim=Snapshot();var afterAt=DateTimeOffset.UtcNow;
            var afterView=View(true);var taken=afterView.Group.Extension.Envelopes.Single();var share=taken.Takes.Single();
            int upper=Math.Min(e.Total-e.Shares+2,Math.Max(2,2*e.Total/e.Shares));amount=share.Amount;
            Need(amount>0&&amount<upper&&share.Account==recipient&&share.Name==Row(true).Name&&share.At>=beforeAt.ToUnixTimeSeconds()&&share.At<=afterAt.ToUnixTimeSeconds()&&taken.Id==e.Id&&taken.Item==e.Item&&taken.Shares==e.Shares&&taken.Total==e.Total&&taken.Ends==e.Ends&&taken.Sender==e.Sender,"observed actual legal source RNG share and intact envelope");
            Need(Ack(actual,1298).AsSpan(16).SequenceEqual(GuildExtensionPackets.EnvelopeResult(0,(uint)amount))&&CharStore.GetCera(Row(true))==amount&&CharStore.GetCera(Row())==0&&Held()==0&&store.GuildTakenToday(recipient)==1&&store.GuildTakenToday(owner)==0&&store.GuildEnvelopeSpent(recipient)==0&&store.GuildEnvelopeSpent(owner)==0,"actual recipient ACK wallet and daily receipt");
            OtherRows(beforeClaim,afterClaim,recipientId);SameActorExcept(beforeClaim,afterClaim,recipientId,"cera");WalletOnly(beforeClaim,afterClaim,recipient,0,amount);
            var oldBook=beforeClaim["Globals"]!["Guilds"]!.DeepClone().AsObject();var newBook=afterClaim["Globals"]!["Guilds"]!.DeepClone().AsObject();
            var ledger=oldBook["EnvelopeAccounts"]?.DeepClone().AsObject()??new JsonObject();
            var day=GuildCN.Period(beforeAt).Day;
            Need(GuildCN.Period(afterAt).Day==day&&(ledger[recipient]?["Taken"]?.GetValue<int>()??0)==0,"real same service day first claim");
            ledger[recipient]=JsonSerializer.SerializeToNode(new GuildAccountDay(day,0,1));
            Need(JsonNode.DeepEquals(ledger,newBook["EnvelopeAccounts"]),"exact recipient daily ledger, other accounts unchanged");
            oldBook.Remove("EnvelopeAccounts");newBook.Remove("EnvelopeAccounts");
            var priorExt=oldBook["Groups"]![priorView.Group.Id.ToString()]!["Extension"]!.AsObject();var savedExt=newBook["Groups"]![afterView.Group.Id.ToString()]!["Extension"]!.AsObject();
            Need(afterView.Group.Extension.Revision==priorView.Group.Extension.Revision+1&&savedExt["NextEnvelope"]!.GetValue<uint>()==priorExt["NextEnvelope"]!.GetValue<uint>(),"exact envelope revision");
            var oldReceipts=priorExt["Receipts"]!.DeepClone().AsObject();var receipts=savedExt["Receipts"]!.AsObject();
            var added=receipts.Where(kv=>!oldReceipts.ContainsKey(kv.Key)).ToArray();
            Need(added.Length==1&&added[0].Value!["Input"]!.GetValue<string>()==Convert.ToHexString(Claim(envelopeId))&&added[0].Value!["Value"]!.GetValue<int>()==amount,"one original claim receipt");
            oldReceipts[added[0].Key]=added[0].Value!.DeepClone();Need(JsonNode.DeepEquals(oldReceipts,receipts),"prior receipts conserved");
            foreach(var ext in new[]{priorExt,savedExt})foreach(string key in new[]{"Revision","Envelopes","Receipts"})ext.Remove(key);
            Need(JsonNode.DeepEquals(oldBook,newBook),"only owned envelope claim and recipient ledger changed");
            No(await Command(member,true,"repeat-claim",1298,Claim(envelopeId),0),1298);
            Need(CharStore.GetCera(Row(true))==amount&&store.GuildTakenToday(recipient)==1&&View().Group.Extension.Envelopes.Single().Takes.Length==1,"repeat cannot gain");
            await Exit(member);await Exit(sender);
        }
        stage="actual-reselect";
        using(var fresh=await Join(true))
        {
            Need(CharStore.GetCera(Row(true))==amount&&store.GuildTakenToday(recipient)==1&&View(true).Group.Extension.Envelopes.Single().Takes.Length==1,"actual reselect retains single claim");
            No(await Command(fresh,true,"fresh-repeat",1298,Claim(envelopeId),0),1298);
            var list=await Command(fresh,true,"fresh-list",1294,[],0);
            Need(Ack(list,1294).AsSpan(16).SequenceEqual(GuildExtensionPackets.Envelopes(View(true),DateTimeOffset.UtcNow.ToUnixTimeSeconds(),1,0)),"current recipient list");
            var history=await Command(fresh,true,"fresh-history",1296,Claim(envelopeId),0);
            Need(Ack(history,1296).AsSpan(16).SequenceEqual(GuildExtensionPackets.EnvelopeHistory(View(true).Group.Extension.Envelopes.Single())),"current recipient history");
            await Exit(fresh);
        }
        Need(amount>0&&envelopeId==1&&CharStore.GetCera(Row(true))==amount&&CharStore.GetCera(Row())==0&&View(true).Group.Extension.Envelopes.Single().Takes.Length==1,"one genuine own recipient claim");
        using var outputFile=new FileStream(output,FileMode.CreateNew,FileAccess.Write,FileShare.None);
        JsonSerializer.Serialize(outputFile,new{Schema=1,SourceCommit=Pin,RustCommit=rust,Scope="original-paid-envelope-one-own-recipient",ActualSourceTcp=true,ActualInvitation=true,ControlledPayerWallet=Price,Owner=owner,Recipient=recipient,InvitationNotice=inviteNotice,InvitationResult=inviteResult,BeforeAuth=beforeAuth,Product,Item,Price,Shares,Total,Amount=amount,Cases=cases,Final=Snapshot(),Complete=true});
        Console.WriteLine("CSHARP_FD72_GUILD_ENVELOPE_CLAIM_PASS paid=5000 joined=1 held-debit=1 shares=5 locked=4000 claim=1 rng-observed=1 rollback=1 repeat=1 reselect=1");
    }
    finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
}
catch(Exception failure)
{
    Console.Error.WriteLine("Source F080 stage: "+stage);Console.Error.WriteLine("Source exception type: "+failure.GetBaseException().GetType().Name);
    if(args.Length==1)File.WriteAllText(Path.Combine(Path.GetDirectoryName(Path.GetFullPath(args[0]))!,"source-exception.log"),failure.ToString());
    Environment.ExitCode=1;
}
