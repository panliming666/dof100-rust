using FreshRoot;
using MySqlConnector;
using System.Collections;
using System.Reflection;
using System.Runtime.CompilerServices;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

const string pin="fd72e69992bcdf9cf46257469944832420df8a28";
if(args.Length==2&&args[0]=="--model"&&Environment.Version.Major==10&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==pin)
{
    var type=typeof(GameServer).GetNestedType("AuctionMail",BindingFlags.NonPublic)!;
    var item=typeof(GameServer).GetNestedType("AuctionMailItem",BindingFlags.NonPublic)!;
    string[] raw=["null","{}","[]","{\"Unknown\":1}","{\"ToAccount\":null,\"Sender\":null,\"Title\":null,\"Body\":null}","{\"Id\":18446744073709551615}","{\"Id\":-1}","{\"ToCharId\":2147483648}","{\"Gold\":null}","{\"Gold\":-1,\"Cera\":9223372036854775807}","{\"Read\":null}","{\"Saved\":1}","{\"Items\":null}","{\"Items\":[null]}","{\"Items\":[{}]}","{\"Items\":[{\"RawItem\":\"AQID\"}]}","{\"Items\":[{\"RawItem\":\" AQI D \\r\\n\"}]}","{\"Items\":[{\"RawItem\":\"?\"}]}","{\"Items\":[{\"RawItem\":[1,2]}]}","{\"Items\":[{\"ItemId\":null}]}","{\"Items\":[{\"Count\":-1,\"ItemId\":9223372036854775807,\"Claimed\":false,\"GmGear\":null}]}","{\"Items\":[{\"Transfer\":null,\"Unknown\":{\"x\":1}}]}","{\"FruitBox\":0,\"OnlineProof\":null}","{\"FruitBox\":2147483648}"];
    var modelCases=raw.Select(text=>{bool accepted=true;JsonElement? value=null;string? error=null;try{value=JsonSerializer.SerializeToElement(JsonSerializer.Deserialize(text,type),type);}catch(Exception e){accepted=false;error=e.GetBaseException().GetType().Name;}return new{Raw=text,Accepted=accepted,Value=value,Error=error};}).ToArray();
    File.WriteAllBytes(args[1],JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=pin,Mail=JsonSerializer.SerializeToElement(Activator.CreateInstance(type,true),type),Item=JsonSerializer.SerializeToElement(Activator.CreateInstance(item,true),item),Cases=modelCases}));
    Console.WriteLine($"CSHARP_FD72_MAIL_EXTRACT_MODEL_PASS cases={modelCases.Length} no-mysql=true");return;
}
if(args.Length!=2||args[0] is not ("--source" or "--cold")||Environment.Version.Major!=10||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=pin)throw new InvalidDataException("Explicit original fd72 mailbox fixture");
try{
    var source=await NativeMailExtractOracle.Read(Path.GetDirectoryName(Path.GetFullPath(args[1]))!,args[0]=="--cold");
    File.WriteAllBytes(args[1],JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=pin,RustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT"),MailExtract=source}));
}catch(Exception e){
    Console.Error.WriteLine("Source stage: "+NativeMailExtractOracle.Stage);
    Console.Error.WriteLine("Source exception type: "+e.GetBaseException().GetType().Name);
    File.WriteAllText(Path.Combine(Path.GetDirectoryName(Path.GetFullPath(args[1]))!,"source-exception.log"),e.ToString());Environment.ExitCode=1;
}

internal static class NativeMailExtractOracle
{
    const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal static string Stage="preflight";
    internal static async Task<object> Read(string directory,bool cold=false)
    {
        Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
        string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??"";var options=new MySqlConnectionStringBuilder(connection);
        if(options.Server!="127.0.0.1"||options.Port!=33360||!Regex.IsMatch(options.UserID,"^cn100_mailextract_[a-f0-9]{12}$")||!Regex.IsMatch(options.Database,"^dnf100_mailextract_source_[0-9]{23}$"))throw new InvalidDataException("Explicit isolated mail-extract source database");
        var config=new AppConfig();CharStore.InitializeMySql(config);var log=new FileLog(Path.Combine(directory,"source-log"));
        var store=new CharStore(config,log,Path.Combine(directory,"source-world"));if(store.Counts()!=(0,0))throw new InvalidDataException("Fresh mailbox source schema");
        using var sql=new MySqlConnection(connection);sql.Open();
        void Sql(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
        string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
        JsonElement[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<JsonElement>();while(r.Read())rows.Add(JsonSerializer.Deserialize<JsonElement>(r.GetString(0)));return rows.ToArray();}
        object Snapshot()=>new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value"),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value"),Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),Globals=JsonSerializer.Deserialize<JsonElement>(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1")),Documents=Rows("SELECT JSON_OBJECT('Key',document_key,'Revision',revision,'Payload',CAST(payload AS JSON)) FROM cn100_documents ORDER BY document_key")};
        const string owner="mailextract_owner";
        if(!store.CreateAccount(owner,"economy-test-only")||!store.CreateAccount("mailextract_foreign","economy-test-only"))throw new InvalidDataException("Mailbox fixture owners");
        var created=store.CreateCharacter(owner,"MailOwner",0,0,0)!;store.CreateCharacter(owner,"MailPeer",0,0,1);
        var foreign=store.CreateCharacter("mailextract_foreign","MailForeign",0,0,0)!;
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
        var dispatch=typeof(GameServer).GetMethod("DispatchTestSerializedAsync",Private)!;
        var ensure=typeof(GameServer).GetMethod("EnsureAuctionStateAsync",Private)!;
        var auction=typeof(GameServer).GetField("_auctionState",Private)!;
        var headers=typeof(GameServer).GetField("pendingMailHeaders",Private)!;
        using var wire=new MemoryStream();
        var game=new GameServer(config,store,log,new AuthPending());var defaults=game.Activities.Read();game.Activities.Update(defaults.Revision,false,defaults.Events.Select(e=>e with{Enabled=false}).ToArray());
        GameSession NewSession()=>new(){Authed=true,Account=owner,Roster=store.ListCharacters(owner),Phase="CharacterList",Town=38,Area=1,Stream=wire,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
        var actor=NewSession();
        async Task<byte[][]> Dispatch(ushort opcode,byte[] body){wire.SetLength(0);wire.Position=0;var a=new object?[dispatch.GetParameters().Length];a[0]=wire;a[1]=actor;a[2]="mail-extract-source";a[3]=opcode;a[4]=body;await(Task)dispatch.Invoke(game,a)!;using var input=new MemoryStream(wire.ToArray(),false);var frames=new List<byte[]>();while(input.Position<input.Length)frames.Add(await Wire.ReadServerFrameAsync(input,CancellationToken.None));return frames.ToArray();}
        JsonElement? Cache()=>auction.GetValue(game) is {} value?JsonSerializer.SerializeToElement(value):null;
        object[] Pending()=>((IEnumerable)headers.GetValue(game)!).Cast<object>().Select(v=>{var p=(ITuple)v;return new{Character=(int)p[0]!,Account=(string)p[1]!};}).OrderBy(v=>v.Character).ThenBy(v=>v.Account).Cast<object>().ToArray();
        await Dispatch(4,[0,0]);await Dispatch(7,[]);
        if(cold)
        {
            var template=JsonSerializer.SerializeToNode(auction.GetValue(game))!.AsObject();
            JsonNode?[] samples=[JsonNode.Parse("[{\"Id\":11,\"ToCharId\":1,\"ToAccount\":\"mailextract_owner\",\"Items\":[{}]},{\"Id\":12,\"ToCharId\":3,\"ToAccount\":\"mailextract_foreign\"}]"),null,JsonNode.Parse("[null]"),JsonNode.Parse("[{\"Items\":null}]"),JsonNode.Parse("[{\"Items\":[null]}]"),JsonNode.Parse("[{\"Read\":null}]"),JsonNode.Parse("[{\"Items\":[{\"RawItem\":\"?\"}]}]"),JsonNode.Parse("[{\"Items\":[{\"RawItem\":\" AQI D \\r\\n\"}]}]")];
            var reads=new List<object>();
            foreach(var sample in samples)
            {
                Stage="mail-cold-"+reads.Count;var document=(JsonObject)template.DeepClone();document["Mails"]=sample?.DeepClone();
                store.SaveNativeDocument("auction-mailbox",JsonSerializer.SerializeToUtf8Bytes(document));game=new GameServer(config,store,log,new AuthPending());
                var before=Snapshot();string? error=null;
                try{await(Task)ensure.Invoke(game,[])!;}catch(Exception e){error=e.GetBaseException().GetType().Name;}
                var after=Snapshot();if(JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after))throw new InvalidDataException("Original mailbox cold read zero persistence");
                reads.Add(new{Before=before,After=after,Cache=Cache(),Error=error});
            }
            Console.WriteLine("CSHARP_FD72_MAIL_EXTRACT_COLD_PASS cases=8 zero-writes=true");return new{Owner=owner,Cases=reads};
        }
        JsonObject Mail(long id,long gold=0,long cera=0,long item=0,long count=0,bool expired=false,bool other=false){long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();return new JsonObject{["Id"]=id,["ToCharId"]=other?foreign.Id:created.Id,["ToAccount"]=other?foreign.AccountId:owner,["Sender"]="MailboxFixture",["Title"]="Mailbox claim",["Body"]="Synthetic source attachment",["Gold"]=gold,["Cera"]=cera,["CreatedAt"]=now-60,["ExpiresAt"]=expired?now-1:now+3600,["Items"]=item==0?new JsonArray():new JsonArray(new JsonObject{["ItemId"]=item,["Count"]=count,["Claimed"]=false})};}
        byte[] Body(params ulong[] ids){var bytes=new byte[4+ids.Length*8];BitConverter.TryWriteBytes(bytes.AsSpan(),(uint)ids.Length);for(int i=0;i<ids.Length;i++)BitConverter.TryWriteBytes(bytes.AsSpan(4+i*8),ids[i]);return bytes;}
        var cases=new List<object>();
        async Task Step(string name,byte[] body,JsonArray? mails=null,Action<JsonObject>? mutate=null,string fault="")
        {
            Stage="mail-extract-"+cases.Count;
            if(mails!=null){
                var row=store.FindCharacter(created.Id)!;var state=JsonNode.Parse(row.StateJson)!.AsObject();
                foreach(string key in new[]{"mail_receipts","equipment_lock","sort_lock","inventory_locks","unsealed","durability","equipment_craft","change_ability","skill_switch_cn"})state.Remove(key);
                state["gold"]=0;state["cera"]=0;state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["inventory"]=new JsonArray();mutate?.Invoke(state);
                if(commit.Invoke(store,[row,state.ToJsonString()]) is not CharRow)throw new InvalidDataException("Original mailbox fixture character");
                game=new GameServer(config,store,log,new AuthPending());actor=NewSession();await Dispatch(4,[0,0]);
                var document=JsonSerializer.SerializeToNode(auction.GetValue(game))!.AsObject();document["NextId"]=100;document["Mails"]=mails.DeepClone();
                store.SaveNativeDocument("auction-mailbox",JsonSerializer.SerializeToUtf8Bytes(document));auction.SetValue(game,null);await(Task)ensure.Invoke(game,[])!;
            }
            var before=Snapshot();var cacheBefore=Cache();var pendingBefore=Pending();var rowBefore=actor.Selected!;
            if(fault=="world")Sql("CREATE TRIGGER mailextract_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated mailbox role failure'");
            if(fault=="document")Sql("CREATE TRIGGER mailextract_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated mailbox header failure'");
            while(DateTimeOffset.UtcNow.Millisecond>100)await Task.Delay(2);long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();byte[][] frames=[];string? error=null;
            try{frames=await Dispatch(95,body);}catch(Exception e){error=e.GetBaseException().GetType().Name;}finally{if(fault!="")Sql("DROP TRIGGER mailextract_fault");}
            if(now!=DateTimeOffset.UtcNow.ToUnixTimeSeconds()||error!=null)throw new InvalidDataException("Original mailbox dispatch boundary");
            var ack=frames.Single(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==95);
            if(ack[16]==0&&frames.Any(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==13))throw new InvalidDataException("Original rejected claim excludes successful attachment handler");
            cases.Add(new{Name=name,Body=body,Now=now,Before=before,After=Snapshot(),Row=rowBefore,SelectedAfter=actor.Selected,CacheBefore=cacheBefore,CacheAfter=Cache(),PendingBefore=pendingBefore,PendingAfter=Pending(),Fault=fault,Frames=frames});
        }
        await Step("gold-cap-all-denied",Body(11),new JsonArray(Mail(11,gold:1)),s=>s["gold"]=int.MaxValue);
        await Step("repeat-all-denied",Body(11));
        await Step("cera-cap-all-denied",Body(11),new JsonArray(Mail(11,cera:1)),s=>s["cera"]=int.MaxValue);
        await Step("full-material-tab",Body(11001),new JsonArray(Mail(11,item:3027,count:1)),s=>{var bag=s["inventory"]!.AsArray();for(int slot=121;slot<=152;slot++)bag.Add(new JsonArray(slot,3028,1));});
        await Step("partial-wallet-with-invalid-count",Body(11001,12),new JsonArray(Mail(11,item:1065,count:0),Mail(12,gold:1)));
        await Step("expired-stale",Body(11),new JsonArray(Mail(11,gold:1,expired:true)));
        await Step("no-value-no-selection",Body(11),new JsonArray(Mail(11)));
        await Step("zero-request-count",Body(),new JsonArray(Mail(11,gold:1)));
        await Step("distinct-success",Body(11,11),new JsonArray(Mail(11,gold:2)));
        await Step("repeat-success-is-stale",Body(11));
        await Step("mixed-stale-deferred",Body(999999,11001),new JsonArray(Mail(11,item:1065,count:0)));
        await Step("truncated-claims",new byte[]{2,0,0,0,11,0,0,0,0,0,0,0},new JsonArray(Mail(11,gold:1)));
        await Step("foreign-owner-same-request",Body(11),new JsonArray(Mail(11,gold:1,other:true)));
        await Step("unreadable-receipt-book",Body(11),new JsonArray(Mail(11,gold:1)),s=>s["mail_receipts"]=new JsonArray());
        await Step("role-save-failed",Body(11),new JsonArray(Mail(11,gold:1)),fault:"world");
        await Step("header-save-failed-after-grant",Body(11),new JsonArray(Mail(11,gold:1)),fault:"document");
        await Step("retry-header-save-no-double-grant",Body(11));
        await Step("source-trailing-suffix",Body(11).Concat(new byte[]{1,2,3}).ToArray(),new JsonArray(Mail(11,gold:1)));
        if(cases.Count!=18)throw new InvalidDataException("Mailbox source accounting");
        Console.WriteLine("CSHARP_FD72_MAIL_EXTRACT_PASS cases=18 full-dispatch=true");
        return new{Owner=owner,Foreign=foreign.Id,Cases=cases};
    }
}
