// Detached static source comparison. No roles, inventory, grants, or saves.
using FreshRoot;
using System.IO.Compression;
using System.Text.Json;

internal static class UpgradeObservation
{
    internal static void Run(string catalogPath, string pin)
    {
        static void Need(bool ok)
        {
            if(!ok)throw new InvalidDataException("Original rune upgrade observation");
        }

        using var resource=typeof(RuneBook).Assembly.GetManifestResourceStream("FreshRoot.rune-book.json.gz")!;
        using var stream=new GZipStream(resource,CompressionMode.Decompress);
        using var doc=JsonDocument.Parse(stream);
        var rows=doc.RootElement.GetProperty("Items").EnumerateArray()
            .Select(row=>row.EnumerateArray().Select(v=>v.GetUInt32()).ToArray())
            .OrderBy(row=>row[0]).ToArray();
        using var oldStream=new GZipStream(new MemoryStream(Convert.FromBase64String(File.ReadAllText(catalogPath))),CompressionMode.Decompress);
        using var oldDoc=JsonDocument.Parse(oldStream);
        var old=oldDoc.RootElement.GetProperty("Entries").EnumerateArray()
            .ToDictionary(row=>row[0].GetUInt32(),row=>row.EnumerateArray().Select(v=>v.GetUInt32()).ToArray());
        Need(rows.Length==17972&&old.Count==rows.Length&&oldDoc.RootElement.GetProperty("SourceCommit").GetString()==pin);
        Need(rows.All(row=>row.Length==8&&old.TryGetValue(row[0],out var prior)&&row.SequenceEqual(prior)));
        var pools=rows.GroupBy(row=>(row[1],row[2],row[3],row[4],row[5],row[7]))
            .ToDictionary(g=>g.Key,g=>g.ToArray());
        ulong digest=14695981039346656037UL;
        void Add(uint value)
        {
            for(int shift=0;shift<32;shift+=8)digest=unchecked((digest^(byte)(value>>shift))*1099511628211UL);
        }

        int stones=0,runes=0,absent=0;
        foreach(var row in rows)
        {
            var source=RuneBook.Find(row[0])??throw new InvalidDataException("Missing original descriptor");
            Need(source.Item==row[0]&&source.Family==row[1]&&source.Rarity==row[2]&&source.Job==row[3]&&
                source.Grow==row[4]&&source.Skill==row[5]&&source.Level==row[6]&&source.Camp==row[7]);
            var result=RuneBook.UpgradeOf(source);
            bool stone=source is {Family:1,Rarity:3},rune=source is {Family:0,Rarity:2};
            if(stone||rune)
            {
                Need(pools.TryGetValue((stone?2u:0u,3u,row[3],row[4],row[5],row[7]),out var matches)&&matches.Length==1);
                Need(result!=null&&result.Item==matches![0][0]);
                Need(RuneBook.UpgradeOf(source with {Skill=-1})==null);
                if(stone)stones++;else runes++;
            }
            else
            {
                Need(result==null);
                absent++;
            }
            Add(row[0]);Add(result?.Item??0u);
        }
        Need(stones==315&&runes==4115&&absent==13542&&digest==0x51e301483dfdf8f2UL);
        Console.WriteLine($"CSHARP_RUNE_UPGRADE_OBSERVATION_PASS descriptors={rows.Length} stones={stones} runes={runes} absent={absent} digest={digest:x16} no-state=true no-db=true");
    }
}
