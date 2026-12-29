// Detached reference to the explicit CharStore.RuneWorkshop.ChangeRune
// pre-draw descriptor/socket predicates. Do not invoke the mixed mutating
// source method. Read the original RuneBook descriptors directly.
using FreshRoot;
using System.IO.Compression;
using System.Text.Json;

internal static class RerollShapeObservation
{
    internal static void Run(string path,string pin)
    {
        static void Need(bool ok)
        {
            if(!ok)throw new InvalidDataException("Original reroll shape observation");
        }
        static uint Shape(RuneBook.Entry? source,byte[] sockets)
        {
            if(source==null)return 0;
            if(source.Family>0&&(sockets is not {Length:3} ||
                sockets.Any(c=>c is <1 or >5)||sockets.Distinct().Count()!=3))return 0;
            if(source.Family==0||source.Rarity is not (2 or 3))return 0;
            return source.Family==1?2u:1u;
        }

        using var resource=typeof(RuneBook).Assembly.GetManifestResourceStream("FreshRoot.rune-book.json.gz")!;
        using var stream=new GZipStream(resource,CompressionMode.Decompress);
        using var doc=JsonDocument.Parse(stream);
        var rows=doc.RootElement.GetProperty("Items").EnumerateArray()
            .Select(row=>row.EnumerateArray().Select(v=>v.GetUInt32()).ToArray())
            .OrderBy(row=>row[0]).ToArray();
        using var oldStream=new GZipStream(new MemoryStream(Convert.FromBase64String(File.ReadAllText(path))),CompressionMode.Decompress);
        using var oldDoc=JsonDocument.Parse(oldStream);
        var old=oldDoc.RootElement.GetProperty("Entries").EnumerateArray()
            .ToDictionary(row=>row[0].GetUInt32(),row=>row.EnumerateArray().Select(v=>v.GetUInt32()).ToArray());
        Need(rows.Length==17972&&old.Count==rows.Length&&oldDoc.RootElement.GetProperty("SourceCommit").GetString()==pin);
        Need(rows.All(row=>row.Length==8&&old.TryGetValue(row[0],out var prior)&&row.SequenceEqual(prior)));
        ulong digest=14695981039346656037UL;
        void Add(uint v)
        {
            for(int shift=0;shift<32;shift+=8)digest=unchecked((digest^(byte)(v>>shift))*1099511628211UL);
        }

        int[] counts=new int[3];
        RuneBook.Entry? witness=null;
        foreach(var row in rows)
        {
            var source=RuneBook.Find(row[0])??throw new InvalidDataException("Missing original descriptor");
            Need(source.Item==row[0]&&source.Family==row[1]&&source.Rarity==row[2]&&source.Job==row[3]&&
                source.Grow==row[4]&&source.Skill==row[5]&&source.Level==row[6]&&source.Camp==row[7]);
            uint shape=Shape(source,[5,1,3]);
            if(shape==2)witness??=source;
            counts[shape]++;
            foreach(byte[] invalid in new byte[][]{[],[2,3,2],[1,2,0],[1,2,3,4]})Need(Shape(source,invalid)==0);
            Add(row[0]);Add(shape);
        }
        Need(witness!=null&&counts.SequenceEqual(new[]{16460,882,630})&&digest==0x62ab962b8c64035cUL);
        int valid=0;
        for(byte a=1;a<=5;a++)for(byte b=1;b<=5;b++)for(byte c=1;c<=5;c++)
        {
            bool distinct=a!=b&&a!=c&&b!=c;
            Need((Shape(witness,[a,b,c])==2)==distinct);
            if(distinct)valid++;
        }
        Need(valid==60&&Shape(null,[1,2,3])==0);
        Console.WriteLine($"CSHARP_RUNE_REROLL_SHAPE_PASS descriptors=17972 unsupported={counts[0]} retune-only={counts[1]} both={counts[2]} digest={digest:x16} no-state=true no-db=true");
    }
}
