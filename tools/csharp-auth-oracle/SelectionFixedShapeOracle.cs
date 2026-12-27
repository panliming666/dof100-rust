using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

// Physical old-save fixture construction is isolated to the checked preview
// schema. All observations after reload execute the original public mutators.
internal static class NativeSelectionFixedShapeOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private static object File(CharStore store)=>typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;
    private static object Property(CharStore store,string name)=>File(store).GetType().GetProperty(name)!.GetValue(File(store))!;
    private static JsonElement World(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",db);return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);}
    private static CharRow Physical(string connection,int id){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id",db);cmd.Parameters.AddWithValue("@id",id);return JsonSerializer.Deserialize<CharRow>((string)cmd.ExecuteScalar()!)!;}
    private static void SeedPhysical(string connection,params CharRow[] roles){using var db=new MySqlConnection(connection);db.Open();using var tx=db.BeginTransaction();foreach(var role in roles){using var cmd=new MySqlCommand("UPDATE cn100_characters SET snapshot_json=@json WHERE character_id=@id",db,tx);cmd.Parameters.AddWithValue("@json",JsonSerializer.Serialize(role));cmd.Parameters.AddWithValue("@id",role.Id);if(cmd.ExecuteNonQuery()!=1)throw new InvalidOperationException("Old physical fixture row missing");}tx.Commit();}
    internal static object Read(string connection,FileLog log,string output,CharRow prototype)
    {
        var cases=new List<object>();var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;var withInventory=typeof(CharStore).GetMethod("WithInventory",BindingFlags.Static|BindingFlags.NonPublic,null,[typeof(string),typeof(List<(int,long,long)>)],null)!;
        for(int variant=0;variant<8;variant++){
            string directory=Path.Combine(output,"selection-fixed-shape-preview");var fixture=NativeGameOracle.PreviewStore(connection,log,directory);var store=fixture.Store;var preview=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;var row=NativeSwitchLoadingOracle.Seed(store,prototype,2);
            int slot=Enumerable.Range(0,16).First(candidate=>!store.ListCharacters(row.AccountId).Any(role=>role.Slot==candidate));var peer=store.CreateCharacter(row.AccountId,"旧背包源",0,slot,1)??throw new InvalidOperationException("Physical shape peer creation failed");int amount=variant>=4?1:0;
            if(amount>0){var inventory=CharStore.GetInventory(row);inventory.Add((363,3033,amount));row=(CharRow?)commit.Invoke(store,[row,(string)withInventory.Invoke(null,[row.StateJson,inventory])!])??throw new InvalidOperationException("Fixed shape pool credit failed");}
            CharRow Shape(CharRow original,bool selected){var state=JsonNode.Parse(original.StateJson)!.AsObject();if(variant%2==0)state.Remove("inventory");else state["inventory"]=null;if(selected){state.Remove("level100_highest_mail_sent");if(variant%4>=2)state.Remove(SkillSwitchCN.Key);else state[SkillSwitchCN.Key]=JsonSerializer.SerializeToNode(new SkillSwitchCN.Loadout(38,[new SkillSwitchCN.Part(12,0,363,3033,0,0,0),new SkillSwitchCN.Part(13,0,60000,710,0,0,0)]));}return original with{StateJson=state.ToJsonString()};}
            var oldRow=Shape(Physical(preview,row.Id),true);var oldPeer=Shape(Physical(preview,peer.Id),false);SeedPhysical(preview,oldRow,oldPeer);store=new CharStore(fixture.Config,log,directory);row=store.ListCharacters(row.AccountId).Single(role=>role.Id==row.Id);var before=Physical(preview,row.Id);var peerBefore=Physical(preview,peer.Id);
            var direct=store.SetGold(row.AccountId,row.Id,CharStore.GetGold(row)+1)??throw new InvalidOperationException("Source direct fixed shape write rejected");var directAfter=Physical(preview,direct.Id);var peerDirectAfter=Physical(preview,peer.Id);
            SeedPhysical(preview,oldRow,oldPeer);store=new CharStore(fixture.Config,log,directory);row=store.ListCharacters(row.AccountId).Single(role=>role.Id==row.Id);var world=World(preview);var roles=((List<CharRow>)Property(store,"Characters")).Where(role=>role.AccountId==row.AccountId).OrderBy(role=>role.Slot).Select(role=>Physical(preview,role.Id)).ToArray();var account=JsonSerializer.SerializeToElement(Property(store,"Accounts")).EnumerateArray().Single(value=>value.GetProperty("Id").GetString()==row.AccountId);long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var next=JsonNode.Parse(before.StateJson)!.AsObject();next["level100_highest_mail_sent"]=true;var requested=before with{StateJson=next.ToJsonString()};
            _=store.MarkLevel100HighestMailSent(row)??throw new InvalidOperationException("Source fixed shape mail commit rejected");
            cases.Add(new{Name=$"selection-fixed-shape-{variant}",Now=now,Account=account,Characters=roles,Globals=world,AfterGlobals=World(preview),Before=before,PeerBefore=peerBefore,DirectAfter=directAfter,PeerDirectAfter=peerDirectAfter,Next=requested,After=Physical(preview,row.Id),PeerAfter=Physical(preview,peer.Id),FixedCount=amount});
        }
        Console.WriteLine($"CSHARP_SELECTION_FIXED_SHAPE_SOURCE_PASS cases={cases.Count} startup=actual direct-save=actual commit=actual siblings=physical");return new{SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Cases=cases};
    }
}
