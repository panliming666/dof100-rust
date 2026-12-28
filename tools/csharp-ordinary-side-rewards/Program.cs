using System.IO.Compression;
using System.Security.Cryptography;
using System.Text.Json;
using FreshRoot;

// Three exact ordinary source side-task reward metadata entries only.
// Detached numeric/class sample math: no account, store, task acceptance,
// item grant, persistent role or reward application.
const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
static void Need(bool ok) {
    if(!ok)throw new InvalidDataException("Unexpected original ordinary side reward rule");
}
Need(args.Length==1&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
using var raw=typeof(QuestRewards).Assembly.GetManifestResourceStream("FreshRoot.quest-rewards.json.gz")
    ??throw new InvalidDataException("Original reward resource missing");
using var gzip=new GZipStream(raw,CompressionMode.Decompress);
using var json=JsonDocument.Parse(gzip);
var root=json.RootElement;
static string Digest(JsonElement value)=>
    Convert.ToHexString(SHA256.HashData(JsonSerializer.SerializeToUtf8Bytes(value))).ToLowerInvariant();
var subjects=new[]{(Quest:4849u,Minimum:89,Job:3,Branch:0),(Quest:12746u,Minimum:86,Job:12,Branch:1),(Quest:12791u,Minimum:86,Job:12,Branch:2)};
var entries=new Dictionary<uint,QuestRewards.QuestEntry>();
var samples=new List<object>();
foreach(var q in subjects){
    var entry=root.GetProperty("Quests").GetProperty(q.Quest.ToString()).Deserialize<QuestRewards.QuestEntry>()
        ??throw new InvalidDataException("Original reward metadata missing");
    Need(entry.Lv==q.Minimum&&entry.Exp>0&&entry.Ign==0&&entry.Epic==0&&entry.Gold==0);
    Need(entry.Fix!=null&&entry.Fix.Length==0&&entry.Sel!=null&&entry.Sel.Length==0);
    Need(EpicQuests.ClearObjective(q.Quest) is not {Percent:>0});
    entries.Add(q.Quest,entry);
    for(int level=q.Minimum;level<100;level++){
        // The only source state is the numeric career branch required for
        // the detached original Resolve; there is no quest-progress field.
        string state=JsonSerializer.Serialize(new{grow_type=q.Branch});
        var row=new CharRow(0,"",0,"",level,q.Job,state);
        Need(QuestCatalog.CharacterEligible(row,q.Quest));
        var resolved=QuestRewards.Resolve(row,q.Quest,0)??throw new InvalidDataException("Original reward resolution failed");
        Need(resolved.Items.Count==0&&row.StateJson==state);
        samples.Add(new{q.Quest,Level=level,q.Job,q.Branch,resolved.Exp,resolved.Gold,Items=0});
    }
}
Need(entries.Count==3&&samples.Count==39);
using var target=new FileStream(Path.GetFullPath(args[0]),FileMode.CreateNew,FileAccess.Write,FileShare.None);
JsonSerializer.Serialize(target,new{
    SourceCommit=Pin,Entries=entries,
    ExpTableSha256=Digest(root.GetProperty("ExpTable")),
    GoldTableSha256=Digest(root.GetProperty("GoldTable")),
    Samples=samples
});
Console.WriteLine("CSHARP_ORDINARY_SIDE_REWARDS_METADATA_PASS quests=3 samples=39 items=0 no-state=true");
