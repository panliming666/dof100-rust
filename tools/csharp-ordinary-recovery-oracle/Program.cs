using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
string Required(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidDataException("Missing isolated test environment");
bool Temporary(string value,string prefix,int count)=>value.StartsWith(prefix)&&value.Length==prefix.Length+count&&value[prefix.Length..].All(c=>c is >= '0' and <= '9' or >= 'a' and <= 'f');
if(args.Length==2&&args[0]=="--ordinary-quality-window-native"){await OrdinaryQualityWindowSource.Run(args[1]);return;}
if(args.Length==2&&args[0]=="--ordinary-extractor-window-native"){await OrdinaryExtractorWindowSource.Run(args[1]);return;}
if(args.Length!=1||Required("SOURCE_COMMIT")!=Pin)throw new InvalidDataException("Pinned source required");
if(args[0]=="--ordinary-quality-window-source"){await OrdinaryQualityWindowSource.Run();return;}
if(args[0]=="--ordinary-extractor-window-source"){await OrdinaryExtractorWindowSource.Run();return;}
// Original metadata observation only. Keep is a stored cooldown flag,
// not permission to activate, acquire, or apply a future combat effect.
// Detached UTC arithmetic observation of two fixed ordinary alchemy
// cooldown rules. No item use, title, reward, character or store is called.
if(args[0]=="--ordinary-alchemy-kept-cooldown-pure"){
    void Need(bool yes){if(!yes)throw new InvalidDataException("Detached alchemy cooldown mismatch");}
    const long now=1800000000000;
    long? Observe(JsonNode? saved, int key, int delay){
        if(saved!=null&&saved is not JsonObject)return null;
        var value=(saved as JsonObject)?[key.ToString()];
        // The original Keep branch uses this exact JsonValue/Int64
        // comparison; this observes only the candidate deadline.
        if(value!=null&&(value is not JsonValue number||
            !number.TryGetValue<long>(out long until)||until>now))return null;
        return now+delay;
    }
    int accepted=0,rejected=0,isolated=0;
    foreach(var (item,key,delay,other) in new (long,int,int,int)[]{(2600020,354,1200000,88),(2600027,88,600000,354)}){
        Need(RegularPotions.Items.TryGetValue(item,out var rule)&&rule.Level==1&&rule.Keep&&
             rule.Key==key&&rule.Delay==delay&&!RegularPotions.RequiresSeparateAction(item)&&
             CharStore.CategoryRange(item)==(65,120));
        foreach(var (saved,ok) in new (JsonNode?,bool)[]{
            (null,true),(new JsonObject(),true),(new JsonObject{[key.ToString()]=null},true),
            (new JsonObject{[key.ToString()]=now-1},true),(new JsonObject{[key.ToString()]=now},true),
            (new JsonObject{[key.ToString()]=now+1},false),(new JsonObject{[key.ToString()]="1800000000000"},false),
            (new JsonObject{[key.ToString()]=1.5},false),(new JsonObject{[key.ToString()]=new JsonObject()},false),
            (new JsonArray(),false)
        }){
            var prior=saved?.DeepClone();
            Need(Observe(saved,key,delay)==(ok?now+delay:(long?)null)&&JsonNode.DeepEquals(saved,prior));
            if(ok)accepted++;else rejected++;
        }
        var independent=new JsonObject{[other.ToString()]=now+1200000};
        var copy=independent.DeepClone();
        Need(Observe(independent,key,delay)==now+delay&&JsonNode.DeepEquals(independent,copy));
        isolated++;
    }
    Need(accepted==10&&rejected==10&&isolated==2);
    Console.WriteLine("CSHARP_ORDINARY_ALCHEMY_KEPT_COOLDOWN_PASS templates=2 accepted=10 rejected=10 isolated=2 durations-ms=1200000,600000 writes=0");
    return;
}

if(args[0]=="--keep-rules-only"){
    var regular=RegularPotions.Items.ToArray();
    var kept=regular.Where(p=>p.Value.Keep).ToArray();
    var named=new HashSet<long>{SummerFruit.Elixir,SummerFruit.EpicElixir};
    int titles=kept.Count(p=>p.Value.Title!=0||p.Value.Second!=0);
    int namedEffects=kept.Count(p=>named.Contains(p.Key));
    int remaining=kept.Count(p=>p.Value.Title==0&&p.Value.Second==0&&!named.Contains(p.Key));
    int bagCategory=kept.Count(p=>CharStore.CategoryRange(p.Key).Start==65);
    int separate=kept.Count(p=>RegularPotions.RequiresSeparateAction(p.Key));
    if(regular.Length!=83||kept.Length!=6||titles!=3||named.Count!=2||namedEffects!=2||
        remaining!=1||separate!=0||kept.Any(p=>p.Value.Delay<=0||p.Value.Level<=0)||
        kept.Any(p=>named.Contains(p.Key)&&(p.Value.Title!=0||p.Value.Second!=0)))
        throw new InvalidDataException("Pinned Keep classification changed");
    // The residual classification is not proof of a legal ordinary use or
    // of a reward effect. No row is constructed and no effect is invoked.
    Console.WriteLine($"CSHARP_REGULAR_POTION_KEEP_RULES_PASS regular={regular.Length} keep={kept.Length} title-linked={titles} explicit-effect={namedEffects} residual={remaining} category65={bagCategory} separate={separate} commits=0");
    return;
}
// This branch executes before any database, socket, fixture or credential
// setup. It reads only static metadata from the pinned source assembly.
if(args[0]=="--rules-only"){
    Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
    ulong Fold(ulong hash,uint field){
        for(int i=0;i<4;i++){hash=unchecked((hash^((field>>(8*i))&255u))*0x100000001b3UL);}
        return hash;
    }
    ulong allHash=0xcbf29ce484222325UL,separateHash=0xcbf29ce484222325UL;
    var regular=RegularPotions.Items.OrderBy(p=>p.Key).ToArray();
    var special=(HashSet<long>?)typeof(RegularPotions).GetField("SpecialSupplies",BindingFlags.Static|BindingFlags.NonPublic)?.GetValue(null)
        ??throw new InvalidDataException("Pinned pure separate-action metadata missing");
    long[] explicitSeparate=[2600010,2600014,2600017,2600025,2600026,10092741,10092764,490701707,2749064,2680443,2680728,2680784];
    var separate=special.Concat(explicitSeparate).Distinct().Order().ToArray();
    foreach(var (item,rule) in regular){
        if(RegularPotions.RequiresSeparateAction(item))throw new InvalidDataException("Source regular/separate overlap");
        foreach(uint v in new uint[]{checked((uint)item),checked((uint)rule.Level),checked((uint)rule.Delay),unchecked((uint)rule.Key),rule.Keep?1u:0u,rule.Title,rule.Second})
            allHash=Fold(allHash,v);
    }
    foreach(long item in separate){
        if(!RegularPotions.RequiresSeparateAction(item)||RegularPotions.Items.ContainsKey(item))
            throw new InvalidDataException("Source separate/regular predicate mismatch");
        separateHash=Fold(separateHash,checked((uint)item));
    }
    var stack=typeof(CharStore).GetMethod("StackCapacity",BindingFlags.Static|BindingFlags.NonPublic,null,[typeof(long)],null)
        ??throw new InvalidDataException("Pinned pure stack classification missing");
    foreach(var (item,minimum,group) in new (long,int,int)[]{(8474,1,0),(1107,6,0),(1113,6,1),(8,1,2)}){
        if(!RegularPotions.Items.TryGetValue(item,out var rule)||rule.Level!=minimum||rule.Delay!=10000||rule.Key!=group||rule.Keep||rule.Title!=0||rule.Second!=0||
           CharStore.CategoryRange(item).Start!=65||CharStore.SeparateCopies(item)||(long)stack.Invoke(null,[item])! != int.MaxValue)
            throw new InvalidDataException("Pinned ordinary recovery rule changed");
    }
    if(regular.Length!=83||separate.Length!=93||allHash!=0x044067757bf506f1UL||separateHash!=0x2e529229cc88b165UL)
        throw new InvalidDataException("Pinned aggregate rule metadata changed");
    Console.WriteLine($"CSHARP_REGULAR_POTION_RULES_PASS ordinary=4 regular={regular.Length} separate={separate.Length} aggregate={allHash:x16}/{separateHash:x16}");
    return;
}

bool remyOnly=Environment.GetEnvironmentVariable("CN100_REMY_ONLY")=="1";
if(Environment.GetEnvironmentVariable("CN100_REMY_ONLY")!=null&&!remyOnly)
    throw new InvalidDataException("Explicit ordinary remy scope");
if(remyOnly){
    Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
    var cap=typeof(CharStore).GetMethod("StackCapacity",BindingFlags.Static|BindingFlags.NonPublic,null,[typeof(long)],null)!;
    if(!RegularPotions.Items.TryGetValue(2660671,out var remy)||remy.Level!=1||remy.Delay!=10000||
       remy.Key!=2||remy.Keep||remy.Title!=0||remy.Second!=0||RegularPotions.RequiresSeparateAction(2660671)||
       JourneySupplies.Journey(2660671)||JourneySupplies.Shop(2660671)||FestivalSupplies.EventOf(2660671)!=0||
       CharStore.VoucherDays(2660671)!=0||CharStore.CategoryRange(2660671).Start!=65||
       CharStore.SeparateCopies(2660671)||(long)cap.Invoke(null,[2660671L])! != int.MaxValue)
        throw new InvalidDataException("Original permanent normal Remy source rule");
    if(args[0]=="--remy-rules-only"){Console.WriteLine("CSHARP_ORDINARY_REMY_RULE_PASS level=1 delay=10000 group=2 permanent=true no_title=true");return;}
}
string connection=Required("CN100_MYSQL_CONNECTION");
var options=new MySqlConnectionStringBuilder(connection);
string sqlUser=Required("RUST_ORDINARY_RECOVERY_SQL_USER"),account=Required("RUST_ORDINARY_RECOVERY_ACCOUNT"),otherAccount=Required("RUST_ORDINARY_RECOVERY_OTHER_ACCOUNT");
string password=Required("RUST_ORDINARY_RECOVERY_PASSWORD"),otherPassword=Required("RUST_ORDINARY_RECOVERY_OTHER_PASSWORD");
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=sqlUser||!Temporary(sqlUser,"cn100_audit_",12)||
   !Temporary(options.Password,"",48)||!options.Database.StartsWith("dnf100_recovery_source_")||
   !options.Database["dnf100_recovery_source_".Length..].All(char.IsAsciiDigit)||
   !Temporary(account,"recov_",8)||!Temporary(otherAccount,"recovpeer_",8)||account==otherAccount||
   !Temporary(password,"",48)||!Temporary(otherPassword,"",48))
    throw new InvalidDataException("Dedicated isolated accounts required");
