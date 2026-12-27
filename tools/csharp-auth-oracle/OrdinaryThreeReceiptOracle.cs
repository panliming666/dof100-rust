using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeOrdinaryThreeReceiptOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private static JsonElement World(string sql){using var db=new MySqlConnection(sql);db.Open();using var cmd=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",db);return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);}
    private static long Revision(string sql){using var db=new MySqlConnection(sql);db.Open();using var cmd=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",db);return Convert.ToInt64(cmd.ExecuteScalar());}
    private static long DocumentRevision(string sql){using var db=new MySqlConnection(sql);db.Open();using var cmd=new MySqlCommand("SELECT COALESCE((SELECT revision FROM cn100_documents WHERE document_key='auction-mailbox'),0)",db);return Convert.ToInt64(cmd.ExecuteScalar());}
    private static CharRow Physical(string sql,int id){using var db=new MySqlConnection(sql);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id",db);cmd.Parameters.AddWithValue("id",id);return JsonSerializer.Deserialize<CharRow>((string)cmd.ExecuteScalar()!)!;}
    private static CharRow[] Roster(string sql,string owner){using var db=new MySqlConnection(sql);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE account_id=@owner ORDER BY ordinal_value,character_id",db);cmd.Parameters.AddWithValue("owner",owner);using var reader=cmd.ExecuteReader();var rows=new List<CharRow>();while(reader.Read())rows.Add(JsonSerializer.Deserialize<CharRow>(reader.GetString(0))!);return rows.ToArray();}
    private static JsonNode? Mailbox(CharStore store)=>JsonNode.Parse(store.ReadNativeDocument("auction-mailbox")??"null"u8.ToArray());
    private static object Adventure(GameSession s)=>new{s.AdventureOwner,s.AdventureDay,s.Adventure,s.LastMasteryExperience,s.ChallengeMasteryLevel,s.LastChallengeState,s.ChallengeRows,s.FeaturedChallenge,s.AradRefreshAt,Challenge1763=s.ChallengeRows==null?null:Packets.AdventureChallenges(s.ChallengeRows,s.FeaturedChallenge)};
    private static async Task<byte[][]> Frames(MemoryStream stream){stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();}
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;var apply=typeof(GameServer).GetMethod("ApplyTicketRow",BindingFlags.Static|BindingFlags.NonPublic)!;
        for(int variant=0;variant<5;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"ordinary-three-receipt-preview"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;var seed=NativeOrdinaryThreeCombatOracle.Seed(fixture.Store,prototype,6);var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new MemoryStream();var s=new GameSession{Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            if(variant==4){var defaults=game.Activities.Read();game.Activities.Update(defaults.Revision,true,defaults.Events.Select(entry=>entry with{Enabled=entry.Id==389}).ToArray());}
            async Task Call(ushort op,byte[] body){stream.SetLength(0);stream.Position=0;await(Task)dispatch.Invoke(game,[stream,s,"ordinary-three-receipt-source",op,body])!;}
            try{
                await Call(4,BitConverter.GetBytes(checked((ushort)s.Roster.FindIndex(r=>r.Id==seed.Id))));s.Phase="Town";s.Town=38;s.Area=2;s.X=300;s.Y=250;s.Dir=5;await Call(16,[3,0,0,0,0]);await Call(37,[]);
                if(variant==3){var row=fixture.Store.FindCharacter(seed.Id)!;var inventory=CharStore.GetInventory(row);inventory.Add((363,3033,23));string state=(string)typeof(CharStore).GetMethod("WithInventory",BindingFlags.Static|BindingFlags.NonPublic,null,[typeof(string),typeof(List<(int,long,long)>)],null)!.Invoke(null,[row.StateJson,inventory])!;var saved=(CharRow?)commit.Invoke(fixture.Store,[row,state])??throw new InvalidDataException("Original receipt pool setup rejected");apply.Invoke(null,[s,saved]);}
                const uint key=360000;s.GroundDrops[key]=new(key,3600,0,11,s.MapId);await Call(43,BitConverter.GetBytes(key));string receipt=$"pickup:{s.DungeonEnteredAt.UtcTicks}:{key}";
                if(!s.GroundDrops[key].Picked||JsonNode.Parse(s.Selected!.StateJson)!["dungeon_reward_receipts"]![receipt]==null)throw new InvalidDataException("Original receipt was not earned by actual C43");
                // Explicit trusted legacy input: the durable receipt survives,
                // while the restored ground runtime has not marked it picked.
                s.GroundDrops[key]=s.GroundDrops[key] with{Picked=false};var original=fixture.Store.FindCharacter(seed.Id)!;
                if(variant==2){string changed=JsonNode.Parse(original.StateJson)!.ToJsonString(new JsonSerializerOptions{WriteIndented=true});var file=typeof(CharStore).GetField("_file",Private)!.GetValue(fixture.Store)!;var roles=((IEnumerable<CharRow>)file.GetType().GetProperty("Characters")!.GetValue(file)!).ToList();typeof(CharStore).GetMethod("SaveRosterRow",Private)!.Invoke(fixture.Store,[roles.FindIndex(r=>r.Id==seed.Id),original with{StateJson=changed}]);}
                else{var state=JsonNode.Parse(original.StateJson)!.AsObject();if(variant==1)state["dungeon_reward_receipts"]!.AsObject().Remove(receipt);else state["gold"]=123456;if(commit.Invoke(fixture.Store,[original,state.ToJsonString()])==null)throw new InvalidDataException("Original independent receipt authority setup rejected");}
                var commands=new List<object>();
                for(int repeat=0;repeat<2;repeat++){
                    var row=s.Selected!;var authoritative=fixture.Store.FindCharacter(seed.Id)!;bool raw=authoritative.StateJson==row.StateJson;var physical=Physical(sql,seed.Id);var world=World(sql);var roster=Roster(sql,seed.AccountId);var runtime=NativeRoomLoadingOracle.View(s);var adventure=Adventure(s);var mailbox=Mailbox(fixture.Store);var shown=typeof(GameSession).GetField("JourneyShown",Private)!.GetValue(s);long revision=Revision(sql),documentRevision=DocumentRevision(sql),now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
                    await Call(43,BitConverter.GetBytes(key));
                    commands.Add(new{Name=$"ordinary3-receipt-{variant}-{repeat}",Variant=variant,Opcode=43,Body=BitConverter.GetBytes(key),Now=now,ClockAfter=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),RawMatchesCurrent=raw,CurrentBeforeRow=authoritative,SelectedBefore=row,SelectedAfter=s.Selected,PhysicalBeforeRow=physical,PhysicalAfterRow=Physical(sql,seed.Id),BeforeWorld=world,AfterWorld=World(sql),BeforeRevision=revision,AfterRevision=Revision(sql),BeforeDocumentRevision=documentRevision,AfterDocumentRevision=DocumentRevision(sql),SourceOwnerRoster=roster,RuntimeBefore=runtime,RuntimeAfter=NativeRoomLoadingOracle.View(s),AdventureBefore=adventure,AdventureAfter=Adventure(s),MailboxBefore=mailbox,MailboxAfter=Mailbox(fixture.Store),ShownBefore=shown,ShownAfter=typeof(GameSession).GetField("JourneyShown",Private)!.GetValue(s),CurrentOwner=(bool)current.Invoke(game,[s])!,JourneyVisible=(bool)typeof(GameServer).GetMethod("VisibleTogether",Private)!.Invoke(game,[new ushort[]{389}])!,PickupRules=fixture.Store.OperatingRules().Pickup,ObservedLoot=Array.Empty<object>(),Frames=await Frames(stream),Receipt=receipt,CurrentReceiptPresent=JsonNode.Parse(authoritative.StateJson)?["dungeon_reward_receipts"]?[receipt]!=null,RestoredUnpickedGroundInput=true,InitialReceiptEarnedByOriginalC43=true});
                }
                cases.Add(new{Name=$"ordinary3-receipt-family-{variant}",Variant=variant,Commands=commands});
            }finally{s.Stream=null;unregister.Invoke(game,[s]);}
        }
        Console.WriteLine($"CSHARP_ORDINARY3_RECEIPT_SOURCE_PASS families={cases.Count} commands={cases.Count*2} earned-receipt=actual stale-wallet=true stale-raw=true missing-current-receipt=true positive-pool=true original-ReplayedDungeonReceipt=true");return new{Cases=cases};
    }
}
