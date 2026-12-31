// Fixed public C# ordinary map10 settlement input table only.
// No character, current activity, card draw, reward or state is created.
using System.Text.Json;
using FreshRoot;

internal static class SkyCastleBaseClearContent
{
    private const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
    private static void Need(bool value){if(!value)throw new InvalidDataException();}
    public static int Main(string[] args){
        string phase="source-pin";
        try{
            Need(args.Length==1&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
            phase="source-ordinary-clear";
            using var input=typeof(SkyCastleBaseClearContent).Assembly.GetManifestResourceStream("FrozenSkyCastleBase")!;
            using var original=JsonDocument.Parse(input);
            var root=original.RootElement;
            Need(root.GetProperty("Schema").GetInt32()==1&&root.GetProperty("SourceCommit").GetString()=="68d38fbd5e2a26e6cbef6a500325a27299ddac1f"&&root.GetProperty("Dungeon").GetUInt32()==10);
            Need(Packets.ExperienceDungeonLevel(10)==20&&!StoryEntry.NoCombatExp(10)&&!StoryEntry.NoResultCard(10));
            var clear=Enumerable.Range(0,5).Select(d=>{
                uint amount=Packets.ClearExpFor(10,1.0,d);
                uint basis=checked(amount*3u);
                var adventure=Enumerable.Range(0,101).Select(l=>new{Level=l,Experience=AdventureRules.ClearReward(basis,l)}).ToArray();
                return new{Difficulty=d,Base=amount,Basis=basis,Adventure=adventure};
            }).ToArray();
            Need(JsonElement.DeepEquals(root.GetProperty("ClearExperience"),JsonSerializer.SerializeToElement(clear.Select(r=>r.Base).ToArray()))&&clear[0].Base==16864&&clear[0].Basis==50592);
            Need(clear.All(r=>r.Adventure.Length==101&&r.Basis>0&&r.Adventure.All(a=>a.Experience>=r.Basis)));
            phase="private-output";
            using var target=new FileStream(Path.GetFullPath(args[0]),FileMode.CreateNew,FileAccess.Write,FileShare.None);
            JsonSerializer.Serialize(target,new{Schema=1,SourceCommit=Pin,Dungeon=10,Level=20,Clear=clear});
            Console.WriteLine("CSHARP_SKY_CASTLE_BASE_CLEAR_PASS difficulties=5 adventure-vectors=505 normal-basis=50592");
            return 0;
        }catch{Console.Error.WriteLine("CSHARP_SKY_CASTLE_BASE_CLEAR_FAIL phase="+phase);return 1;}
    }
}