string[] macs=[Required("RUST_ORDINARY_RECOVERY_OWNER_MAC"),Required("RUST_ORDINARY_RECOVERY_SIBLING_MAC"),Required("RUST_ORDINARY_RECOVERY_PEER_MAC"),Required("RUST_ORDINARY_RECOVERY_RECONNECT_MAC")];
if(macs.Any(mac=>!Temporary(mac,"",12))||macs.Distinct().Count()!=4)throw new InvalidDataException("Temporary distinct devices required");
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"source-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount(account,password)||!store.CreateAccount(otherAccount,otherPassword))
    throw new InvalidDataException("Fresh source accounts required");
var owner=store.CreateCharacter(account,"恢复本人",0,0,0)!;
var sibling=store.CreateCharacter(account,"恢复同户",0,1,0)!;
var peer=store.CreateCharacter(otherAccount,"恢复异户",0,0,0)!;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",BindingFlags.Instance|BindingFlags.NonPublic,null,[typeof(CharRow),typeof(string)],null)!;
if(remyOnly){
    // Fresh actual source roles remain level one and retain every initial
    // career/tutorial/quest/equipment attribute. This only supplies already
    // held legal ordinary potion fixtures, not natural item acquisition.
    foreach(var role in new[]{owner,sibling,peer}){
        var current=store.FindCharacter(role.Id)!;
        if(current.Level!=1)throw new InvalidDataException("source natural fresh level");
        var state=JsonNode.Parse(current.StateJson)!.AsObject();
        var bag=state["inventory"]!.AsArray();
        (int Slot,long Item,int Count)[] holdings=role.Id==owner.Id?
            [(65,2660671,2),(66,8,1),(67,2660671,1),(68,8474,1)]:
            [(65,2660671,1)];
        var original=CharStore.GetInventory(current);
        foreach(var (slot,item,count) in holdings){
            if(original.Any(v=>v.Slot==slot)||!CharStore.AllowedBagPosition(current,item,slot)||CharStore.LockedInBag(current,slot))
                throw new InvalidDataException("source original legal held slot");
            bag.Add(new JsonArray(slot,item,count));
        }
        if(role.Id==owner.Id)state["inventory_locks"]=new JsonObject{["67"]=true};
        if(commit.Invoke(store,[current,state.ToJsonString()])==null)
            throw new InvalidDataException("source controlled existing normal holding");
    }
}else{
foreach(var (role,id,level,mode) in new[]{(owner,account,80,0),(sibling,account,5,1),(peer,otherAccount,80,2)}){
    var current=store.SetLevel(id,role.Id,level)??throw new InvalidDataException("Source legitimate role level");
    var state=JsonNode.Parse(current.StateJson)!.AsObject();
    state["tutorial_finished"]=true;
    state["accepted_quests"]=new JsonArray();
    state["completed_quests"]=new JsonArray();
    state["grow_type"]=1;
    if(mode==0){
        state["inventory"]=new JsonArray(new JsonArray(65,8474,2),new JsonArray(66,1107,1),new JsonArray(67,8474,1),new JsonArray(68,1113,2),new JsonArray(69,8,3),new JsonArray(70,8,1),new JsonArray(71,8474,1));
        state["inventory_locks"]=new JsonObject{["67"]=true,["70"]=true};
    }else{
        state["inventory"]=mode==2?new JsonArray(new JsonArray(65,1107,2),new JsonArray(66,8,1)):new JsonArray(new JsonArray(65,1107,2));
    }
    if(commit.Invoke(store,[store.FindCharacter(current.Id)!,state.ToJsonString()])==null)
        throw new InvalidDataException("Source persisted ordinary original consumables");
}
}

