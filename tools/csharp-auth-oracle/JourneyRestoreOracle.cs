using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeJourneyRestoreOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal const int Count=26;
    private static object World(string connection){using var db=new MySqlConnection(connection);db.Open();using var command=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",db);using var reader=command.ExecuteReader();reader.Read();return new{Revision=reader.GetInt64(0),Globals=JsonSerializer.Deserialize<JsonElement>(reader.GetString(1))};}
    private static object Document(string connection){using var db=new MySqlConnection(connection);db.Open();using var command=new MySqlCommand("SELECT revision,payload FROM cn100_documents WHERE document_key='auction-mailbox'",db);using var reader=command.ExecuteReader();reader.Read();return new{Revision=reader.GetInt64(0),Value=JsonSerializer.Deserialize<JsonElement>(reader.GetString(1))};}
    private static CharRow Physical(string connection,int id){using var db=new MySqlConnection(connection);db.Open();using var command=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id",db);command.Parameters.AddWithValue("id",id);return JsonSerializer.Deserialize<CharRow>((string)command.ExecuteScalar()!)!;}
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();var metadata=JsonSerializer.SerializeToElement(NativeJourneyMetadata.Read());var ensure=typeof(GameServer).GetMethod("EnsureAuctionStateAsync",Private)!;var cacheField=typeof(GameServer).GetField("_auctionState",Private)!;
        for(int variant=0;variant<Count;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,$"journey-restore-{variant}"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;var seed=NativeOrdinaryThreePickupOracle.Seed(fixture.Store,prototype,0);var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());
            var document=JsonNode.Parse(metadata.GetProperty("Auction").GetRawText())!.AsObject();var festival=JsonNode.Parse(metadata.GetProperty("Festival").GetRawText())!.AsObject();var book=festival["Journey"]!.AsObject();book["Day"]=700000;book["Week"]=99999;book["Version"]=10L;book["TodayMonsters"]=2;book["Progress"]![1]=100L;book["Taken"]![3]=7;book["Power"]=45;book["PeriodClaims"]=new JsonArray("keep-source-claim");document["Festivals"]![seed.AccountId]=festival;document["Festivals"]!["restore_foreign_owner"]=festival.DeepClone();
            var run=new JsonObject{["Day"]=700000,["Week"]=99999,["FromVersion"]=10L,["Version"]=13L,["Today"]=5,["Total"]=103L};var runs=new JsonObject{[seed.AccountId]=run};
            switch(variant){
                case 1:book["Version"]=11L;book["TodayMonsters"]=3;book["Progress"]![1]=101L;break;
                case 2:book["Version"]=13L;break;
                case 3:book["Version"]=14L;break;
                case 4:run["Day"]=700001;break;
                case 5:run["Week"]=100000;break;
                case 6:run["FromVersion"]=-1L;break;
                case 7:run["FromVersion"]=11L;break;
                case 8:book["Progress"]=new JsonArray(Enumerable.Range(0,11).Select(_=>(JsonNode)JsonValue.Create(0L)!).ToArray());break;
                case 9:book["Progress"]![1]=-1L;break;
                case 10:book["TodayMonsters"]=-1;break;
                case 11:run["Total"]=-1L;break;
                case 12:run["Today"]=-1;break;
                case 13:run["Total"]=104L;break;
                case 14:run["Today"]=6;break;
                case 15:runs[seed.AccountId]=null;break;
                case 16:runs.Remove(seed.AccountId);runs["restore_foreign_owner"]=run;break;
                case 17:document["Festivals"]![seed.AccountId]=null;break;
                case 18:festival["Journey"]=null;break;
                case 19:document["Festivals"]=null;break;
                case 20:book["Progress"]=null;break;
                case 21:book["Version"]=long.MaxValue-2;run["FromVersion"]=long.MaxValue-3;run["Version"]=long.MaxValue;run["Today"]=4;run["Total"]=102L;break;
                case 22:runs[seed.AccountId]=new JsonObject();break;
                case 23:foreach(string key in book.Select(p=>p.Key).Where(key=>key is not("Day" or "Week" or "Version" or "TodayMonsters" or "Progress")).ToArray())book.Remove(key);break;
                case 24:festival.Remove("Journey");run["Day"]=-1;run["Week"]=-1;run["FromVersion"]=0L;run["Version"]=3L;run["Today"]=3;run["Total"]=3L;break;
                case 25:document["Festivals"]=new JsonObject();break;
            }
            var file=typeof(CharStore).GetField("_file",Private)!.GetValue(fixture.Store)!;var staged=file.GetType().GetMethod("Stage")!.Invoke(file,null)!;var property=staged.GetType().GetProperty("JourneyKills")!;property.SetValue(staged,runs.Deserialize(property.PropertyType));typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(fixture.Store,[staged]);
            fixture.Store.ReadNativeDocument("auction-mailbox");fixture.Store.SaveNativeDocument("auction-mailbox",JsonSerializer.SerializeToUtf8Bytes(document));var before=Document(sql);var world=World(sql);var row=Physical(sql,seed.Id);long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();await(Task)ensure.Invoke(game,[])!;var cache=JsonSerializer.SerializeToElement(cacheField.GetValue(game));await(Task)ensure.Invoke(game,[])!;
            cases.Add(new{Name=$"journey-restore-{variant}",Variant=variant,Now=now,Row=row,PhysicalBeforeRow=row,PhysicalAfterRow=Physical(sql,seed.Id),WorldBefore=world,WorldAfter=World(sql),PersistedBefore=before,PersistedAfter=Document(sql),CacheAfter=cache,RepeatedCache=JsonSerializer.SerializeToElement(cacheField.GetValue(game))});
        }
        Console.WriteLine($"CSHARP_JOURNEY_RESTORE_SOURCE_PASS cases={cases.Count} actual-EnsureAuctionState=true durable-sidecar=true restore-in-memory-only=true current-and-foreign-owner=true partial-and-max-version=true");return new{Cases=cases};
    }
}
