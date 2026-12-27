using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeSelectionPacketsOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private static object File(CharStore store)=>typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;
    private static object Property(CharStore store,string name)=>File(store).GetType().GetProperty(name)!.GetValue(File(store))!;
    private static JsonElement World(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",db);return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);}
    private static CharRow Physical(string connection,int id){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id",db);cmd.Parameters.AddWithValue("@id",id);return JsonSerializer.Deserialize<CharRow>((string)cmd.ExecuteScalar()!)!;}
    private static object[] Documents(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT document_key,payload FROM cn100_documents ORDER BY document_key",db);using var reader=cmd.ExecuteReader();var rows=new List<object>();while(reader.Read())rows.Add(new{Key=reader.GetString(0),Payload=JsonSerializer.Deserialize<JsonElement>(reader.GetString(1))});return rows.ToArray();}
    private sealed class ObservedStream:MemoryStream
    {
        internal Action<byte[]>? Observe;
        public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken cancellationToken=default)
        {Observe?.Invoke(buffer.ToArray());return base.WriteAsync(buffer,cancellationToken);}
    }
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype)
    {
        var cases=new List<object>();
        for(int variant=0;variant<NativeSelectionMutationsOracle.Count;variant++)cases.Add(await ReadCase(connection,log,output,prototype,variant));
        Console.WriteLine($"CSHARP_SELECTION_PACKETS_SOURCE_PASS cases={cases.Count} frames=actual snapshots=send-boundary migrations=unaltered");return new{SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Cases=cases};
    }
    internal static async Task<object> ReadCase(string connection,FileLog log,string output,CharRow prototype,int variant,string? rejectPredicate=null,bool freshHighest=false,bool rejectHighestDocument=false)
    {
        var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
        var refresh=typeof(GameServer).GetMethod("RefreshDailyFatigueAsync",Private)!;var projection=typeof(GameServer).GetMethod("ReconcileTicketProjectionAsync",Private)!;var appearance=typeof(GameServer).GetMethod("CompleteInitialTownAppearanceAsync",Private)!;
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"selection-packets-preview"));var store=fixture.Store;var preview=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;var row=NativeSelectionMutationsOracle.Seed(store,prototype,variant);var game=new GameServer(fixture.Config,store,log,new AuthPending());using var stream=new ObservedStream();
            if(freshHighest){var bytes=(byte[]?)typeof(CharStore).GetMethod("ReadNativeDocument",Private)!.Invoke(store,["auction-mailbox"]);var document=bytes==null?new JsonObject{["Mails"]=new JsonArray(),["Level100Deliveries"]=new JsonArray()}:JsonNode.Parse(bytes)!.AsObject();string receipt=$"{row.AccountId}/{row.Id}";if(document["Level100Deliveries"] is JsonArray receipts)for(int i=receipts.Count-1;i>=0;i--)if(receipts[i]!.GetValue<string>()==receipt)receipts.RemoveAt(i);if(document["Mails"] is JsonArray mails)for(int i=mails.Count-1;i>=0;i--)if(mails[i]?["ToCharId"]?.GetValue<int>()==row.Id&&mails[i]?["ToAccount"]?.GetValue<string>()==row.AccountId&&mails[i]?["Sender"]?.GetValue<string>()=="赛丽亚"&&mails[i]?["Title"]?.GetValue<string>()=="满级奖励：最高天装备")mails.RemoveAt(i);typeof(CharStore).GetMethod("SaveNativeDocument",Private)!.Invoke(store,["auction-mailbox",JsonSerializer.SerializeToUtf8Bytes(document)]);}
            var input=Physical(preview,row.Id);var inputGlobals=World(preview);var inputRoster=((List<CharRow>)Property(store,"Characters")).Where(role=>role.AccountId==row.AccountId).OrderBy(role=>role.Slot).Select(role=>Physical(preview,role.Id)).ToArray();
            var session=new GameSession{Authed=true,Account=row.AccountId,Roster=store.ListCharacters(row.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            var captures=new Dictionary<string,object>();var frames=new List<byte[]>();var account=JsonSerializer.SerializeToElement(Property(store,"Accounts")).EnumerateArray().Single(value=>value.GetProperty("Id").GetString()==row.AccountId);var documents=Documents(preview);string? error=null;bool detail=false;long started=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
            stream.Observe=frame=>{
                if(frame.Length<16||BitConverter.ToInt32(frame,3)!=frame.Length)throw new InvalidDataException("Actual source native send must be a complete frame");
                byte cls=frame[0];ushort op=BitConverter.ToUInt16(frame,1);string? key=cls==1&&op==4?"Ack":cls!=0?null:op switch{108=>"Select",2071=>"Prelude",23=>"Area",1763=>"Adventure",1437=>"Details",1361=>"AfterMail",_=>null};
                if(op==1437&&cls==0)detail=true;
                if(key!=null&&!captures.ContainsKey(key))captures.Add(key,new{Index=frames.Count,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Row=Physical(preview,row.Id),Selected=session.Selected,Globals=World(preview),Characters=((List<CharRow>)Property(store,"Characters")).Where(role=>role.AccountId==row.AccountId).OrderBy(role=>role.Slot).Select(role=>Physical(preview,role.Id)).ToArray(),Accepted=session.AcceptedQuests.ToArray()});
                frames.Add(frame);
            };
            if(rejectPredicate!=null){using var db=new MySqlConnection(preview);db.Open();using var command=new MySqlCommand($"CREATE TRIGGER source_selection_reject_save BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF OLD.character_id={row.Id} AND ({rejectPredicate}) THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual selection stage save rejected'; END IF; END",db);command.ExecuteNonQuery();}
            if(rejectHighestDocument){using var db=new MySqlConnection(preview);db.Open();using var command=new MySqlCommand("CREATE TRIGGER source_selection_reject_document BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF OLD.document_key='auction-mailbox' THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual selection mail document rejected'; END IF; END",db);command.ExecuteNonQuery();}
            try{byte[] body=BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(role=>role.Id==row.Id)));await (Task)refresh.Invoke(game,[stream,session])!;await (Task)projection.Invoke(game,[stream,session,(ushort)4])!;await (Task)dispatch.Invoke(game,[stream,session,"selection-packets-c4",(ushort)4,body])!;await (Task)appearance.Invoke(game,[stream,session,(ushort)4,body])!;}
            catch(Exception failure){error=(failure is TargetInvocationException target&&target.InnerException!=null?target.InnerException:failure).GetType().Name;}
            finally{if(rejectPredicate!=null||rejectHighestDocument){using var db=new MySqlConnection(preview);db.Open();foreach(string trigger in new[]{"source_selection_reject_save","source_selection_reject_document"}){using var command=new MySqlCommand($"DROP TRIGGER IF EXISTS {trigger}",db);command.ExecuteNonQuery();}}stream.Observe=null;session.Stream=null;unregister.Invoke(game,[session]);}
            if(error==null&&(!detail||captures.Count!=7))throw new InvalidOperationException("Actual C4 did not visit all seven publication boundaries");
            return new{Name=$"selection-packets-{variant}",Variant=variant,BeforeMillis=started,AfterMillis=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds(),Account=account,Input=input,InputGlobals=inputGlobals,InputRoster=inputRoster,DocumentsBefore=documents,DocumentsAfter=Documents(preview),Captures=captures,Frames=frames.ToArray(),Final=Physical(preview,row.Id),AfterGlobals=World(preview),Error=error,FaultInjected=rejectPredicate!=null||rejectHighestDocument,FreshHighest=freshHighest,RejectHighestDocument=rejectHighestDocument};
    }
}
