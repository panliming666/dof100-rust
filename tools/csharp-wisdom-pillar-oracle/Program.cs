using FreshRoot;
using System.Collections;
using System.Reflection;
using System.Security.Cryptography;
using System.Text.Json;

const string pin="fd72e69992bcdf9cf46257469944832420df8a28";
if(args.Length==2&&args[0]=="--reconnect-flow"&&Environment.Version.Major==10&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==pin){
    try{await WisdomReconnect.Read(args[1]);}catch(Exception e){Console.Error.WriteLine("Source reconnect stage: "+WisdomReconnect.Stage);Console.Error.WriteLine("Source exception type: "+e.GetBaseException().GetType().Name);File.WriteAllText(Path.Combine(Path.GetDirectoryName(Path.GetFullPath(args[1]))!,"source-exception.log"),e.ToString());Environment.ExitCode=1;}
    return;
}
if(args.Length==2&&args[0]=="--guild-natural-week-source"&&Environment.Version.Major==10&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==pin)
{
    try{GuildNaturalWeekEvidence.Preflight();await WisdomFlow.Read(args[1],hostFlow:true,guildFlow:true,guildWeekShop:true,guildNaturalWeek:true);}
    catch(Exception e){Console.Error.WriteLine("Source stage: "+WisdomFlow.Stage);Console.Error.WriteLine("Source exception type: "+e.GetBaseException().GetType().Name);File.WriteAllText(Path.Combine(Path.GetDirectoryName(Path.GetFullPath(args[1]))!,"source-exception.log"),e.ToString());Environment.ExitCode=1;}
    return;
}
if(args.Length==2&&(args[0]=="--guild-week-shop-source"||args[0]=="--guild-week-shop-paid-source")&&Environment.Version.Major==10&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==pin)
{
    try{await WisdomFlow.Read(args[1],hostFlow:true,guildFlow:true,guildWeekShop:true,guildWeekPaid:args[0]=="--guild-week-shop-paid-source");}
    catch(Exception e){Console.Error.WriteLine("Source stage: "+WisdomFlow.Stage);Console.Error.WriteLine("Source exception type: "+e.GetBaseException().GetType().Name);File.WriteAllText(Path.Combine(Path.GetDirectoryName(Path.GetFullPath(args[1]))!,"source-exception.log"),e.ToString());Environment.ExitCode=1;}
    return;
}
if(args.Length==2&&args[0]=="--pickup-receipts"&&Environment.Version.Major==10&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==pin){PickupReceiptCases.Read(args[1]);return;}
if(args.Length==2&&args[0]=="--pickup-metadata"&&Environment.Version.Major==10&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==pin){PickupMetadata.Read(args[1]);return;}
if(args.Length==2&&args[0]=="--guild-metadata"&&Environment.Version.Major==10&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==pin){File.WriteAllBytes(args[1],JsonSerializer.SerializeToUtf8Bytes(GuildClearMetadata.Read()));Console.WriteLine("CSHARP_FD72_WISDOM_GUILD_METADATA_PASS levels=100 no-mysql=true");return;}
if(args.Length==2&&args[0]=="--pet-metadata"&&Environment.Version.Major==10&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==pin){PetProgressMetadata.Read(args[1],true);return;}
if(args.Length==2&&args[0]=="--pet-progress"&&Environment.Version.Major==10&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==pin){PetProgressMetadata.Read(args[1]);return;}
if(args.Length==2&&args[0]=="--settlement-metadata"&&Environment.Version.Major==10&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==pin){File.WriteAllBytes(args[1],JsonSerializer.SerializeToUtf8Bytes(SettlementMetadata.Read()));Console.WriteLine("CSHARP_FD72_WISDOM_SETTLEMENT_METADATA_PASS no-result-card=true clear-exp-zero=true no-mysql=true");return;}
if(args.Length==2&&args[0]=="--combat-metadata"&&Environment.Version.Major==10&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==pin){File.WriteAllBytes(args[1],JsonSerializer.SerializeToUtf8Bytes(CombatMetadata.Read()));Console.WriteLine("CSHARP_FD72_WISDOM_COMBAT_METADATA_PASS maps=4 collection=0 hunt=0 story-drop=false mod-coins=false");return;}
if(args.Length==2&&args[0]=="--entry-metadata"&&Environment.Version.Major==10&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==pin){EntryMetadata.Read(args[1]);return;}
if(args.Length==2&&args[0] is "--flow" or "--flow-io" or "--room-io" or "--host-flow" or "--settlement-io" or "--settlement-faults" or "--pet-flow" or "--pet-io" or "--pet-faults" or "--guild-flow" or "--guild-faults" or "--pickup-flow" or "--pickup-faults" or "--pickup-io" or "--pickup-boundaries" or "--life-flow" or "--life-faults" or "--life-io" or "--life-positive"&&Environment.Version.Major==10&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==pin)
{
    try {string mode=args[0];await WisdomFlow.Read(args[1],
        publication:mode=="--flow-io",roomPublication:mode=="--room-io",
        hostFlow:mode is "--host-flow" or "--settlement-io" or "--settlement-faults" or "--pet-flow" or "--pet-io" or "--pet-faults" or "--guild-flow" or "--guild-faults" or "--pickup-flow" or "--pickup-faults" or "--pickup-io" or "--pickup-boundaries" or "--life-flow" or "--life-faults" or "--life-io" or "--life-positive",
        settlementPublication:mode is "--settlement-io" or "--pet-io",settlementFaults:mode is "--settlement-faults" or "--pet-faults",
        petFlow:mode is "--pet-flow" or "--pet-io" or "--pet-faults",guildFlow:mode is "--guild-flow" or "--guild-faults",
        guildFaults:mode=="--guild-faults",pickupFlow:mode is "--pickup-flow" or "--pickup-faults" or "--pickup-io" or "--pickup-boundaries",pickupFaults:mode=="--pickup-faults",pickupPublication:mode=="--pickup-io",inventoryBoundary:mode=="--pickup-boundaries",lifeFlow:mode is "--life-flow" or "--life-faults" or "--life-io" or "--life-positive",lifeFaults:mode=="--life-faults",lifePublication:mode=="--life-io",lifePositive:mode=="--life-positive");}
    catch(Exception e){Console.Error.WriteLine("Source stage: "+WisdomFlow.Stage);Console.Error.WriteLine("Source exception type: "+e.GetBaseException().GetType().Name);File.WriteAllText(Path.Combine(Path.GetDirectoryName(Path.GetFullPath(args[1]))!,"source-exception.log"),e.ToString());Environment.ExitCode=1;}
    return;
}
if(args.Length==2&&args[0]=="--rewards"&&Environment.Version.Major==10&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==pin){RewardCases.Read(args[1]);return;}
if(args.Length!=2||args[0]!="--metadata"||Environment.Version.Major!=10||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=pin)
    throw new InvalidDataException("Explicit original fd72 Wisdom metadata");
