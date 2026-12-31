// Observe fixed public-source ordinary Sky Castle difficulty-one content.
// No game session, role, transport, assets, random draw, admission or output data.
using System.Buffers.Binary;
using System.Text.Json;
using System.IO.Compression;
using System.Reflection;
using System.Collections;
using FreshRoot;

internal static class SkyCastleDifficultyOne
{
    private const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
    private const string ExistingPin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
    private const uint Dungeon=10;
    private const uint Seed=523124044;
    private static void Need(bool value){if(!value)throw new InvalidDataException();}
    public static int Main(string[] args){
        string phase="source-pin";
        try{
            Need(args.Length==0&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
            phase="fixed-base";
            using var input=typeof(SkyCastleDifficultyOne).Assembly.GetManifestResourceStream("ExistingSkyCastleBase")!;
            using var doc=JsonDocument.Parse(input);
            var frozen=doc.RootElement;
            Need(frozen.GetProperty("SourceCommit").GetString()==ExistingPin&&frozen.GetProperty("Schema").GetInt32()==1&&frozen.GetProperty("Dungeon").GetUInt32()==Dungeon);
            var gates=StoryEntry.At(40,7);
            Need(gates!=null&&JsonElement.DeepEquals(frozen.GetProperty("Gate"),JsonSerializer.SerializeToElement(gates))&&StoryEntry.ForSelection(null,Dungeon)==null&&SpecialDungeons.Find(Dungeon)==null&&!TutorialCatalog.IsTutorial(Dungeon)&&!StoryEntry.FreeEntry(Dungeon)&&!StoryEntry.NoCombatExp(Dungeon)&&!StoryEntry.NoResultCard(Dungeon));
            var maps=Packets.DungeonRooms(Dungeon);
            var rooms=frozen.GetProperty("Rooms").EnumerateArray().ToArray();
            Need(maps.SequenceEqual(new uint[]{58597,58598,58599,58601,58602,58603,58604,58605})&&rooms.Length==maps.Length&&Packets.DungeonFirstRoom(Dungeon)==maps[0]);
            phase="fixed-entry-content";
            byte[] body28=Packets.DungeonInfo(Dungeon,0);
            Need(body28.Length>=10&&BinaryPrimitives.ReadUInt32LittleEndian(body28)==Dungeon&&body28[4]==0&&body28[7]==1&&body28[8]==2&&body28[9]==0);
            phase="difficulty-one-content";
            byte[] normal=Packets.DungeonInfo(Dungeon,0);
            byte[] higher=Packets.DungeonInfo(Dungeon,1);
            Need(normal.Length==higher.Length && higher[4]==1);
            normal[4]=1;
            Need(normal.SequenceEqual(higher));
            Need(EpicQuests.DungeonEntry(Dungeon)==null);
            phase="fixed-room-content";
            int total=0, bosses=0;
            for(int index=0;index<maps.Length;index++){
                uint map=maps[index];
                var frozenCell=rooms[index].GetProperty("Cell");
                Need(frozenCell.GetProperty("Map").GetUInt32()==map&&frozenCell.GetProperty("Index").GetInt32()==index);
                Need(Packets.TryOrdinaryRoomCoordinates(Dungeon,index,map,out byte x,out byte y));
                var actual=Packets.RoomAt(Dungeon,x,y);
                Need(actual.MapId==map&&actual.Index==index&&frozenCell.GetProperty("X").GetByte()==x&&frozenCell.GetProperty("Y").GetByte()==y);
                var placements=Packets.BaseRoomMonsters(map);
                var actors=placements.Select(m=>new {Id=(uint)m.Item1,Code=m.Item2,Level=(int)m.Item3,Kind=(int)m.Item4,Special=(int)m.Item5,
                    Friend=Packets.IsExtendedFriend(map,m.Item1),Boss=Packets.RoomBossPlacement(map,m.Item1,m.Item2,m.Item4)}).ToArray();
                int count=Packets.RoomMonsterCount(map);bool boss=Packets.IsBossRoom(map);
                Need(count==placements.Length&&count==frozenCell.GetProperty("EnemyCount").GetInt32()&&JsonElement.DeepEquals(frozenCell.GetProperty("Actors"),JsonSerializer.SerializeToElement(actors))&&boss==frozenCell.GetProperty("BossRoom").GetBoolean());
                Need(actors.Length>0&&actors.All(a=>!a.Friend&&a.Special==0&&a.Level==20)&&actors.Select(a=>a.Id).Distinct().Count()==actors.Length&&actors.Count(a=>a.Boss)==(boss?1:0));
                byte[] body=Packets.StartMap(map,Seed);
                Need(body.Length==23+22*count&&body[0]==x&&body[1]==y&&body[13]==1&&BinaryPrimitives.ReadUInt32LittleEndian(body.AsSpan(14))==map&&body[18]==count);
                for(int i=0;i<actors.Length;i++){
                    int off=19+22*i;
                    Need(BinaryPrimitives.ReadUInt16LittleEndian(body.AsSpan(off+6))==actors[i].Id&&BinaryPrimitives.ReadUInt32LittleEndian(body.AsSpan(off+8))==actors[i].Code&&body[off+12]==actors[i].Level&&body[off+13]==actors[i].Kind);
                }
                // Confirm the shared Rust row-filter algorithm using the
                // original serializer on real placement IDs only.
                foreach(var killed in new[]{new HashSet<uint>(),new HashSet<uint>{actors[0].Id},new HashSet<uint>{actors[^1].Id},actors.Select(a=>a.Id).ToHashSet()}){
                    var expected=new List<byte>(body.Take(19));
                    var alive=actors.Select((a,i)=>(a,i)).Where(p=>!killed.Contains(p.a.Id)).ToArray();
                    expected[18]=(byte)alive.Length;
                    foreach(var p in alive)expected.AddRange(body.Skip(19+22*p.i).Take(22));
                    expected.AddRange(body.TakeLast(4));
                    Need(expected.SequenceEqual(Packets.StartMap(map,Seed,killed)));
                }
                total+=count;if(boss)bosses++;
            }
            Need(total==78&&bosses==1);
            phase="fixed-clear-content";
            var basis=Enumerable.Range(0,5).Select(d=>Packets.ClearExpFor(Dungeon,1.0,d)).ToArray();
            Need(JsonElement.DeepEquals(frozen.GetProperty("ClearExperience"),JsonSerializer.SerializeToElement(basis))&&basis[0]==16864&&Packets.ExperienceDungeonLevel(Dungeon)==20);
            phase="difficulty-one-exp";
            Need(basis[1]==25946);
            using var combat=typeof(SkyCastleDifficultyOne).Assembly.GetManifestResourceStream("ExistingSkyCastleCombat")!;
            using var combatDoc=JsonDocument.Parse(combat);
            var combatRoot=combatDoc.RootElement;
            Need(combatRoot.GetProperty("SourceCommit").GetString()==Pin&&combatRoot.GetProperty("Dungeon").GetUInt32()==Dungeon);
            using var raw=typeof(DungeonRewards).Assembly.GetManifestResourceStream("FreshRoot.story-drops.json.gz")!;
            using var gz=new GZipStream(raw,CompressionMode.Decompress);
            using var source=JsonDocument.Parse(gz);
            phase="difficulty-one-loot-metadata";
            var sourceDifficulty=source.RootElement.GetProperty("Difficulty");
            Need(JsonElement.DeepEquals(sourceDifficulty,combatRoot.GetProperty("Rules").GetProperty("Difficulty")) && sourceDifficulty.GetArrayLength()==25);
            var flags=BindingFlags.Static|BindingFlags.NonPublic;
            var independent=(IDictionary)typeof(DungeonRewards).GetField("IndependentByMonster",flags)!.GetValue(null)!;
            var fragment=typeof(DungeonRewards).GetMethod("StoryFragmentAt",flags)!;
            var invitation=typeof(DungeonRewards).GetMethod("StoryInvitationSource",flags)!;
            var nonCombat=typeof(DungeonRewards).GetMethod("NonCombatSlot",flags)!;
            var expectedProviders= combatRoot.GetProperty("Independent").EnumerateArray().ToDictionary(x=>x.GetProperty("Monster").GetUInt32(),x=>x.GetProperty("Rows"));
            var seen=new HashSet<uint>();
            foreach(uint map in maps){
                foreach(var a in Packets.BaseRoomMonsters(map)){
                    Need(!(bool)nonCombat.Invoke(null,[map,a.Item2])!);
                    var f=JsonSerializer.SerializeToElement(fragment.Invoke(null,[a.Item2,map]));
                    Need(f.GetProperty("Id").GetInt64()==0);
                    Need(!(bool)invitation.Invoke(null,[Dungeon,0u,map,a.Item2])!);
                    if(independent.Contains(a.Item2)){
                        var rows=JsonSerializer.SerializeToElement(independent[a.Item2]);
                        bool d0=rows.EnumerateArray().Any(row=>row.GetProperty("R0").GetInt32()>0);
                        bool d1=rows.EnumerateArray().Any(row=>row.GetProperty("R1").GetInt32()>0);
                        Need(d0==d1);
                        if(d1){Need(expectedProviders.TryGetValue(a.Item2,out var held)&&JsonElement.DeepEquals(held,rows));seen.Add(a.Item2);}
                    }
                }
            }
            Need(seen.SetEquals(expectedProviders.Keys));
            phase="complete";
            Console.WriteLine("CSHARP_SKY_CASTLE_DIFFICULTY_ONE_CONTENT_PASS rooms=8 actors=78 filter-vectors=32 metadata-only=true rng=false runtime=false");
            return 0;
        }catch{Console.Error.WriteLine("CSHARP_SKY_CASTLE_DIFFICULTY_ONE_CONTENT_FAIL phase="+phase);return 1;}
    }
}
