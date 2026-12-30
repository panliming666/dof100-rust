using FreshRoot;
using System.Text.Json;
using System.Text.RegularExpressions;

// Actual fixed original pure GmCatalog callback, no actor, authorization
// route, account, storage, reward, or item action.
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
static void Need(bool ok,string stage){if(!ok)throw new InvalidOperationException("Original ticket catalogue: "+stage);}
Need(args.Length==1&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"fixed source");
string rust=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
Need(Regex.IsMatch(rust,"^[a-f0-9]{40}$"),"fixed native reference");
string output=Path.GetFullPath(args[0]);
Need(Path.GetFileName(output)=="source.json"&&Path.GetFileName(Path.GetDirectoryName(output)!).StartsWith("g030-ticket-catalog-")&&!File.Exists(output),"private new source receipt");
Need(Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")==null,"no source database connection");
var actual=CompletionTickets.GmCatalog();
Need(actual.Length==27,"source actual 27 active entries");
using var file=new FileStream(output,FileMode.CreateNew,FileAccess.Write,FileShare.None);
JsonSerializer.Serialize(file,new{SourceCommit=Pin,RustCommit=rust,Scope="source-static-completion-ticket-catalogue",Catalog=actual});
Console.WriteLine("CSHARP_G030_TICKET_CATALOG_PASS source_active=27 static_read=true no_db=true no_grant=true");