const BindingFlags Static=BindingFlags.Static|BindingFlags.NonPublic;
object LazyValue(Type type,string name){var lazy=type.GetField(name,Static)!.GetValue(null)!;return lazy.GetType().GetProperty("Value")!.GetValue(lazy)!;}
var original=(IDictionary)LazyValue(typeof(Packets),"ExtendedQuestRooms");
uint[] maps=[100000222u,100000491u,100000492u,100000493u];
var rooms=new List<object>();var clears=new List<object>();var ground=new List<object>();
foreach(uint map in maps)
{
    var room=JsonSerializer.SerializeToElement(original[map]);
    uint actor=Packets.WisdomRewardActor(map);
    if(actor==0||actor>ushort.MaxValue||Packets.WisdomPhase(map,(ushort)actor)!=8||!Packets.IsWisdomBossMap(map))throw new InvalidDataException("Original Wisdom pillar placement");
    var enemies=room.GetProperty("Enemies").EnumerateArray().Select(v=>v.GetUInt32()).ToArray();
    var start=Packets.StartMap(map,523124044u);
    rooms.Add(new{Map=map,RewardActor=actor,Room=room,RoomMonsterCount=Packets.RoomMonsterCount(map),StartMap=start,IsBossRoom=Packets.IsBossRoom(map),PillarPhase=Packets.WisdomPhase(map,(ushort)actor),PillarTeam=Packets.NativeMonsterTeam(map,(ushort)actor)});
    var samples=new List<uint[]>{Array.Empty<uint>(),new uint[]{actor},enemies,enemies.Concat(new uint[]{actor,uint.MaxValue}).ToArray()};
    samples.AddRange(enemies.Select(absent=>enemies.Where(id=>id!=absent).ToArray()));
    foreach(var killed in samples)clears.Add(new{Map=map,Killed=killed,Count=Packets.ClearedEnemyCount(map,killed.ToHashSet())});
}
var rules=((JsonDocument)LazyValue(typeof(DungeonRewards),"WisdomRules")).RootElement;
var pools=JsonSerializer.SerializeToElement(LazyValue(typeof(DungeonRewards),"WisdomPools"));
var pieces=(uint[])LazyValue(typeof(DungeonRewards),"CatalogPieces");
var plans=new List<object>();
foreach(byte difficulty in new byte[]{0,1})
foreach(int profile in Enumerable.Range(0,6))
{
    var draws=new List<object>();int index=0;
    long Draw(long bound){long value=profile switch{0=>0,1=>bound-1,2=>bound/2,3=>index++==0?Math.Min(bound-1,rules.GetProperty("rates").GetProperty("mythicWeight").GetInt64()):0,4=>Math.Min(bound-1,12345),_=>index++%2==0?0:bound-1};draws.Add(new{Bound=bound,Value=value});return value;}
    var plan=DungeonRewards.PrepareWisdom(difficulty,Draw);
    var rewards=plan.Rewards.Select(r=>new long[]{r.Item,r.Count}).ToArray();
    plans.Add(new{Difficulty=difficulty,Profile=profile,Draws=draws,NativeType=plan.NativeType,PillarType=plan.PillarType,Rewards=rewards});
    foreach(uint map in maps){ushort scene=500;var drops=plan.Rewards.Select(r=>new DungeonGroundDrop(10000u+scene,scene++,r.Item,r.Count,map)).ToArray();ground.Add(new{Map=map,Difficulty=difficulty,Profile=profile,Drops=drops,Body=Packets.GroundDeath((ushort)Packets.WisdomRewardActor(map),0,drops)});}
}
var items=pools.EnumerateObject().SelectMany(p=>p.Value.EnumerateArray()).Select(v=>v.GetProperty("Id").GetInt64()).Concat(rules.GetProperty("materials").EnumerateArray().Select(v=>v.GetProperty("itemId").GetInt64())).Distinct().ToArray();
var durability=items.Select(id=>new{Item=id,Maximum=RepairCatalog.MaxDurability(checked((int)id))}).ToArray();
File.WriteAllBytes(args[1],JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=pin,AssemblySha256=Convert.ToHexString(SHA256.HashData(File.ReadAllBytes(typeof(Packets).Assembly.Location))).ToLowerInvariant(),Dungeon=100000151u,Rooms=rooms,Clears=clears,Rules=rules,Pools=pools,Pieces=pieces,Plans=plans,Ground=ground,Durability=durability}));
Console.WriteLine($"CSHARP_FD72_WISDOM_METADATA_PASS maps={rooms.Count} plans={plans.Count} clears={clears.Count} ground={ground.Count} no-mysql=true");
