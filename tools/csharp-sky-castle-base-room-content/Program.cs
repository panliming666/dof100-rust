// Export only the fixed public-source ordinary Sky Castle base room bodies.
// All placement bytes come from the original Packets serializers, not a
// constructed role, transport, eligibility flag, or private PVF resource.
using System.Buffers.Binary;
using System.Text.Json;
using FreshRoot;

internal static class SkyCastleBaseContent
{
    private const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
    private const string ExistingPin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
    private const uint Dungeon=10;
    private const uint Seed=523124044;
    private static void Need(bool value){if(!value)throw new InvalidDataException();}
    public static int Main(string[] args){
        string phase="source-pin";
        try{
            Need(args.Length==1&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
            phase="fixed-base";
            using var input=typeof(SkyCastleBaseContent).Assembly.GetManifestResourceStream("ExistingSkyCastleBase")!;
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
            phase="fixed-room-content";
            var ordinary=new List<object>();
            var records=new List<object>();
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
                ordinary.Add(new{Id=map,X=x,Y=y,Layer=false});
                records.Add(new{Map=map,Body29=body,RoomMonsterCount=count,BossRoom=boss,Actors=actors});
                total+=count;if(boss)bosses++;
            }
            Need(total==78&&bosses==1);
            phase="fixed-clear-content";
            var basis=Enumerable.Range(0,5).Select(d=>Packets.ClearExpFor(Dungeon,1.0,d)).ToArray();
            Need(JsonElement.DeepEquals(frozen.GetProperty("ClearExperience"),JsonSerializer.SerializeToElement(basis))&&basis[0]==16864&&Packets.ExperienceDungeonLevel(Dungeon)==20);
            phase="private-output";
            using var file=new FileStream(Path.GetFullPath(args[0]),FileMode.CreateNew,FileAccess.Write,FileShare.None);
            JsonSerializer.Serialize(file,new{Schema=1,SourceCommit=Pin,Dungeon,Level=20,FirstMap=maps[0],Body28=body28,Ordinary=ordinary,Maps=records,ClearExperience=basis});
            Console.WriteLine("CSHARP_SKY_CASTLE_BASE_CONTENT_PASS rooms=8 actors=78 filter-vectors=32 maze=1 difficulty=0");
            return 0;
        }catch{Console.Error.WriteLine("CSHARP_SKY_CASTLE_BASE_CONTENT_FAIL phase="+phase);return 1;}
    }
}
