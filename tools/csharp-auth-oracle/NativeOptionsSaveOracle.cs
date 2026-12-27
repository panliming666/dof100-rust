using System.Reflection;
using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeOptionsSaveOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private static object File(CharStore store)=>typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;
    private static object Property(CharStore store,string name)=>File(store).GetType().GetProperty(name)!.GetValue(File(store))!;
    private static void Replace(CharStore store,CharRow row){var next=File(store).GetType().GetMethod("StageRoster")!.Invoke(File(store),null)!;next.GetType().GetProperty("Characters")!.SetValue(next,((List<CharRow>)Property(store,"Characters")).Select(role=>role.Id==row.Id?row:role).ToList());typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);}
    private static CharRow[] Rows(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value",c);using var r=cmd.ExecuteReader();var rows=new List<CharRow>();while(r.Read())rows.Add(JsonSerializer.Deserialize<CharRow>(r.GetString(0))!);return rows.ToArray();}
    private static (long Revision,JsonElement Globals) World(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",c);using var r=cmd.ExecuteReader();if(!r.Read())throw new InvalidDataException("native C4 fault world absent");return(r.GetInt64(0),JsonSerializer.Deserialize<JsonElement>(r.GetString(1)));}
    private static object[] Documents(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",c);using var r=cmd.ExecuteReader();var rows=new List<object>();while(r.Read())rows.Add(new{Key=r.GetString(0),Revision=r.GetInt64(1),Payload=JsonSerializer.Deserialize<JsonElement>(r.GetString(2))});return rows.ToArray();}
    private static void Sql(string db,string query){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand(query,c);cmd.ExecuteNonQuery();}
    private static long Attempts(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT COUNT(*) FROM native_options_attempts",c);return Convert.ToInt64(cmd.ExecuteScalar());}
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype)
    {
        string dir=Path.Combine(output,"native-options-save-preview");var fixture=NativeGameOracle.PreviewStore(connection,log,dir);var store=fixture.Store;string db=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
        var first=NativeSelectionMutationsOracle.Seed(store,prototype,0);int a=first.Id;string owner=first.AccountId;
        int slot=Enumerable.Range(0,16).First(i=>!store.ListCharacters(owner).Any(r=>r.Slot==i));
        var second=store.CreateCharacter(owner,"设置乙",0,slot,1)??throw new InvalidDataException("source second ordinary settings role");
        int b=second.Id;Replace(store,first with{Id=b,Slot=second.Slot,Name=second.Name});
        // Warm both legal ordinary roles through the original entry flow so
        // the option command witnesses never depend on a random initial Arad.
        var prime=new GameServer(fixture.Config,store,log,new AuthPending());
        foreach(int id in new[]{a,b}){
            using var memory=new MemoryStream();var session=new GameSession{Authed=true,Account=owner,Roster=store.ListCharacters(owner),Phase="Roster",Stream=memory,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};ushort index=checked((ushort)session.Roster.FindIndex(r=>r.Id==id));
            await(Task)typeof(GameServer).GetMethod("DispatchAsync",Private)!.Invoke(prime,[memory,session,"native-settings-account-prime",(ushort)4,BitConverter.GetBytes(index)])!;
            await(Task)typeof(GameServer).GetMethod("CompleteInitialTownAppearanceAsync",Private)!.Invoke(prime,[memory,session,(ushort)4,BitConverter.GetBytes(index)])!;
            session.Stream=null;typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(prime,[session]);
            var row=Rows(db).Single(r=>r.Id==id);var state=JsonNode.Parse(row.StateJson)!.AsObject();state["town_rest_seconds"]=0;state["level100_highest_mail_sent"]=true;Replace(store,row with{StateJson=state.ToJsonString()});
        }
        // Actual already-owned original story setting. C198/C439 must not
        // overwrite that separate field.
        if(store.ReadNativeOptions(owner).Character(a).StoryLevel==0&&!store.SaveNativeOptions(owner,a,1438,BitConverter.GetBytes(1u)))throw new InvalidDataException("source existing story setting");
        const string foreignOwner="options_other",mac="aabbccddee80",foreignMac="aabbccddee81";
        if(!store.CreateAccount(foreignOwner,"tcp-test-only")||store.CreateCharacter(foreignOwner,"设置旁角",0,0,1)==null)throw new InvalidDataException("source genuine separate settings account");
        var before=World(db);var all=Rows(db);var accounts=JsonSerializer.SerializeToElement(Property(store,"Accounts"));var account=accounts.EnumerateArray().Single(x=>x.GetProperty("Id").GetString()==owner);var docs=Documents(db);var input=all.Single(r=>r.Id==a);
        var oldGlobals=JsonNode.Parse(before.Globals.GetRawText())!.AsObject();
        if(oldGlobals["AccountCera"]![foreignOwner]!=null||all.Where(r=>r.AccountId==foreignOwner).Any(r=>JsonNode.Parse(r.StateJson)!["cera"]!.GetValue<int>()!=0))throw new InvalidDataException("source initial separate missing zero ledger");
        uint initialStory=store.ReadNativeOptions(owner).Character(a).StoryLevel;if(store.ReadNativeOptions(owner).Flags!=0)throw new InvalidDataException("source ordinary initial zero option flags fixture");
        Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
        byte[] Main(int salt){var x=new byte[394];for(int i=0;i<x.Length;i++)x[i]=(byte)((i*7+salt)&255);BinaryPrimitives.WriteUInt16LittleEndian(x.AsSpan(6),3);BinaryPrimitives.WriteUInt16LittleEndian(x.AsSpan(82),2);return x;}
        byte[] Page(byte salt,byte trailing){var x=Enumerable.Repeat(trailing,300).ToArray();for(int i=0;i<5;i++){x[i*60]=(byte)(salt+i);x[i*60+1]=(byte)'!';x[i*60+2]=0;}return x;}
        byte[] CanonicalPage(byte[] x){var page=new byte[300];for(int i=0;i<5;i++){int p=i*60;int n=Array.IndexOf(x,(byte)0,p,60);if(n<0)throw new InvalidDataException("source fixture phrase terminator");Array.Copy(x,p,page,p,n-p);}return page;}
        byte[] Count(byte[] body,int? declared=null)=>BitConverter.GetBytes(declared??body.Length).Concat(body).ToArray();
        byte[] Phrase(byte index,byte[] body)=>new[]{index}.Concat(Count(body)).ToArray();
        byte[] valuesA=Enumerable.Range(0,512).Select(i=>(byte)((i*3+17)&255)).ToArray(),valuesB=Enumerable.Range(0,512).Select(i=>(byte)((255-i*5)&255)).ToArray();
        byte[] bindingA=Encoding.GetEncoding(54936).GetBytes("攻击\t+35\nJump\t-123\r\nLongKey\t 99999999999999999999 \n"),bindingA2=Encoding.ASCII.GetBytes("Other\t42\n"),bindingB=Encoding.ASCII.GetBytes("Jump\t -9 \r\nB\t7\n");
        byte[] mainA=Main(11),mainB=Main(37),mainC=Main(53),pageA=Page((byte)'A',0x44),pageB=Page((byte)'K',0x66);
        if(store.ReadNativeOptions(owner).Main is {} initialMain && initialMain.SequenceEqual(mainA))throw new InvalidDataException("source first changed Main must differ");
        var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();var game=new GameServer(fixture.Config,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
        var operations=new List<object>();long Now()=>DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();ushort seq=0;long attempts=0;
        byte[] Packet(ushort op,byte[] body){var frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),op);BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),seq++);body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));return frame;}
        async Task<byte[][]> ReadFrames(NetworkStream wire,int n){var frames=new List<byte[]>();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));for(int i=0;i<n;i++)frames.Add(await Wire.ReadServerFrameAsync(wire,timeout.Token));return frames.ToArray();}
        async Task<byte[][]> Exchange(NetworkStream wire,ushort op,byte[] body,int count){byte[] request=Packet(op,body);long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(request);var responses=await ReadFrames(wire,count);operations.Add(new{Kind="exchange",Request=request,Responses=responses,Now=now,Tick=tick});return responses;}
        JsonObject FreshAccount()=>new(){["Main"]=null,["FirstPage"]=null,["SecondPage"]=null,["Flags"]=0u,["Characters"]=null};
        JsonObject FreshCharacter()=>new(){["Values"]=null,["Bindings"]=null,["StoryLevel"]=0u};
        JsonObject OptionAccount(JsonNode root,string who){
            if(root["NativeOptions"] is not JsonObject map){map=new JsonObject();root["NativeOptions"]=map;}
            if(map[who] is not JsonObject value){value=FreshAccount();map[who]=value;}
            return value;
        }
        JsonObject OptionCharacter(JsonObject record,int id){
            if(record["Characters"] is not JsonObject chars){chars=new JsonObject();record["Characters"]=chars;}
            if(chars[id.ToString()] is not JsonObject value){value=FreshCharacter();chars[id.ToString()]=value;}
            return value;
        }
        void Checkpoint(string label){var w=World(db);if(Attempts(db)!=attempts)throw new InvalidDataException("source settings unexpected persistence attempt "+label);operations.Add(new{Kind="checkpoint",Label=label,w.Revision,w.Globals,Rows=Rows(db),Documents=Documents(db),Attempts=Attempts(db),Now=Now(),Tick=Environment.TickCount64});}
        void Fault(bool on){
            if(on)Sql(db,"CREATE TRIGGER native_options_fault BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN INSERT INTO native_options_attempts VALUES('attempt'); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='source native settings save failure'; END");
            else Sql(db,"DROP TRIGGER IF EXISTS native_options_fault");
            operations.Add(new{Kind=on?"fault-on":"fault-off",Now=Now(),Tick=Environment.TickCount64});
        }
        string InvalidBindings="快捷键设置未完整收到，已保留上次设置。请重新保存。",FailedSave="游戏设置未能保存，已保留上次设置，请稍后重新保存。";
        byte[] Feedback(string text,byte kind){byte[] data=Encoding.GetEncoding(54936).GetBytes(text);return new[]{kind}.Concat(Count(data)).ToArray();}
        async Task Command(NetworkStream wire,string who,string label,ushort op,byte[] body,Action<JsonObject>? changed=null,string response="silent",bool rejectedSave=false,byte[]? binding=null,byte[]? prefix=null){
            var old=World(db);var rows=Rows(db);string oldDocs=JsonSerializer.Serialize(Documents(db));var expected=JsonNode.Parse(old.Globals.GetRawText())!.AsObject();
            if(changed!=null){
                changed(OptionAccount(expected,who));
                if(expected["AccountCera"]![foreignOwner]==null)expected["AccountCera"]![foreignOwner]=0;
            }
            byte[] request=(prefix??[]).Concat(Packet(op,body)).Concat(Packet(469,[])).ToArray();
            long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(request);var frames=new List<byte[]>();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));
            for(int i=0;i<50;i++){var frame=await Wire.ReadServerFrameAsync(wire,timeout.Token);frames.Add(frame);if(frame[0]==0&&BitConverter.ToUInt16(frame,1)==402)break;}
            if(frames.Count==0||frames[^1][0]!=0||BitConverter.ToUInt16(frames[^1],1)!=402)throw new InvalidDataException("source settings no completion barrier "+label);
            if(response=="silent"&&frames.Count!=1)throw new InvalidDataException("source settings expected silence "+label);
            if(response=="binding"&&(frames.Count!=2||frames[0][0]!=0||BitConverter.ToUInt16(frames[0],1)!=440||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0}.Concat(Count(binding!)).ToArray())))throw new InvalidDataException("source committed binding N440 "+label);
            if(response is "invalid-binding" or "save-failed"){
                string text=response=="invalid-binding"?InvalidBindings:FailedSave;
                if(frames.Count!=3||frames[0][0]!=0||frames[1][0]!=0||BitConverter.ToUInt16(frames[0],1)!=488||BitConverter.ToUInt16(frames[1],1)!=488||!frames[0].AsSpan(16).SequenceEqual(Feedback(text,2))||!frames[1].AsSpan(16).SequenceEqual(Feedback(text,3)))throw new InvalidDataException("source settings original feedback "+label);
            }
            operations.Add(new{Kind="exchange",Request=request,Responses=frames,OptionCase=label,Opcode=op,Changed=changed!=null,ResponseKind=response,RejectedSave=rejectedSave,Now=now,Tick=tick});
            if(rejectedSave)attempts++;
            var after=World(db);if(after.Revision!=old.Revision+(changed!=null?1:0)||!JsonNode.DeepEquals(expected,JsonNode.Parse(after.Globals.GetRawText()))||!rows.SequenceEqual(Rows(db))||oldDocs!=JsonSerializer.Serialize(Documents(db))||Attempts(db)!=attempts)
                throw new InvalidDataException("source settings exact world/roles/doc boundary "+label);
            Checkpoint(label);
        }
        byte[] ExpectedAccount(string who){
            var saved=store.ReadNativeOptions(who);byte[] main=saved.Main is {Length:394} m&&(BinaryPrimitives.ReadUInt16LittleEndian(m.AsSpan(6)) is <=3 or 0x7fff)&&(BinaryPrimitives.ReadUInt16LittleEndian(m.AsSpan(82)) is <=2 or 0x7fff)?m:Enumerable.Range(0,197).SelectMany(_=>new byte[]{255,127}).ToArray();
            byte[] PageOrDefault(byte[]? input)=>input is {Length:300}&&Enumerable.Range(0,5).All(i=>Array.IndexOf(input,(byte)0,i*60,60)>=0)?CanonicalPage(input):new byte[300];
            return Count(main).Concat(Count(PageOrDefault(saved.FirstPage))).Concat(Count(PageOrDefault(saved.SecondPage))).Concat(BitConverter.GetBytes(saved.Flags)).ToArray();
        }
        async Task Roster(NetworkStream wire,string who,bool first){
            var frames=await Exchange(wire,8,[],first?7:6);var options=frames.Where(p=>p[0]==0&&BitConverter.ToUInt16(p,1)==173).ToArray();
            if(first?(options.Length!=1||!options[0].AsSpan(16).SequenceEqual(ExpectedAccount(who))):options.Length!=0)throw new InvalidDataException("source N173 account isolation/once "+who);
        }
        async Task<TcpClient> Connect(string who,string physicalMac,string label){
            seq=0;byte[] body=JsonSerializer.SerializeToUtf8Bytes(new{account=who,password="tcp-test-only",mac=physicalMac});
            using(var client=new TcpClient()){await client.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=client.GetStream();byte[] header=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(header);await wire.WriteAsync(body);using var response=new MemoryStream();await wire.CopyToAsync(response);operations.Add(new{Kind="http",Body=body,Response=response.ToArray(),Now=now,Tick=tick});}
            var tcp=new TcpClient();await tcp.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var stream=tcp.GetStream();operations.Add(new{Kind="connect",Responses=await ReadFrames(stream,1),Now=Now(),Tick=Environment.TickCount64});
            Fault(true);
            await Command(stream,who,label+"-unauth-main",197,Count(mainA));
            await Command(stream,who,label+"-bound-not-sent-main",197,Count(mainA),prefix:Packet(585,new byte[8].Concat(Encoding.ASCII.GetBytes(physicalMac)).ToArray()));
            await Command(stream,who,label+"-bound-not-sent-page",368,Phrase(0,pageA));await Command(stream,who,label+"-bound-not-sent-flag",1932,[0,1]);await Command(stream,who,label+"-unselected-keys-before-list",198,Count(bindingA));await Command(stream,who,label+"-unselected-values-before-list",439,Count(valuesA));Fault(false);
            await Roster(stream,who,true);
            var mid=new List<byte>();byte[] accountName=Encoding.ASCII.GetBytes(who);Wire.PutU32(mid,(uint)accountName.Length);mid.AddRange(accountName);mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);await Exchange(stream,1,mid.ToArray(),1);return tcp;
        }
        async Task Select(NetworkStream wire,int id){
            ushort index=checked((ushort)store.ListCharacters(owner).FindIndex(r=>r.Id==id));byte[] request=Packet(4,BitConverter.GetBytes(index)).Concat(Packet(469,[])).ToArray();
            long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(request);var frames=new List<byte[]>();int barriers=0;using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));
            for(int i=0;i<600;i++){var p=await Wire.ReadServerFrameAsync(wire,timeout.Token);frames.Add(p);if(p[0]==0&&BitConverter.ToUInt16(p,1)==402&&++barriers==2)break;}
            if(barriers!=2||!frames.Any(p=>p[0]==1&&BitConverter.ToUInt16(p,1)==4&&p[16]==1))throw new InvalidDataException("source settings actual C4");
            var saved=store.ReadNativeOptions(owner).Character(id);
            byte[] expectedValues=saved.Values is {Length:512} v?Count(v):S100LogBytes.Select376.ToArray();
            byte[] expectedBinding=saved.Bindings is {Length:>0 and <1400} k&&!k.Contains((byte)0)?new byte[]{0}.Concat(Count(k)).ToArray():S100LogBytes.Select440.ToArray();expectedBinding[0]=0;
            if(!frames.Single(p=>p[0]==0&&BitConverter.ToUInt16(p,1)==376).AsSpan(16).SequenceEqual(expectedValues)||!frames.Single(p=>p[0]==0&&BitConverter.ToUInt16(p,1)==440).AsSpan(16).SequenceEqual(expectedBinding))throw new InvalidDataException("source per-character values/bindings "+id);
            operations.Add(new{Kind="exchange",Request=request,Responses=frames,Now=now,Tick=tick});Checkpoint("selected-role-"+id);
        }
        async Task Exit(NetworkStream wire){await Exchange(wire,3,[0],1);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(10));if(await wire.ReadAsync(new byte[1],timeout.Token)!=0)throw new InvalidDataException("source settings C3 not retired");}
        async Task Return(NetworkStream wire){await Exchange(wire,7,[],7);Checkpoint("returned-roster");}
        async Task Restart(){auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();store=new CharStore(fixture.Config,log,dir);pending=new AuthPending();auth=new AuthHttpHost(store,log,pending);stop=new CancellationTokenSource();authLoop=auth.RunAsync(stop.Token);listener=new TcpListener(IPAddress.Loopback,0);listener.Start();game=new GameServer(fixture.Config,store,log,pending);gameLoop=game.RunAsync(listener,stop.Token);operations.Add(new{Kind="restart-host",Now=Now(),Tick=Environment.TickCount64});}
        try{
            Sql(db,"CREATE TABLE native_options_attempts (field VARCHAR(32)) ENGINE=MyISAM");operations.Add(new{Kind="audit-on",Now=Now(),Tick=Environment.TickCount64});Checkpoint("initial");
            using(var primary=await Connect(owner,mac,"primary")){
                var wire=primary.GetStream();
                Fault(true);
                await Command(wire,owner,"roster-unselected-values",439,Count(valuesA));await Command(wire,owner,"roster-unselected-keys",198,Count(bindingA));
                await Command(wire,owner,"main-short",197,Count(new byte[393]));var bad=mainA.ToArray();bad[82]=3;await Command(wire,owner,"main-illegal-texture",197,Count(bad));bad=mainA.ToArray();bad[6]=4;await Command(wire,owner,"main-illegal-effects",197,Count(bad));await Command(wire,owner,"main-count-mismatch",197,Count(mainA,393));
                await Command(wire,owner,"page-illegal-index",368,Phrase(2,pageA));await Command(wire,owner,"page-no-terminator",368,Phrase(0,Enumerable.Repeat((byte)0x11,300).ToArray()));await Command(wire,owner,"page-short",368,Phrase(0,new byte[299]));
                await Command(wire,owner,"flags-illegal-index",1932,[2,1]);await Command(wire,owner,"flags-illegal-value",1932,[0,2]);await Command(wire,owner,"flags-extra-byte",1932,[0,1,0]);Fault(false);
                await Command(wire,owner,"roster-main",197,Count(mainA),v=>v["Main"]=Convert.ToBase64String(mainA));
                await Command(wire,owner,"roster-first-phrase-page",368,Phrase(0,pageA),v=>v["FirstPage"]=Convert.ToBase64String(CanonicalPage(pageA)));
                await Command(wire,owner,"roster-second-phrase-page",368,Phrase(1,pageB),v=>v["SecondPage"]=Convert.ToBase64String(CanonicalPage(pageB)));
                await Command(wire,owner,"roster-flag0",1932,[0,1],v=>v["Flags"]=0x00010001u);
                await Command(wire,owner,"roster-flag1",1932,[1,0],v=>v["Flags"]=0x00030001u);
                Fault(true);
                await Command(wire,owner,"duplicate-main",197,Count(mainA));await Command(wire,owner,"duplicate-canonical-page",368,Phrase(0,Page((byte)'A',0x99)));await Command(wire,owner,"duplicate-flag",1932,[1,0]);
                await Command(wire,owner,"roster-main-sql-failure",197,Count(mainB),rejectedSave:true);Fault(false);
                await Command(wire,owner,"roster-main-retry",197,Count(mainB),v=>v["Main"]=Convert.ToBase64String(mainB));
                await Roster(wire,owner,false);Checkpoint("same-roster-N173-once");
                await Select(wire,a);
                await Command(wire,owner,"a-values",439,Count(valuesA),v=>OptionCharacter(v,a)["Values"]=Convert.ToBase64String(valuesA));
                await Command(wire,owner,"a-binding",198,Count(bindingA),v=>OptionCharacter(v,a)["Bindings"]=Convert.ToBase64String(bindingA),"binding",binding:bindingA);
                Fault(true);
                await Command(wire,owner,"a-values-duplicate",439,Count(valuesA));await Command(wire,owner,"a-binding-duplicate",198,Count(bindingA));
                await Command(wire,owner,"a-values-short",439,Count(new byte[511]));
                foreach(var badBinding in new[]{Encoding.ASCII.GetBytes("Jump\t1"),Encoding.ASCII.GetBytes("Jump\t\t1\n"),Encoding.ASCII.GetBytes("Jump\t+\n"),Encoding.ASCII.GetBytes("Jump\t3.2\n"),Encoding.ASCII.GetBytes("Jump\t1\0\n"),Enumerable.Repeat((byte)'a',1400).ToArray()})
                    await Command(wire,owner,"invalid-binding-"+Convert.ToHexString(badBinding.Take(8).ToArray()),198,Count(badBinding),response:"invalid-binding");
                await Command(wire,owner,"invalid-binding-count",198,Count(bindingA,1),response:"invalid-binding");
                await Command(wire,owner,"a-binding-sql-failure",198,Count(bindingA2),response:"save-failed",rejectedSave:true);
                await Command(wire,owner,"a-values-sql-failure",439,Count(valuesB),response:"save-failed",rejectedSave:true);
                await Command(wire,owner,"selected-main-sql-failure",197,Count(mainC),response:"save-failed",rejectedSave:true);Fault(false);
                await Command(wire,owner,"a-binding-retry",198,Count(bindingA2),v=>OptionCharacter(v,a)["Bindings"]=Convert.ToBase64String(bindingA2),"binding",binding:bindingA2);
                await Command(wire,owner,"selected-main-retry",197,Count(mainC),v=>v["Main"]=Convert.ToBase64String(mainC));
                await Command(wire,owner,"selected-flag0-off",1932,[0,0],v=>v["Flags"]=0x00030000u);
                await Return(wire);await Select(wire,b);
                await Command(wire,owner,"b-values",439,Count(valuesB),v=>OptionCharacter(v,b)["Values"]=Convert.ToBase64String(valuesB));
                await Command(wire,owner,"b-binding",198,Count(bindingB),v=>OptionCharacter(v,b)["Bindings"]=Convert.ToBase64String(bindingB),"binding",binding:bindingB);
                await Return(wire);await Select(wire,a);await Return(wire);await Exit(wire);
            }
            using(var foreign=await Connect(foreignOwner,foreignMac,"foreign")){
                await Command(foreign.GetStream(),foreignOwner,"foreign-own-flag",1932,[1,1],v=>v["Flags"]=0x00020002u);await Exit(foreign.GetStream());
            }
            await Restart();
            using(var fresh=await Connect(owner,mac,"fresh")){
                var wire=fresh.GetStream();await Select(wire,a);await Return(wire);await Select(wire,b);await Return(wire);await Exit(wire);
            }
            if(store.ReadNativeOptions(owner).Character(a).StoryLevel!=initialStory||store.ReadNativeOptions(owner).Character(a).Values?.SequenceEqual(valuesA)!=true||store.ReadNativeOptions(owner).Character(a).Bindings?.SequenceEqual(bindingA2)!=true||store.ReadNativeOptions(owner).Character(b).Values?.SequenceEqual(valuesB)!=true||store.ReadNativeOptions(owner).Character(b).Bindings?.SequenceEqual(bindingB)!=true||store.ReadNativeOptions(foreignOwner).Flags!=0x00020002u)
                throw new InvalidDataException("source final isolated account and role settings");
            if(attempts!=4)throw new InvalidDataException("source four actual settings SQL failures");Checkpoint("final");
        }finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();Sql(db,"DROP TRIGGER IF EXISTS native_options_fault");Sql(db,"DROP TABLE IF EXISTS native_options_attempts");}
        Console.WriteLine("CSHARP_NATIVE_OPTIONS_SAVE_TCP_SOURCE_PASS five-opcodes=true account-role-isolation=true complete-binding=true canonical-phrase=true actual-sql-failures=4 repeated-silent=true fresh-host=true actual-http-tcp=true");
        return new{TargetId=a,SecondId=b,ForeignOwner=foreignOwner,InitialStoryLevel=initialStory,Account=account,AllAccounts=accounts,AllCharacters=all,Input=input,InputRevision=before.Revision,InputGlobals=before.Globals,InputRoster=all.Where(r=>r.AccountId==owner).OrderBy(r=>r.Slot).ToArray(),DocumentsBefore=docs,Operations=operations,Final=Rows(db).Single(r=>r.Id==a),AfterRows=Rows(db),AfterRevision=World(db).Revision,AfterGlobals=World(db).Globals,DocumentsAfter=Documents(db)};
    }
}