Physical Capture(){
    using var sql=new MySqlConnection(connection);sql.Open();
    string[] Rows(string query){using var cmd=new MySqlCommand(query,sql);using var reader=cmd.ExecuteReader();var values=new List<string>();while(reader.Read())values.Add(reader.GetString(0));return values.ToArray();}
    var accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id");
    var characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id");
    var documents=new List<PhysicalDocument>();
    using(var cmd=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))
    using(var reader=cmd.ExecuteReader())while(reader.Read())documents.Add(new(reader.GetString(0),reader.GetInt64(1),reader.GetString(2)));
    using var world=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql);using var w=world.ExecuteReader();
    if(!w.Read())throw new InvalidDataException("Isolated physical fixture");
    return new(w.GetInt64(0),w.GetString(1),accounts,characters,documents.ToArray());
}
var initial=Capture();
var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
var game=new GameServer(cfg,store,log,pending);
var defaults=game.Activities.Read();
game.Activities.Update(defaults.Revision,false,defaults.Events.Select(e=>e with{Enabled=false}).ToArray());
var gameLoop=game.RunAsync(listener,stop.Token);
var clients=new Dictionary<string,NativeClient>();
var cases=new List<object>();
static ushort Opcode(byte[] frame)=>BinaryPrimitives.ReadUInt16LittleEndian(frame.AsSpan(1));
static byte[][] UseFrames(byte[][] frames,bool setup)=>frames.Where(f=>f[0]==1&&Opcode(f)==44||!setup&&f[0]==0&&Opcode(f)==14).ToArray();
async Task Open(string label,int index,string id,string pw){
    string mac=macs[index];
    byte[] loginBody=JsonSerializer.SerializeToUtf8Bytes(new{account=id,password=pw,mac});
    using(var http=new TcpClient()){
        await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);
        using var stream=http.GetStream();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
        byte[] head=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {loginBody.Length}\r\nConnection: close\r\n\r\n");
        await stream.WriteAsync(head,timeout.Token);await stream.WriteAsync(loginBody,timeout.Token);
        using var memory=new MemoryStream();await stream.CopyToAsync(memory,timeout.Token);
        if(!Encoding.UTF8.GetString(memory.ToArray()).StartsWith("HTTP/1.1 200 "))throw new InvalidDataException("Source HTTP login rejected");
    }
    var c=new NativeClient();await c.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);
    using var timeout2=new CancellationTokenSource(TimeSpan.FromSeconds(20));
    var welcome=await c.Read(timeout2.Token);
    if(welcome[0]!=1||Opcode(welcome)!=1)throw new InvalidDataException("Source welcome missing");
    await c.Send(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray(),timeout2.Token);
    var mid=new List<byte>();Wire.PutU32(mid,(uint)id.Length);mid.AddRange(Encoding.ASCII.GetBytes(id));mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);
    var login=await c.Exchange(1,mid.ToArray());
    if(!login.Any(f=>f[0]==1&&Opcode(f)==1&&f[16]==1))throw new InvalidDataException("Source TCP login rejected");
    var roster=await c.Exchange(8,[]);if(!roster.Any(f=>Opcode(f)==2))throw new InvalidDataException("Source roster missing");
    clients.Add(label,c);
}
byte[] Use(ushort slot,uint item,bool compact=false){
    var result=new List<byte>();Wire.PutU16(result,slot);if(!compact)result.Add(0);
    Wire.PutU32(result,1);Wire.PutU32(result,item);if(!compact)result.AddRange(new byte[4]);return result.ToArray();
}
int remyConsumed=0,remyActual=0,remyRollbacks=0;
async Task Step(string label,string name,ushort op,byte[] body,bool? success=null,int roleId=0,bool setup=false,bool sqlFault=false,bool wait=false){
    Console.WriteLine("RECOVERY_CASE "+name);
    if(wait)await Task.Delay(10200);
    var now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var before=Capture();
    void Sql(string command){using var sql=new MySqlConnection(connection);sql.Open();using var cmd=new MySqlCommand(command,sql);cmd.ExecuteNonQuery();}
    if(sqlFault){
        if(remyOnly){
            Sql("CREATE TABLE remy_attempts(marker INT NOT NULL) ENGINE=MyISAM");
            Sql("CREATE TRIGGER ordinary_recovery_fault BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN INSERT INTO remy_attempts VALUES(1); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated recovery failure'; END");
        }else Sql("CREATE TRIGGER ordinary_recovery_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated recovery failure'");
    }
    byte[][] own;
    try{own=UseFrames(await clients[label].Exchange(op,body),setup);}
    finally{
        if(sqlFault){
            Sql("DROP TRIGGER ordinary_recovery_fault");
            if(remyOnly){
                using var checkSql=new MySqlConnection(connection);checkSql.Open();
                using var check=new MySqlCommand("SELECT COUNT(*) FROM remy_attempts",checkSql);
                if(Convert.ToInt32(check.ExecuteScalar())!=1)throw new InvalidDataException("actual original remy failure not attempted");
                remyRollbacks++;
                Sql("DROP TABLE remy_attempts");
            }
        }
    }
    var notifications=new Dictionary<string,byte[][]>();
    foreach(var (key,c) in clients){
        if(key==label)continue;
        var received=UseFrames(await c.Probe(),true);
        notifications.Add(key,received);
        if(received.Length!=0)throw new InvalidDataException("Source private recovery viewer boundary "+name);
    }
    var after=Capture();
    if(success.HasValue){
        var expected=success.Value?new[]{((byte)1,(ushort)44),((byte)0,(ushort)14)}:new[]{((byte)1,(ushort)44)};
        if(!own.Select(f=>(f[0],Opcode(f))).SequenceEqual(expected)||own[0][16]!=(success.Value?1:0))
            throw new InvalidDataException("Source recovery response boundary "+name);
        if(!success.Value&&JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after))
            throw new InvalidDataException("Source rejected recovery changed durable state "+name);
        if(success.Value){
            var previous=before.Characters.Select(raw=>JsonSerializer.Deserialize<CharRow>(raw)!).Single(r=>r.Id==roleId);
            var current=store.FindCharacter(roleId)!;
            int slot=BitConverter.ToUInt16(body,0);
            var prior=CharStore.GetInventory(previous);
            var original=prior.Single(r=>r.Slot==slot);
            var expectedRows=prior.Where(r=>r.Slot!=slot).ToList();
            if(original.Count>1)expectedRows.Add((original.Slot,original.ItemId,original.Count-1));
            if(!CharStore.GetInventory(current).OrderBy(r=>r.Slot).SequenceEqual(expectedRows.OrderBy(r=>r.Slot)))
                throw new InvalidDataException("Source consumption exactly one existing copy "+name);
            var oldState=JsonNode.Parse(previous.StateJson)!.AsObject();var newState=JsonNode.Parse(current.StateJson)!.AsObject();
            oldState.Remove("inventory");newState.Remove("inventory");
            if(!JsonNode.DeepEquals(oldState,newState)||!before.Accounts.SequenceEqual(after.Accounts)||
              !before.Characters.Where(raw=>JsonSerializer.Deserialize<CharRow>(raw)!.Id!=roleId).SequenceEqual(
               after.Characters.Where(raw=>JsonSerializer.Deserialize<CharRow>(raw)!.Id!=roleId)))
                throw new InvalidDataException("Source unrelated original state changed "+name);
            if(remyOnly){
                if(after.Revision!=before.Revision+1||before.Globals!=after.Globals||
                   !before.Documents.SequenceEqual(after.Documents))
                    throw new InvalidDataException("Source remy unrelated persistent state changed");
                remyConsumed++;
                if(original.ItemId==2660671)remyActual++;
            }
        }
    }
    if(remyOnly)cases.Add(new{Name=name,Label=label,Opcode=op,Body=body,Now=now,Setup=setup,Own=own,Peers=notifications,Before=before,After=after,Success=success,SqlFault=sqlFault,Wait=wait,Role=roleId});
    else cases.Add(new{Name=name,Label=label,Opcode=op,Body=body,Now=now,Setup=setup,Own=own,Peers=notifications,Before=before,After=after,Success=success,SqlFault=sqlFault,Wait=wait});
}
try{
    await Open("owner",0,account,password);await Open("sibling",1,account,password);await Open("peer",2,otherAccount,otherPassword);
    if(remyOnly){
        await Step("owner","unselected-remy",44,Use(65,2660671),false);
        await Step("owner","owner-select",4,[0,0],setup:true);
        await Step("sibling","sibling-select",4,[1,0],setup:true);
        await Step("peer","peer-select",4,[0,0],setup:true);
        await Step("owner","wrong-remy-template",44,Use(65,8),false);
        await Step("owner","locked-remy",44,Use(67,2660671,true),false);
        await Step("owner","remy-write-failure",44,Use(65,2660671),false,sqlFault:true);
        await Step("owner","remy-first",44,Use(65,2660671),true,owner.Id);
        await Step("owner","original-group-two-blocked",44,Use(66,8),false);
        await Step("owner","remy-repeat-blocked",44,Use(65,2660671,true),false);
        await Step("owner","hp-independent",44,Use(68,8474),true,owner.Id);
        await Step("sibling","same-account-own-remy",44,Use(65,2660671),true,sibling.Id);
        await Step("peer","other-account-own-remy",44,Use(65,2660671),true,peer.Id);
        await Step("owner","group-two-real-expiry",44,Use(66,8),true,owner.Id,wait:true);
        await Step("owner","remy-blocked-by-original-group-two",44,Use(65,2660671),false);
        await Step("owner","owner-roster",7,[],setup:true);
        await Step("owner","owner-reselect",4,[0,0],setup:true);
        await Step("owner","remy-last-after-reselect",44,Use(65,2660671,true),true,owner.Id);
        await Step("owner","remy-empty-reject",44,Use(65,2660671),false);
        if(new[]{owner,sibling,peer}.Any(r=>store.FindCharacter(r.Id)!.Level!=1))
            throw new InvalidDataException("source natural fresh level altered");
    }else{
    await Step("owner","unselected-reject",44,Use(65,8474),false);
    await Step("owner","owner-select",4,[0,0],setup:true);
    await Step("sibling","sibling-select",4,[1,0],setup:true);
    await Step("peer","peer-select",4,[0,0],setup:true);
    await Step("owner","wrong-template-reject",44,Use(65,1107),false);
    await Step("owner","locked-reject",44,Use(67,8474,true),false);
    await Step("owner","sql-fault-reject",44,Use(65,8474),false,sqlFault:true);
    await Step("owner","hp-first-ordinary-use",44,Use(65,8474),true,owner.Id);
    await Step("owner","hp-shared-cooldown-reject",44,Use(66,1107),false);
    await Step("owner","mp-independent-ordinary-use",44,Use(68,1113,true),true,owner.Id);
    await Step("sibling","minimum-level-reject",44,Use(65,1107),false);
    await Step("peer","other-account-own-use",44,Use(65,1107),true,peer.Id);
    await Step("owner","real-cooldown-expiry-last-copy",44,Use(66,1107),true,owner.Id,wait:true);
    await Step("owner","hp-cooldown-after-other-hp-reject",44,Use(65,8474),false);
    await Step("owner","return-roster",7,[],setup:true);
    await Step("owner","owner-reselect",4,[0,0],setup:true);
    await Step("owner","reselect-clears-local-cooldown",44,Use(65,8474),true,owner.Id);
    clients["owner"].Dispose();clients.Remove("owner");
    for(int i=0;i<60&&game.IsOnline(owner.Id);i++)await Task.Delay(50);
    if(game.IsOnline(owner.Id))throw new InvalidDataException("Source owner did not disconnect");
    foreach(var c in clients.Values)if(UseFrames(await c.Probe(),true).Length!=0)throw new InvalidDataException("Source private recovery replay on disconnect");
    cases.Add(new{Name="disconnect",Label="owner",Opcode=0,Body=Array.Empty<byte>(),Now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds(),Setup=true,Own=Array.Empty<byte[]>(),Peers=new Dictionary<string,byte[][]>()});
    await Open("reconnect",3,account,password);
    await Step("reconnect","reconnect-select",4,[0,0],setup:true);
    await Step("reconnect","reconnect-final-mp-copy",44,Use(68,1113),true,owner.Id);
    await Step("reconnect","group2-wrong-slot-reject",44,Use(70,1113),false);
    await Step("reconnect","group2-locked-reject",44,Use(70,8),false);
    await Step("reconnect","group2-sql-fault-reject",44,Use(69,8),false,sqlFault:true);
    await Step("reconnect","group2-independent-from-mp",44,Use(69,8),true,owner.Id);
    await Step("reconnect","hp-independent-from-group2",44,Use(71,8474),true,owner.Id);
    await Step("reconnect","group2-repeat-cooldown-reject",44,Use(69,8,true),false);
    await Step("peer","group2-other-owner-own",44,Use(66,8),true,peer.Id);
    await Step("reconnect","group2-real-cooldown-expiry",44,Use(69,8),true,owner.Id,wait:true);
    clients["reconnect"].Dispose();clients.Remove("reconnect");
    for(int i=0;i<60&&game.IsOnline(owner.Id);i++)await Task.Delay(50);
    if(game.IsOnline(owner.Id))throw new InvalidDataException("Source group2 owner did not disconnect");
    foreach(var c in clients.Values)if(UseFrames(await c.Probe(),true).Length!=0)throw new InvalidDataException("Source group2 private replay on disconnect");
    cases.Add(new{Name="group2-disconnect",Label="reconnect",Opcode=0,Body=Array.Empty<byte>(),Now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds(),Setup=true,Own=Array.Empty<byte[]>(),Peers=new Dictionary<string,byte[][]>()});
    await Open("owner-again",0,account,password);
    await Step("owner-again","group2-reconnect-select",4,[0,0],setup:true);
    await Step("owner-again","group2-reconnect-final-copy",44,Use(69,8,true),true,owner.Id);
    }
}finally{
    foreach(var c in clients.Values)c.Dispose();
    auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;
}
if(remyOnly){
    if(cases.Count!=19||remyConsumed!=6||remyActual!=4||remyRollbacks!=1)throw new InvalidDataException("Incomplete isolated remy source cases");
    string rust=Required("RUST_COMMIT");
    if(!Temporary(rust,"",40))throw new InvalidDataException("Exact Rust commit");
    File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Cases=cases,RemyOnly=true}));
    Console.WriteLine("CSHARP_ORDINARY_REMY_PASS cases=19 level=1 consumed=6 remy=4 rollback=1");
}else{
    if(cases.Count!=31)throw new InvalidDataException("Incomplete isolated recovery source cases");
    File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,Initial=initial,Cases=cases}));
    Console.WriteLine($"CSHARP_ORDINARY_RECOVERY_PASS cases={cases.Count}");
}
record PhysicalDocument(string Key,long Revision,string Raw);
record Physical(long Revision,string Globals,string[] Accounts,string[] Characters,PhysicalDocument[] Documents);
sealed class NativeClient:IDisposable
{
    public TcpClient Client{get;}=new();
    ushort sequence;
    public async Task<byte[]> Read(CancellationToken token)=>await Wire.ReadServerFrameAsync(Client.GetStream(),token);
    public async Task Send(ushort opcode,byte[] body,CancellationToken token)
    {
        byte[] frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),opcode);
        BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),sequence++);
        body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));
        await Client.GetStream().WriteAsync(frame,token);
    }
    public async Task<byte[][]> Exchange(ushort opcode,byte[] body)
    {
        using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));await Send(opcode,body,timeout.Token);await Send(637,[],timeout.Token);
        var frames=new List<byte[]>();for(int i=0;i<512;i++){var f=await Read(timeout.Token);if(f[0]==1&&BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1))==637)return frames.ToArray();frames.Add(f);}throw new InvalidDataException("Source C637 barrier missing");
    }
    public async Task<byte[][]> Probe()
    {
        using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));await Send(637,[],timeout.Token);
        var frames=new List<byte[]>();for(int i=0;i<512;i++){var f=await Read(timeout.Token);if(f[0]==1&&BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1))==637)return frames.ToArray();frames.Add(f);}throw new InvalidDataException("Source probe barrier missing");
    }
    public void Dispose(){Client.Dispose();}
}
