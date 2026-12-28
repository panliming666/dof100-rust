using System.Reflection;
using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeCharacterRenameOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private static object File(CharStore store)=>typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;
    private static object Property(CharStore store,string name)=>File(store).GetType().GetProperty(name)!.GetValue(File(store))!;
    private static void Replace(CharStore store,CharRow row){var next=File(store).GetType().GetMethod("StageRoster")!.Invoke(File(store),null)!;next.GetType().GetProperty("Characters")!.SetValue(next,((List<CharRow>)Property(store,"Characters")).Select(role=>role.Id==row.Id?row:role).ToList());typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);}
    private static CharRow[] Rows(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value",c);using var r=cmd.ExecuteReader();var rows=new List<CharRow>();while(r.Read())rows.Add(JsonSerializer.Deserialize<CharRow>(r.GetString(0))!);return rows.ToArray();}
    private static (long Revision,JsonElement Globals) World(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",c);using var r=cmd.ExecuteReader();if(!r.Read())throw new InvalidDataException("native C4 fault world absent");return(r.GetInt64(0),JsonSerializer.Deserialize<JsonElement>(r.GetString(1)));}
    private static object[] Documents(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",c);using var r=cmd.ExecuteReader();var rows=new List<object>();while(r.Read())rows.Add(new{Key=r.GetString(0),Revision=r.GetInt64(1),Payload=JsonSerializer.Deserialize<JsonElement>(r.GetString(2))});return rows.ToArray();}
    private static void Sql(string db,string query){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand(query,c);cmd.ExecuteNonQuery();}
    private static long Attempts(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT COUNT(*) FROM character_rename_attempts",c);return Convert.ToInt64(cmd.ExecuteScalar());}
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype)
    {
        string dir=Path.Combine(output,"character-rename-preview");var fixture=NativeGameOracle.PreviewStore(connection,log,dir);var store=fixture.Store;string db=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
        var target=NativeSelectionMutationsOracle.Seed(store,prototype,0);int a=target.Id;string owner=target.AccountId;
        var prime=new GameServer(fixture.Config,store,log,new AuthPending());using(var memory=new MemoryStream()){
            var session=new GameSession{Authed=true,Account=owner,Roster=store.ListCharacters(owner),Phase="Roster",Stream=memory,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            ushort index=checked((ushort)session.Roster.FindIndex(r=>r.Id==a));
            await(Task)typeof(GameServer).GetMethod("DispatchAsync",Private)!.Invoke(prime,[memory,session,"character-rename-prime",(ushort)4,BitConverter.GetBytes(index)])!;
            await(Task)typeof(GameServer).GetMethod("CompleteInitialTownAppearanceAsync",Private)!.Invoke(prime,[memory,session,(ushort)4,BitConverter.GetBytes(index)])!;
            session.Stream=null;typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(prime,[session]);
        }
        long fixtureNow=DateTimeOffset.UtcNow.ToUnixTimeSeconds();long until=fixtureNow+86400,expired=fixtureNow-86400;
        void Entitled(CharRow row,uint from,long granted,long next){
            var state=JsonNode.Parse(row.StateJson)!.AsObject();state["character_rename"]=JsonSerializer.SerializeToNode(new RenameEntitlement(from,granted,next,new(){["旧保留"]=until,["已过期"]=expired}));
            if(row.Id==a){state["town_rest_seconds"]=0;state["level100_highest_mail_sent"]=true;}
            Replace(store,row with{StateJson=state.ToJsonString()});
        }
        var primed=Rows(db).Single(r=>r.Id==a);Entitled(primed with{Name="旧票名"},2660698,fixtureNow-100,fixtureNow-1);
        CharRow Add(string name,int slot){return store.CreateCharacter(owner,name,0,slot,1)??throw new InvalidDataException("source ordinary rename fixture");}
        var bRow=Add("旧币名",2);int b=bRow.Id;Entitled(bRow,2682290,fixtureNow-100,fixtureNow-1);
        var cRow=Add("12_旧",3);int c=cRow.Id;
        _=Add("普通角",4);
        var eRow=Add("未来角",5);Entitled(eRow,2660698,fixtureNow+86400,0);
        var fRow=Add("冷却角",6);Entitled(fRow,2660698,fixtureNow-100,fixtureNow+86400);
        var gRow=Add("候改角",7);int g=gRow.Id;Entitled(gRow,2660698,fixtureNow-100,fixtureNow-1);
        const string foreignOwner="rename_other",mac="aabbccddee54",secondMac="aabbccddee55";
        if(!store.CreateAccount(foreignOwner,FixtureCredentials.LoginSecret))throw new InvalidDataException("source separate rename owner");
        var foreign=store.CreateCharacter(foreignOwner,"BusyName",0,0,1)??throw new InvalidDataException("source unique rename fixture");
        if(store.ChangeRoleFriend(foreign,"旧票名",true)==null)throw new InvalidDataException("source existing friend id a");
        foreign=Rows(db).Single(r=>r.Id==foreign.Id);
        if(store.ChangeRoleFriend(foreign,"旧币名",true)==null)throw new InvalidDataException("source existing friend id b");
        foreign=Rows(db).Single(r=>r.Id==foreign.Id);var foreignState=JsonNode.Parse(foreign.StateJson)!.AsObject();
        foreignState["character_rename"]=JsonSerializer.SerializeToNode(new RenameEntitlement(0,0,0,new(){["保留名"]=until,["到期名"]=expired}));Replace(store,foreign with{StateJson=foreignState.ToJsonString()});
        foreign=Rows(db).Single(r=>r.Id==foreign.Id);
        var before=World(db);var all=Rows(db);var accounts=JsonSerializer.SerializeToElement(Property(store,"Accounts"));
        var account=accounts.EnumerateArray().Single(x=>x.GetProperty("Id").GetString()==owner);var docs=Documents(db);var input=all.Single(r=>r.Id==a);
        var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();var game=new GameServer(fixture.Config,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
        var operations=new List<object>();long Now()=>DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();ushort seq=0;long attempts=0;
        byte[] Packet(ushort op,byte[] body,ushort? replay=null){
            var frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),op);BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);
            BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),replay??seq++);body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));return frame;
        }
        byte[] Count(byte[] body)=>BitConverter.GetBytes(body.Length).Concat(body).ToArray();
        byte[] Request(byte index,string oldName,string newName,byte reason=1,byte[]? padding=null)=>new[]{index}.Concat(Count(CharacterRenameRequest.Codec.GetBytes(oldName))).Concat(Count(CharacterRenameRequest.Codec.GetBytes(newName))).Concat(new[]{reason}).Concat(padding??[]).ToArray();
        async Task<byte[][]> ReadFrames(NetworkStream wire,int n){var frames=new List<byte[]>();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));for(int i=0;i<n;i++)frames.Add(await Wire.ReadServerFrameAsync(wire,timeout.Token));return frames.ToArray();}
        async Task<byte[][]> Exchange(NetworkStream wire,ushort op,byte[] body,int count,ushort? replay=null){
            byte[] request=Packet(op,body,replay);long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(request);var responses=await ReadFrames(wire,count);
            operations.Add(new{Kind="exchange",Request=request,Responses=responses,Now=now,Tick=tick});return responses;
        }
        async Task<TcpClient> Connect(string physicalMac){
            seq=0;byte[] body=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password=FixtureCredentials.LoginSecret,mac=physicalMac});
            using(var client=new TcpClient()){await client.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=client.GetStream();byte[] header=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(header);await wire.WriteAsync(body);using var response=new MemoryStream();await wire.CopyToAsync(response);operations.Add(new{Kind="http",Body=body,Response=response.ToArray(),Now=now,Tick=tick});}
            var tcp=new TcpClient();await tcp.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var stream=tcp.GetStream();
            operations.Add(new{Kind="connect",Responses=await ReadFrames(stream,1),Now=Now(),Tick=Environment.TickCount64});
            await Rename(stream,"unbound",Request(0,"旧票名","无权名"),false);
            byte[] early=Packet(8,[]);long earlyNow=Now(),earlyTick=Environment.TickCount64;await stream.WriteAsync(early);operations.Add(new{Kind="send",Request=early,Now=earlyNow,Tick=earlyTick});await Task.Delay(100);
            await Exchange(stream,585,new byte[8].Concat(Encoding.ASCII.GetBytes(physicalMac)).ToArray(),7);
            var mid=new List<byte>();byte[] name=Encoding.ASCII.GetBytes(owner);Wire.PutU32(mid,(uint)name.Length);mid.AddRange(name);mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);await Exchange(stream,1,mid.ToArray(),1);
            return tcp;
        }
        async Task Exit(NetworkStream wire){await Exchange(wire,3,[0],1);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(10));if(await wire.ReadAsync(new byte[1],timeout.Token)!=0)throw new InvalidDataException("source character rename C3 not retired");}
        async Task Restart(){auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();store=new CharStore(fixture.Config,log,dir);pending=new AuthPending();auth=new AuthHttpHost(store,log,pending);stop=new CancellationTokenSource();authLoop=auth.RunAsync(stop.Token);listener=new TcpListener(IPAddress.Loopback,0);listener.Start();game=new GameServer(fixture.Config,store,log,pending);gameLoop=game.RunAsync(listener,stop.Token);operations.Add(new{Kind="restart-host",Now=Now(),Tick=Environment.TickCount64});}
        void Checkpoint(string label){
            var w=World(db);if(Attempts(db)!=attempts)throw new InvalidDataException("source unexpected rename write "+label);
            if(Rows(db).Single(r=>r.Id==foreign.Id)!=foreign)throw new InvalidDataException("source foreign social raw row changed "+label);
            operations.Add(new{Kind="checkpoint",Label=label,w.Revision,w.Globals,Rows=Rows(db),Documents=Documents(db),Attempts=Attempts(db),Now=Now(),Tick=Environment.TickCount64});
        }
        async Task Rename(NetworkStream wire,string label,byte[] body,bool success,int changedId=0,bool rejectedSave=false)
        {
            var old=World(db);var rows=Rows(db);string oldDocs=JsonSerializer.Serialize(Documents(db));var expectedGlobals=JsonNode.Parse(old.Globals.GetRawText())!.AsObject();
            byte[] request=Packet(135,body);long now=Now(),tick=Environment.TickCount64;
            await wire.WriteAsync(request);var responses=await ReadFrames(wire,1);byte[] expected=success?[1]:[0,19,0];
            if(responses[0][0]!=1||BitConverter.ToUInt16(responses[0],1)!=135||!responses[0].AsSpan(16).SequenceEqual(expected))throw new InvalidDataException("source C135 result "+label);
            long afterMs=Now();var after=World(db);var next=Rows(db);long sample=0;string oldName="",newName="";
            if(rejectedSave)attempts++;
            if(changedId!=0){
                if(!success)throw new InvalidDataException("source changed rename must ACK");var oldRow=rows.Single(r=>r.Id==changedId);var newRow=next.Single(r=>r.Id==changedId);
                var decoded=CharacterRenameRequest.Read(body)??throw new InvalidDataException("source rename parser changed");oldName=decoded.OldName;newName=decoded.NewName;
                var initial=CharacterRenameRequest.State(oldRow);var actual=CharacterRenameRequest.State(newRow);sample=actual.NextAllowed-90L*86400;
                if(sample<now/1000||sample>afterMs/1000||afterMs/1000-now/1000>3||now/3600000!=sample/3600||oldRow.Name!=oldName||newRow.Name!=newName||actual.Source!=0||actual.Granted!=0)throw new InvalidDataException("source rename actual clock/target "+label);
                var retained=initial.Reserved.Where(v=>v.Value>sample).ToDictionary(v=>v.Key,v=>v.Value);retained[oldName]=sample+180L*86400;
                if(!retained.OrderBy(v=>v.Key).SequenceEqual(actual.Reserved.OrderBy(v=>v.Key)))throw new InvalidDataException("source exact 90/180-day reservations "+label);
                var original=JsonNode.Parse(oldRow.StateJson)!.AsObject();original.Remove("character_rename");var saved=JsonNode.Parse(newRow.StateJson)!.AsObject();saved.Remove("character_rename");
                if(!JsonNode.DeepEquals(original,saved)||(newRow with{Name=oldRow.Name,StateJson=oldRow.StateJson})!=oldRow)throw new InvalidDataException("source rename unrelated role fields changed "+label);
                if(!rows.Where(r=>r.Id!=changedId).SequenceEqual(next.Where(r=>r.Id!=changedId)))throw new InvalidDataException("source rename touched another row "+label);
            }else if(!rows.SequenceEqual(next))throw new InvalidDataException("source rejected/replayed rename changed physical roles "+label);
            if(after.Revision!=old.Revision+(changedId!=0?1:0)||!JsonNode.DeepEquals(expectedGlobals,JsonNode.Parse(after.Globals.GetRawText()))||oldDocs!=JsonSerializer.Serialize(Documents(db))||Attempts(db)!=attempts)
                throw new InvalidDataException("source rename exact world/roles/document transaction "+label);
            operations.Add(new{Kind="exchange",Label=label,Request=request,Responses=responses,TargetId=changedId,Sample=sample,OldName=oldName,NewName=newName,Success=success,RejectedSave=rejectedSave,Now=now,Tick=tick});
            Checkpoint(label);
        }
        void Fault(string kind,int id=0){
            if(kind=="off"){Sql(db,"DROP TRIGGER IF EXISTS character_rename_fault");operations.Add(new{Kind="fault-off",Now=Now(),Tick=Environment.TickCount64});return;}
            string table=kind=="world"?"cn100_world":"cn100_characters",condition=kind=="world"?"TRUE":$"NEW.character_id={id}";
            Sql(db,$"CREATE TRIGGER character_rename_fault BEFORE UPDATE ON {table} FOR EACH ROW BEGIN IF {condition} THEN INSERT INTO character_rename_attempts VALUES('attempt'); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='source rename persistence failure'; END IF; END");
            operations.Add(new{Kind="fault-on",Operation=kind,Id=id,Now=Now(),Tick=Environment.TickCount64});
        }
        async Task Available(NetworkStream wire,string name,bool yes){
            var p=(await Exchange(wire,684,Count(CharacterRenameRequest.Codec.GetBytes(name)),1))[0];byte[] response=yes?[1]:[0,1,0];if(p[0]!=1||BitConverter.ToUInt16(p,1)!=684||!p.AsSpan(16).SequenceEqual(response))throw new InvalidDataException("source rename name reservation "+name);Checkpoint("availability-"+name);
        }
        async Task Select(NetworkStream wire){
            ushort index=checked((ushort)store.ListCharacters(owner).FindIndex(r=>r.Id==a));byte[] request=Packet(4,BitConverter.GetBytes(index)).Concat(Packet(469,[])).ToArray();
            long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(request);var frames=new List<byte[]>();int barriers=0;using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));
            for(int i=0;i<600;i++){var p=await Wire.ReadServerFrameAsync(wire,timeout.Token);frames.Add(p);if(p[0]==0&&BitConverter.ToUInt16(p,1)==402&&++barriers==2)break;}
            if(barriers!=2||!frames.Any(p=>p[0]==1&&BitConverter.ToUInt16(p,1)==4&&p[16]==1))throw new InvalidDataException("source rename actual C4");
            operations.Add(new{Kind="exchange",Request=request,Responses=frames,Now=now,Tick=tick});Checkpoint("selected-renamed-role");
        }
        try{
            Sql(db,"CREATE TABLE character_rename_attempts (field VARCHAR(32)) ENGINE=MyISAM");operations.Add(new{Kind="audit-on",Now=Now(),Tick=Environment.TickCount64});Checkpoint("initial");
            using(var primary=await Connect(mac)){
                var wire=primary.GetStream();ushort primarySeq=seq;operations.Add(new{Kind="suspend-connection",Now=Now(),Tick=Environment.TickCount64});
                using(var stale=await Connect(secondMac)){
                    ushort staleSeq=seq;operations.Add(new{Kind="swap-connection",Now=Now(),Tick=Environment.TickCount64});seq=primarySeq;
                    byte[] item=Request(0,"旧票名","新票名"),cash=Request(1,"旧币名","新币名",2,new byte[15]);
                    Fault("role",a);await Rename(wire,"item-sql-failure",item,false,rejectedSave:true);Fault("off");await Rename(wire,"item-rename",item,true,a);
                    Fault("world");await Rename(wire,"item-replay",Request(0,"旧票名","新票名",1,new byte[2]),true);Fault("off");
                    primarySeq=seq;operations.Add(new{Kind="swap-connection",Now=Now(),Tick=Environment.TickCount64});seq=staleSeq;var oldWire=stale.GetStream();
                    await Rename(oldWire,"stale-roster",cash,false);await Exchange(oldWire,8,[],6);
                    Fault("world");await Rename(oldWire,"cash-sql-failure",cash,false,rejectedSave:true);Fault("off");await Rename(oldWire,"cash-retry",cash,true,b);await Exit(oldWire);
                }
                operations.Add(new{Kind="resume-connection",Now=Now(),Tick=Environment.TickCount64});seq=primarySeq;await Exchange(wire,8,[],6);
                await Rename(wire,"imported-forced",Request(2,"12_旧","到期名"),true,c);
                await Rename(wire,"cooldown-after-consumption",Request(2,"到期名","另一名"),false);
                foreach(var pair in new[]{("no-grant",Request(3,"普通角","另一名")),("future-grant",Request(4,"未来角","另一名")),("future-cooldown",Request(5,"冷却角","另一名")),("occupied-case",Request(6,"候改角","busyname")),("same-name",Request(6,"候改角","候改角")),("reserved-global",Request(6,"候改角","保留名")),("previous-old-reserved",Request(6,"候改角","旧票名")),("wrong-old",Request(6,"另名字","另一名")),("bad-index",Request(99,"候改角","另一名")),("leading-whitespace",Request(6,"候改角"," 另一名")),("inner-whitespace",Request(6,"候改角","另 一名")),("forbidden",Request(6,"候改角","另/一名")),("control",Request(6,"候改角","另\t一名")),("overlong",Request(6,"候改角","七个字符的名字")),("reason",Request(6,"候改角","另一名",3)),("padding",Request(6,"候改角","另一名",1,[1])),("too-much-padding",Request(6,"候改角","另一名",1,new byte[16])),("short",new byte[2])})await Rename(wire,pair.Item1,pair.Item2,false);
                await Available(wire,"旧票名",false);await Available(wire,"新票名",false);await Available(wire,"保留名",false);await Available(wire,"已过期",true);
                await Select(wire);await Rename(wire,"selected-wrong-phase",Request(6,"候改角","新候名"),false);
                await Exchange(wire,7,[],7);Checkpoint("return-roster");await Rename(wire,"post-C7-rename",Request(6,"候改角","新候名"),true,g);await Exit(wire);
            }
            await Restart();using(var fresh=await Connect(mac)){
                var wire=fresh.GetStream();Checkpoint("restart-renamed-roster");await Rename(wire,"restart-replay-rejected",Request(0,"旧票名","新票名"),false);await Available(wire,"旧币名",false);await Available(wire,"新币名",false);
                await Select(wire);await Exchange(wire,7,[],7);Checkpoint("restart-return");await Exit(wire);
            }
            if(attempts!=2||!store.RoleFriends(foreign).OrderBy(r=>r.Id).Select(r=>(r.Id,r.Name)).SequenceEqual(new[]{(Id:a,Name:"新票名"),(Id:b,Name:"新币名")}.OrderBy(x=>x.Id)))
                throw new InvalidDataException("source actual existing social ID resolves new names");
            Checkpoint("final");
        }finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();Sql(db,"DROP TRIGGER IF EXISTS character_rename_fault");Sql(db,"DROP TABLE IF EXISTS character_rename_attempts");}
        Console.WriteLine("CSHARP_CHARACTER_RENAME_TCP_SOURCE_PASS existing-item-cash-import=true stale-replay=true ninety-180-days=true actual-sql-faults=2 social-id-unchanged=true actual-http-tcp=true fresh-host=true");
        return new{TargetId=a,SecondId=b,ImportedId=c,ForeignId=foreign.Id,Account=account,AllAccounts=accounts,AllCharacters=all,Input=input,InputRevision=before.Revision,InputGlobals=before.Globals,InputRoster=all.Where(r=>r.AccountId==owner).OrderBy(r=>r.Slot).ToArray(),DocumentsBefore=docs,Operations=operations,Final=Rows(db).Single(r=>r.Id==a),AfterRows=Rows(db),AfterRevision=World(db).Revision,AfterGlobals=World(db).Globals,DocumentsAfter=Documents(db)};
    }
}
