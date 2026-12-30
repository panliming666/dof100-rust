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

// Original actual ordinary owner login + C4 + C1418 + C745/C36. Use the
// original GuildSceneAuditCases C36 destination, not an assigned GameSession
// location. The initial controlled lawful role comes from #476's source store
// creation, donation and contract; no promotion, reward or C21 is exercised.
internal static class GuildHallEvidence
{
    internal static async Task<object> Read(AppConfig config,CharStore store,FileLog log,string connection,CharRow founder,string password)
    {
        const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
        const string owner="guild_owner";
        string mac=Environment.GetEnvironmentVariable("GUILD_HALL_TEST_MAC")??"";
        void Need(bool ok,string label){if(!ok)throw new InvalidDataException("Guild hall source: "+label);}
        Need(founder.AccountId==owner&&Regex.IsMatch(password,"^[a-f0-9]{48}$")&&Regex.IsMatch(mac,"^[a-f0-9]{12}$"),"disposable owner");
        var initial=store.GuildFor(founder,DateTimeOffset.UtcNow)!;
        Need(initial is not null&&initial.Character==founder.Id&&initial.Group.Leader==founder.Id&&initial.Members.Length==1&&initial.Group.Funds==57000&&initial.Group.Promotion==0&&GuildExtensionRules.Facility(initial.Group,400001064).Contract>DateTimeOffset.UtcNow.ToUnixTimeSeconds(),"actual first contract founder");
        object Physical()
        {
            using var sql=new MySqlConnection(connection);sql.Open();
            string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var result=new List<string>();while(r.Read())result.Add(r.GetString(0));return result.ToArray();}
            return new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id"),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id"),World=Rows("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),Documents=Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")};
        }
        string Snapshot()=>JsonSerializer.Serialize(Physical());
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
            Need(seen==notices&&Key(frames[^1],0,402),"actual source barrier");return frames.Take(frames.Count-1).ToArray();
        }
        try
        {
            Need(!game.Activities.Read().MasterEnabled,"fresh original activities disabled");
            Console.WriteLine("CSHARP_GUILD_HALL_STAGE:auth");
            byte[] loginBody=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac});
            using(var http=new TcpClient()){await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=http.GetStream();await wire.WriteAsync(Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {loginBody.Length}\r\nConnection: close\r\n\r\n"));await wire.WriteAsync(loginBody);using var response=new MemoryStream();await wire.CopyToAsync(response);Need(Encoding.ASCII.GetString(response.ToArray()).StartsWith("HTTP/1.1 200"),"actual original login");}
            using var client=new TcpClient();await client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var stream=client.GetStream();Need(Key(await Frame(stream),1,1),"greeting");
            await stream.WriteAsync(Packet(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray()).Concat(Packet(8,[])).ToArray());var roster=new List<byte[]>();for(int i=0;i<30;i++){var f=await Frame(stream);roster.Add(f);if(Key(f,0,1767))break;}
            Need(roster.Any(f=>Key(f,0,2))&&Key(roster[^1],0,1767),"actual roster");
            var login=new List<byte>();var name=Encoding.ASCII.GetBytes(owner);Wire.PutU32(login,(uint)name.Length);login.AddRange(name);login.Add(0);Wire.PutU32(login,0);login.Add(0);Wire.PutU32(login,0);Wire.PutU32(login,512);login.AddRange(new byte[512+12+2]);
            await stream.WriteAsync(Packet(1,login.ToArray()));var accepted=await Frame(stream);Need(Key(accepted,1,1)&&accepted[16]==1,"actual C1");
            Console.WriteLine("CSHARP_GUILD_HALL_STAGE:selection");
            var selected=await Barrier(stream,4,[0,0],2);Need(selected.Any(f=>Key(f,1,4)&&f[16]==1)&&selected.Any(f=>Key(f,0,707))&&selected.Any(f=>Key(f,0,1763)),"actual C4");
            await Barrier(stream,1715,new byte[16]);
            var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
            var actor=online[founder.Id];
            void Owner(){Need(online.TryGetValue(founder.Id,out var current)&&ReferenceEquals(current,actor)&&actor.Account==owner&&actor.Selected?.Id==founder.Id&&actor.Phase=="Town"&&actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&!actor.ChannelEntryAreaPending&&actor.SpecialRunKind==0&&actor.SpecialRunPartyId==0,"current ordinary owner");}
            Owner();Need(actor.Town==38&&actor.Area==1,"actual original Seria selection");
            Console.WriteLine("CSHARP_GUILD_HALL_STAGE:seria-exit");
            var exit=await Barrier(stream,1418,[]);Need(exit.Any(f=>Key(f,1,1418)&&f[16]==1),"ordinary original exit");Owner();
            Need(actor.Town==38&&actor.Area==0&&actor.X>0&&actor.Y>0,"observed ordinary street");
            var previous=(Town:actor.Town,Area:actor.Area,X:actor.X,Y:actor.Y,Dir:actor.Dir);
            var baselinePhysical=Physical();var baseline=JsonSerializer.Serialize(baselinePhysical);var visits=new List<object>();
            var view=store.GuildFor(actor.Selected,DateTimeOffset.UtcNow)!;
            Need(view.Group.Id==initial.Group.Id&&view.Group.Leader==founder.Id&&view.Group.Promotion==0&&view.Group.Funds==57000&&view.Members.Length==1,"same actual founder no promotion");
            byte[] Area(uint town,uint area,int x,int y,byte dir)=>[..BitConverter.GetBytes(town),checked((byte)area),..BitConverter.GetBytes(checked((ushort)x)),..BitConverter.GetBytes(checked((ushort)y)),dir];
            async Task Move(string label,uint town,uint area,int x,int y,byte dir)
            {
                Console.WriteLine("CSHARP_GUILD_HALL_STAGE:"+label+"-precheck");
                var target=Area(town,area,x,y,dir);var check=new byte[17];target.CopyTo(check,0);check[16]=3;
                var old=(actor.Town,actor.Area,actor.X,actor.Y,actor.Dir);
                var prep=await Barrier(stream,745,check);Need(prep.Length==1&&Key(prep[0],1,745)&&prep[0].AsSpan(16).SequenceEqual(new byte[]{1}),label+" original precheck ACK");
                Owner();Need(old==(actor.Town,actor.Area,actor.X,actor.Y,actor.Dir)&&Snapshot()==baseline,label+" precheck no mutation");
                Console.WriteLine("CSHARP_GUILD_HALL_STAGE:"+label+"-area");
                var frames=await Barrier(stream,36,target);Owner();
                Need(actor.Town==town&&actor.Area==area&&actor.X==x&&actor.Y==y&&actor.Dir==dir,label+" actual resulting position");
                Need(frames.Length==2&&Key(frames[0],0,23)&&Key(frames[1],0,24),label+" original area-only order");
                Need(frames[0].AsSpan(16).SequenceEqual(Packets.UserArea((uint)founder.Id,town,area,x,y,dir))&&frames[1].AsSpan(16).SequenceEqual(Packets.AreaUsersSelf(town,area,(uint)founder.Id,x,y)),label+" exact own area packets");
                Need(Snapshot()==baseline,label+" no unrelated state or promotion visit write");
                visits.Add(new{Label=label,Precheck=check,Move=target,Frames=frames,Reply=prep,State=new{actor.Town,actor.Area,actor.X,actor.Y,actor.Dir}});
            }
            // Existing fixed source GuildSceneAuditCases.Area(s,8,0) packet.
            await Move("hall",8,0,500,200,5);
            var hall=store.GuildFor(actor.Selected,DateTimeOffset.UtcNow)!;
            Need(hall.Self.HallDay==view.Self.HallDay&&hall.Group.Promotion==0&&hall.Group.Funds==57000,"no promotion no visit reward");
            await Move("return",previous.Town,previous.Area,previous.X,previous.Y,previous.Dir);
            Need(!game.Activities.Read().MasterEnabled&&Snapshot()==baseline,"final exact state");
            var returned=Physical();
            await stream.WriteAsync(Packet(3,[0]));Need(Key(await Frame(stream),1,3),"actual owner exit");
            using var exited=new CancellationTokenSource(TimeSpan.FromSeconds(15));Need(await stream.ReadAsync(new byte[1],exited.Token)==0,"source clean socket close");
            return new{Complete=true,Scope="source-only-current-own-guild-hall",Prior=new{previous.Town,previous.Area,previous.X,previous.Y,previous.Dir},Visits=visits,Before=baselinePhysical,After=returned,NoPromotion=true,NoWrite=true};
        }
        finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
    }
}
