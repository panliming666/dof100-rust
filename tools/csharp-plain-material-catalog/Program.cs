using System.IO.Compression;
using System.Reflection;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using FreshRoot;

// Read-only projection from the pinned source's own stack and binding methods.
// No server is started, no database is configured, and no client files or
// externally supplied asset state are accepted by this metadata tool.
const string sourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
if(args.Length!=2)throw new ArgumentException("Explicit source binding resource and output TSV required");
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
if(ModCatalog.Data.Binding.Count!=0)throw new InvalidOperationException("Only the unmodified pinned source catalog is allowed");
var capacity=typeof(CharStore).GetMethod("StackCapacity",BindingFlags.Static|BindingFlags.NonPublic)
    ?? throw new InvalidOperationException("Pinned source stack capacity unavailable");
using var source=File.OpenRead(Path.GetFullPath(args[0]));
using var gzip=new GZipStream(source,CompressionMode.Decompress);
var bindings=JsonSerializer.Deserialize<Dictionary<long,string>>(gzip)??throw new InvalidDataException("Missing source binding catalog");
var rows=new SortedDictionary<long,(int Start,long Capacity)>();
foreach(var (item,binding) in bindings){
    if(binding is not ("[free]" or "[account]") || item<=0 || item>=uint.MaxValue) continue;
    // Use the source's own complete plain-material filter. This excludes
    // equipment, fixed/shared pools, timed/periodic material and ambiguity.
    if(!CharStore.IsPlainMoveMaterial(item))continue;
    if(AccountCargoPolicy.Binding(item)!=binding || !AccountCargoPolicy.Allows(item,false) || CharStore.SeparateCopies(item))
        throw new InvalidOperationException("Contradictory ordinary material metadata");
    var range=CharStore.CategoryRange(item);
    var cap=(long)capacity.Invoke(null,[item])!;
    if(range.Start is not (121 or 233)||range.End!=range.Start+55||cap<=1||cap>int.MaxValue)
        throw new InvalidOperationException("Unsupported ordinary material dimensions");
    rows.Add(item,(range.Start,cap));
}
foreach(long item in new long[]{3027,3028,3030,3142,3151,3156})
    if(!rows.TryGetValue(item,out var r)||r.Start!=121||r.Capacity!=int.MaxValue)
        throw new InvalidOperationException("Known ordinary material missing from source projection");
foreach(long item in new long[]{1065,6002,6004,3610,3619,10002610,10002617,10302653})
    if(rows.ContainsKey(item))throw new InvalidOperationException("Special or nonplain template escaped source filter");
var text=new StringBuilder("schema=1\nsource_commit="+sourceCommit+"\nitem\tstart\tcapacity\n");
foreach(var (item,row) in rows)text.Append(item).Append('\t').Append(row.Start).Append('\t').Append(row.Capacity).Append('\n');
var bytes=Encoding.UTF8.GetBytes(text.ToString());
var path=Path.GetFullPath(args[1]);Directory.CreateDirectory(Path.GetDirectoryName(path)!);File.WriteAllBytes(path,bytes);
Console.WriteLine($"CSHARP_PLAIN_MATERIAL_CATALOG_PASS rows={rows.Count} sha256={Convert.ToHexString(SHA256.HashData(bytes)).ToLowerInvariant()}");
