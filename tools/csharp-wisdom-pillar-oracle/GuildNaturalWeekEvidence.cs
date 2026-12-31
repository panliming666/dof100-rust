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
using System.Diagnostics;

// Original fixed fd72 test only. The previous ordinary Wisdom clear is
// actual original command dispatch; this downstream current owner joins
// through real original loopback HTTP/TCP. No production clock manipulation,
// no injected weekly history, due, coins, facility, or session authority.
internal static class GuildNaturalWeekEvidence
{
    internal static readonly DateTimeOffset Edge=new(2026,12,30,22,0,0,TimeSpan.Zero);
    internal static void Preflight()
    {
        var delta=Edge-DateTimeOffset.UtcNow;
        if(delta<=TimeSpan.Zero||delta>TimeSpan.FromSeconds(300))
            throw new InvalidDataException("Fixed natural edge window missed");
    }
    internal static async Task<object> Read(AppConfig config,CharStore store,FileLog log,GameSession prior,int id,string owner,string password,Func<object> capture)
    {
        const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
        const int Coin=490011648, Product=490001533, Price=60;
        string mac=Environment.GetEnvironmentVariable("F082_FIXTURE_MAC")??"";
        void Need(bool ok,string label){if(!ok)throw new InvalidDataException("Natural guild week: "+label);}
        Need(Regex.IsMatch(owner,"^f082_[a-f0-9]{12}$")&&Regex.IsMatch(password,"^[a-f0-9]{48}$")&&Regex.IsMatch(mac,"^[a-f0-9]{12}$"),"generated owner");
        JsonNode Snapshot()=>JsonSerializer.SerializeToNode(capture())!;
        long Revision(JsonNode snapshot)=>snapshot["Revision"]!.GetValue<long>();
        CharRow Row()=>store.FindCharacter(id)??throw new InvalidDataException("Missing original role");
        long Held(CharRow row,int item)=>CharStore.GetInventory(row).Where(x=>x.ItemId==item).Sum(x=>x.Count);
        GuildView View(DateTimeOffset now)=>store.GuildFor(Row(),now)??throw new InvalidDataException("Missing original guild");
        var original=Row();var now=DateTimeOffset.UtcNow;var oldPeriod=GuildCN.Period(now);var edgePeriod=GuildCN.Period(Edge);
        Need(now<Edge&&edgePeriod.Week==oldPeriod.Week+1&&prior.Phase=="Town"&&prior.Account==owner&&prior.Selected?.Id==id&&original.AccountId==owner,"actual prior week return");
        var originalView=View(now);
        Need(originalView.Group.Leader==id&&originalView.Members.Length==1&&originalView.Group.Wins==1&&originalView.Group.Funds==0&&originalView.Group.Promotion==0&&originalView.Self.LastClear>0&&GuildCN.Period(new DateTimeOffset(originalView.Self.LastClear,TimeSpan.Zero)).Week==oldPeriod.Week,"durable genuine contribution");
        Need(originalView.Self.Points is >0 and <=1000&&originalView.Self.Due==0&&originalView.Self.Monthly<GuildCN.MonthlyGoal&&Held(original,Coin)==0&&Held(original,Product)==0&&CharStore.GetGold(original)>=60000,"no preheld weekly assets");
        Need(GuildCN.Offer(Product) is {Currency:Coin,Cost:Price,Limit:0,Output:0,Amount:0}&&!GuildCN.Timed(Product),"source untimed exact paid product");
        // New actual source host reads the same current durable owner.
        // Prior controlled dispatch was not a source socket and is not
        // asserted to be one. The following commands all use a real socket.
        AuthPending pending=new();var auth=new AuthHttpHost(store,log,pending);using var stop=new CancellationTokenSource();
        var authLoop=auth.RunAsync(stop.Token);var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();var game=new GameServer(config,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
        ushort seq=0;
        byte[] Packet(ushort op,byte[] body){var f=new byte[13+body.Length];f[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(f.AsSpan(1),op);BinaryPrimitives.WriteInt32LittleEndian(f.AsSpan(3),f.Length);BinaryPrimitives.WriteUInt16LittleEndian(f.AsSpan(11),seq++);body.CopyTo(f,13);BinaryPrimitives.WriteUInt32LittleEndian(f.AsSpan(7),Wire.Checksum(f.AsSpan(11)));return f;}
        bool Key(byte[] f,byte cls,ushort op)=>f[0]==cls&&BitConverter.ToUInt16(f,1)==op;
        async Task<byte[]> Frame(NetworkStream wire){using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));return await Wire.ReadServerFrameAsync(wire,timeout.Token);}
        async Task<byte[][]> Barrier(NetworkStream wire,ushort op,byte[] body,int notices=1)
        {
            await wire.WriteAsync(Packet(op,body).Concat(Packet(469,[])).ToArray());var frames=new List<byte[]>();int seen=0;
            for(int i=0;i<500;i++){var f=await Frame(wire);frames.Add(f);if(Key(f,0,402)&&++seen==notices)break;}
            Need(seen==notices&&Key(frames[^1],0,402),"actual source barrier");return frames.Take(frames.Count-1).ToArray();
        }
        byte[] Text(string text){var raw=Encoding.GetEncoding(54936).GetBytes(text);return [3,0,0,0,0,0,0,..BitConverter.GetBytes(raw.Length),..raw];}
        byte[] Area(uint town,uint area,int x,int y,byte dir)=>[..BitConverter.GetBytes(town),checked((byte)area),..BitConverter.GetBytes(checked((ushort)x)),..BitConverter.GetBytes(checked((ushort)y)),dir];
        byte[] Buy()=>[..BitConverter.GetBytes(Product),..BitConverter.GetBytes(1),..BitConverter.GetBytes(GuildCN.Shop),..BitConverter.GetBytes(GuildCN.Merchant),0];
        var commands=new List<object>();
        try
        {
            Need(!game.Activities.Read().MasterEnabled,"original activities disabled");
            WisdomFlow.Stage="natural-auth";
            byte[] loginBody=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac});
            using(var http=new TcpClient()){await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=http.GetStream();await wire.WriteAsync(Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {loginBody.Length}\r\nConnection: close\r\n\r\n"));await wire.WriteAsync(loginBody);using var response=new MemoryStream();await wire.CopyToAsync(response);Need(Encoding.ASCII.GetString(response.ToArray()).StartsWith("HTTP/1.1 200"),"actual owner login");}
            using var client=new TcpClient();await client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var stream=client.GetStream();Need(Key(await Frame(stream),1,1),"greeting");
            await stream.WriteAsync(Packet(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray()).Concat(Packet(8,[])).ToArray());
            var roster=new List<byte[]>();for(int i=0;i<30;i++){var f=await Frame(stream);roster.Add(f);if(Key(f,0,1767))break;}
            Need(roster.Any(f=>Key(f,0,2))&&Key(roster[^1],0,1767),"actual roster");
            var login=new List<byte>();var name=Encoding.ASCII.GetBytes(owner);Wire.PutU32(login,(uint)name.Length);login.AddRange(name);login.Add(0);Wire.PutU32(login,0);login.Add(0);Wire.PutU32(login,0);Wire.PutU32(login,512);login.AddRange(new byte[512+12+2]);
            await stream.WriteAsync(Packet(1,login.ToArray()));var accepted=await Frame(stream);Need(Key(accepted,1,1)&&accepted[16]==1,"actual C1");
            var selected=await Barrier(stream,4,[0,0],2);Need(selected.Any(f=>Key(f,1,4)&&f[16]==1)&&selected.Any(f=>Key(f,0,707))&&selected.Any(f=>Key(f,0,1763)),"actual C4");
            await Barrier(stream,1715,new byte[16]);
            var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
            var actor=online[id];
            void Owner(){Need(online.TryGetValue(id,out var current)&&ReferenceEquals(current,actor)&&actor.Account==owner&&actor.Selected?.Id==id&&actor.Phase=="Town"&&actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&!actor.ChannelEntryAreaPending&&actor.SpecialRunKind==0&&actor.SpecialRunPartyId==0,"current ordinary owner");}
            Owner();Need(actor.Town==38&&actor.Area==1,"normal Seria selection");
            var oldAt=DateTimeOffset.UtcNow;
            var old=View(oldAt);var beforeWait=Snapshot();
            Need(oldAt<Edge&&GuildCN.Period(oldAt).Week==oldPeriod.Week&&old.Self.Week==oldPeriod.Week&&old.Self.LastClear==originalView.Self.LastClear&&old.Self.Points is >0 and <=1000&&old.Self.Due==0&&Held(Row(),Coin)==0&&Held(Row(),Product)==0,"actual current owner prior week");
            Need(Edge-oldAt<=TimeSpan.FromSeconds(300),"no long wait");
            WisdomFlow.Stage="natural-boundary-wait";
            var elapsed=Stopwatch.StartNew();
            while(DateTimeOffset.UtcNow<Edge)
            {
                Need(elapsed.Elapsed<TimeSpan.FromSeconds(300),"bounded real clock wait");
                await Task.Delay(250);
            }
            elapsed.Stop();
            var arrived=DateTimeOffset.UtcNow;
            Need(arrived>=Edge&&arrived-Edge<TimeSpan.FromSeconds(10)&&GuildCN.Period(arrived).Week==oldPeriod.Week+1&&JsonNode.DeepEquals(beforeWait,Snapshot()),"actual natural edge retained state");
            var preview=View(arrived);
            Need(preview.Self.Due==300&&preview.Self.Points==0&&preview.Self.Week==edgePeriod.Week&&preview.Self.LastClear==old.Self.LastClear&&Held(Row(),Coin)==0&&JsonNode.DeepEquals(beforeWait,Snapshot()),"original read-only accrued due");
            // C469 is an ordinary synchronization barrier, not a date
            // injection; preserve actual any normal client lifecycle effects.
            await Barrier(stream,469,[],2);Owner();
            var fresh=View(DateTimeOffset.UtcNow);Need(fresh.Self.Due==300&&Held(Row(),Coin)==0&&Held(Row(),Product)==0,"current payable due");
            async Task<byte[][]> Command(string label,ushort op,byte[] body,int writes)
            {
                WisdomFlow.Stage="natural-"+label;
                Owner();var before=Snapshot();var at=DateTimeOffset.UtcNow;
                Need(GuildCN.Period(at).Week==edgePeriod.Week,"same real new week");
                var frames=await Barrier(stream,op,body);Owner();var after=Snapshot();
                Need(Revision(after)-Revision(before)==writes,label+" exact write count");
                foreach(string field in new[]{"Accounts","Documents"})Need(JsonNode.DeepEquals(before[field],after[field]),label+" unrelated tables");
                if(writes==0)Need(JsonNode.DeepEquals(before,after),label+" no write");
                else{
                    var b=before["Globals"]!.DeepClone().AsObject();var a=after["Globals"]!.DeepClone().AsObject();b.Remove("Guilds");a.Remove("Guilds");Need(JsonNode.DeepEquals(b,a),label+" unrelated globals");
                    Need(before["Characters"]!.AsArray().Count==1&&after["Characters"]!.AsArray().Count==1&&after["Characters"]!.AsArray()[0]!["AccountId"]!.GetValue<string>()==owner,label+" sole own role");
                    var bRow=before["Characters"]!.AsArray()[0]!.DeepClone().AsObject();var aRow=after["Characters"]!.AsArray()[0]!.DeepClone().AsObject();
                    var bState=JsonNode.Parse(bRow["StateJson"]!.GetValue<string>())!.AsObject();var aState=JsonNode.Parse(aRow["StateJson"]!.GetValue<string>())!.AsObject();
                    bRow.Remove("StateJson");aRow.Remove("StateJson");Need(JsonNode.DeepEquals(bRow,aRow),label+" unchanged role identity");
                    if(label is "claim" or "paid-shop"){
                        var oldBag=bState["inventory"]!.AsArray().Where(r=>r![1]!.GetValue<long>()!=Coin&&r[1]!.GetValue<long>()!=Product).Select(r=>r!.DeepClone()).ToArray();
                        var newBag=aState["inventory"]!.AsArray().Where(r=>r![1]!.GetValue<long>()!=Coin&&r[1]!.GetValue<long>()!=Product).Select(r=>r!.DeepClone()).ToArray();
                        Need(JsonNode.DeepEquals(JsonSerializer.SerializeToNode(oldBag),JsonSerializer.SerializeToNode(newBag)),label+" unrelated held items");
                        bState.Remove("inventory");aState.Remove("inventory");
                    }else if(label=="donation"){
                        bState.Remove("gold");aState.Remove("gold");
                    }
                    Need(JsonNode.DeepEquals(bState,aState),label+" no unrelated role state");
                    if(label=="paid-shop")Need(JsonNode.DeepEquals(before["Globals"],after["Globals"]),"paid shop no other guild changes");
                }
                commands.Add(new{Label=label,Opcode=op,Body=body,Now=at.ToUnixTimeSeconds(),Before=before,After=after,Frames=frames});return frames;
            }
            var claim=await Command("claim",17,Text("公会领奖"),1);
            var gained=claim.Single(f=>Key(f,0,1714));
            Need(gained.AsSpan(16).SequenceEqual(BitConverter.GetBytes(300))&&!claim.Any(f=>Key(f,1,17))&&Array.FindIndex(claim,f=>Key(f,0,14))<Array.FindIndex(claim,f=>Key(f,0,1714))&&claim.Any(f=>Key(f,0,14)),"exact original claim inventory/gain order");
            Need(Held(Row(),Coin)==300&&Held(Row(),Product)==0&&View(DateTimeOffset.UtcNow).Self.Due==0,"genuine real week claim");
            await Task.Delay(2000);
            var replay=await Command("claim-repeat",17,Text("公会领奖"),0);Need(!replay.Any(f=>Key(f,0,1714)),"no duplicate gain");
            // Before Hall, original exact C21 refuses this ordinary Town.
            var early=await Command("wrong-town-buy",21,Buy(),0);Need(early.Single(f=>Key(f,1,21)).AsSpan(16).SequenceEqual(new byte[]{0,4,0}),"wrong town source rejection");
            await Task.Delay(2000);
            long gold=CharStore.GetGold(Row());await Command("donation",17,Text("公会捐款 60000"),1);
            Need(CharStore.GetGold(Row())==gold-60000&&View(DateTimeOffset.UtcNow).Group.Funds==60000&&Held(Row(),Coin)==300,"actual ordinary donation");
            var contractBody=new byte[25];BitConverter.GetBytes(2u).CopyTo(contractBody,13);BitConverter.GetBytes(400001064u).CopyTo(contractBody,17);
            var contract=await Command("contract",1762,contractBody,1);Need(contract.Single(f=>Key(f,1,1762)).AsSpan(16).SequenceEqual(GuildExtensionPackets.Action(2,0)),"real paid first contract");
            var contracted=View(DateTimeOffset.UtcNow);
            Need(contracted.Group.Funds==57000&&contracted.Group.Promotion==0&&GuildExtensionRules.Facility(contracted.Group,400001064).Contract>DateTimeOffset.UtcNow.ToUnixTimeSeconds()&&CharStore.GetGold(Row())==gold-60000&&Held(Row(),Coin)==300,"exact source contract");
            var exit=await Command("seria-exit",1418,[],0);Need(exit.Any(f=>Key(f,1,1418)&&f[16]==1),"actual original Seria exit");
            Need(actor.Town==38&&actor.Area==0&&actor.X==622&&actor.Y==196&&actor.Dir==5,"actual #509 street");
            async Task Move(string label,uint town,uint area,int x,int y,byte dir)
            {
                var body=Area(town,area,x,y,dir);var check=new byte[17];body.CopyTo(check,0);check[16]=3;
                var prep=await Command(label+"-precheck",745,check,0);Need(prep.Length==1&&Key(prep[0],1,745)&&prep[0].AsSpan(16).SequenceEqual(new byte[]{1}),label+" actual precheck");
                var frames=await Command(label+"-move",36,body,0);
                Need(actor.Town==town&&actor.Area==area&&actor.X==x&&actor.Y==y&&actor.Dir==dir&&frames.Length==2&&Key(frames[0],0,23)&&Key(frames[1],0,24),label+" exact source area route");
                Need(frames[0].AsSpan(16).SequenceEqual(Packets.UserArea((uint)id,town,area,x,y,dir))&&frames[1].AsSpan(16).SequenceEqual(Packets.AreaUsersSelf(town,area,(uint)id,x,y)),label+" original own area payloads");
            }
            await Move("hall",8,0,500,200,5);
            Need(actor.Town==8&&actor.Area==0,"real original hall");
            var buy=await Command("paid-shop",21,Buy(),1);
            var row=Row();var product=CharStore.GetInventory(row).Single(r=>r.ItemId==Product);
            Need(Held(row,Coin)==240&&product.Count==1&&CharStore.GetGold(row)==gold-60000&&View(DateTimeOffset.UtcNow).Group.Funds==57000,"genuine paid source product");
            var ack=new List<byte>{1};Wire.PutU32(ack,(uint)CharStore.GetGold(row));Wire.PutU32(ack,0);Wire.PutU32(ack,0);Wire.PutU32(ack,(uint)CharStore.GetCera(row));
            ack.AddRange(Packets.UpdateItem14(product.Slot,(uint)Product,1,CharStore.GetUnsealed(row),CharStore.GetDurability(row)).AsSpan(3).ToArray());ack.Add(0);
            Need(buy.Length>=3&&Key(buy[0],1,21)&&buy[0].AsSpan(16).SequenceEqual(ack.ToArray())&&buy.Count(f=>Key(f,0,14))==2,"exact original Sale03 and inventory order");
            await Move("return",38,0,622,196,5);
            var final=Snapshot();Need(!game.Activities.Read().MasterEnabled&&Held(Row(),Coin)==240&&Held(Row(),Product)==1&&View(DateTimeOffset.UtcNow).Self.Due==0,"final current owner state");
            await stream.WriteAsync(Packet(3,[0]));Need(Key(await Frame(stream),1,3),"actual clean exit");
            using var exited=new CancellationTokenSource(TimeSpan.FromSeconds(15));Need(await stream.ReadAsync(new byte[1],exited.Token)==0,"actual closed transport");
            return new{Complete=true,ActualRuntime=true,ClockOverridden=false,Edge=Edge.ToUnixTimeSeconds(),PriorAt=oldAt.ToUnixTimeSeconds(),AfterAt=arrived.ToUnixTimeSeconds(),OldWeek=oldPeriod.Week,NewWeek=edgePeriod.Week,WaitMilliseconds=elapsed.ElapsedMilliseconds,Owner=owner,Before=beforeWait,Commands=commands,After=final,Coins=240,Product=1};
        }
        finally { auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop; }
    }
}
