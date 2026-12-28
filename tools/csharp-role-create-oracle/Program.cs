using System.Reflection;
using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;
const string pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
if(args.Length!=1)throw new ArgumentException("explicit output path required");
string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??throw new InvalidOperationException("Isolated source database required");
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||!Regex.IsMatch(options.Database,"^dnf100_role_create_source_[0-9]+$")||string.IsNullOrEmpty(options.Password))throw new InvalidOperationException("only isolated loopback fixture");
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);var encoding=Encoding.GetEncoding(54936);
var dir=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"source-world"));
const string primary="weekly_roster_owner",secondary="synthetic_create_other",password="economy-test-only";
if(store.Counts()!=(0,0)||!store.CreateAccount(primary,password)||!store.CreateAccount(secondary,password))throw new InvalidOperationException("empty fixture");
var commit=typeof(CharStore).GetMethod("CommitCharacterState",BindingFlags.Instance|BindingFlags.NonPublic,null,[typeof(CharRow),typeof(string)],null)!;
var initialA=store.CreateCharacter(primary,"KeepA",0,2,0)!;var initialB=store.CreateCharacter(secondary,"KeepB",0,3,0)!;
var state=JsonNode.Parse(initialA.StateJson)!.AsObject();state["character_rename"]=JsonSerializer.SerializeToNode(new RenameEntitlement(0,0,0,new(){{"ReservedA",DateTimeOffset.UtcNow.ToUnixTimeSeconds()+86400}}));
if(commit.Invoke(store,[initialA,state.ToJsonString()])==null)throw new InvalidOperationException("fixture reserve");
using var sql=new MySqlConnection(connection);sql.Open();
string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
void Sql(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}
long Rev()=>long.Parse(Scalar("SELECT revision FROM cn100_world"));
CharRow[] Roles()=>Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value").Select(s=>JsonSerializer.Deserialize<CharRow>(s)!).ToArray();
object Capture()=>new{Revision=Rev(),Globals=JsonNode.Parse(Scalar("SELECT globals_json FROM cn100_world")),Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value").Select(s=>JsonNode.Parse(s)).ToArray(),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value").Select(s=>JsonNode.Parse(s)).ToArray()};
var initial=Capture();
var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();var game=new GameServer(cfg,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
ushort seq=0;
byte[] Packet(ushort op,byte[] body){var frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),op);BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),seq++);body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));return frame;}
async Task<byte[][]> Exchange(NetworkStream wire,ushort op,byte[] body){
    await wire.WriteAsync(Packet(op,body));await wire.WriteAsync(Packet(637,[]));var frames=new List<byte[]>();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));
    for(int i=0;i<300;i++){var frame=await Wire.ReadServerFrameAsync(wire,timeout.Token);if(frame[0]==1&&BitConverter.ToUInt16(frame,1)==637)return frames.ToArray();frames.Add(frame);}
    throw new InvalidOperationException("source barrier missing");
}
async Task<TcpClient> Connect(string account,string mac){
    seq=0;byte[] body=JsonSerializer.SerializeToUtf8Bytes(new{account,password,mac});
    using(var client=new TcpClient()){await client.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=client.GetStream();byte[] header=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");await wire.WriteAsync(header);await wire.WriteAsync(body);using var response=new MemoryStream();await wire.CopyToAsync(response);if(!Encoding.UTF8.GetString(response.ToArray()).Contains("200"))throw new InvalidOperationException("source auth");}
    var tcp=new TcpClient();await tcp.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var stream=tcp.GetStream();
    using(var cancel=new CancellationTokenSource(TimeSpan.FromSeconds(20)))await Wire.ReadServerFrameAsync(stream,cancel.Token);
    await stream.WriteAsync(Packet(585,[..new byte[8],..Encoding.ASCII.GetBytes(mac)]));
    var roster=await Exchange(stream,8,[]);if(!roster.Any(p=>p[0]==0&&BitConverter.ToUInt16(p,1)==2))throw new InvalidOperationException("source roster");
    return tcp;
}
byte[] Body(byte job,string name,byte branch,bool extended=false){var raw=encoding.GetBytes(name);return [job,..BitConverter.GetBytes(raw.Length),..raw,..new byte[extended?6:2],255,0,..BitConverter.GetBytes((uint)branch)];}
var cases=new List<object>();int matrixSuccess=0;
async Task Case(NetworkStream wire,string account,string label,byte[] body,bool success,bool matrix=false){
    var before=Roles();long revision=Rev(),now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    var frames=await Exchange(wire,5,body);var ack=frames.Single(p=>p[0]==1&&BitConverter.ToUInt16(p,1)==5);var rows=Roles();
    if((ack[16]==1)!=success||Rev()!=revision+(success?1:0))throw new InvalidOperationException("source C5 result "+label);
    CharRow? made=null;
    if(success){
        made=rows.Single(r=>!before.Any(old=>old.Id==r.Id));if(made.AccountId!=account||!before.All(old=>rows.Contains(old)))throw new InvalidOperationException("source role isolation");
        int index=Array.FindIndex(rows.Where(r=>r.AccountId==account).OrderBy(r=>r.Slot).ToArray(),r=>r.Id==made.Id);
        if(BitConverter.ToUInt16(ack,17)!=index)throw new InvalidOperationException("source C5 index");
        now=CharStore.GetCreated(made);if(matrix)matrixSuccess++;
        if(frames.Count(p=>p[0]==0&&BitConverter.ToUInt16(p,1)==2)!=1)throw new InvalidOperationException("source one roster");
    }else if(!before.SequenceEqual(rows))throw new InvalidOperationException("source rejected C5 mutated roles");
    cases.Add(new{Account=account,Label=label,Body=body,Saved=success,Now=now,BeforeRevision=revision,AfterRevision=Rev(),Created=made,Frames=frames});
}
try{
    foreach(var (account,mac,start,end) in new[]{(primary,"aabbccddef41",0,8),(secondary,"aabbccddef42",8,16)}){
        using var client=await Connect(account,mac);var wire=client.GetStream();
        for(int job=start;job<end;job++)for(int branch=0;branch<6;branch++){
            bool valid=SkillBranches.HasBranch(job,CharStore.NormalizeCareer(job,(byte)branch));
            await Case(wire,account,$"J{job:D2}B{branch}",Body((byte)job,$"J{job:D2}B{branch}",(byte)branch,extended:branch%2==1),valid,true);
        }
        if(account==primary){
            await Case(wire,account,"duplicate-own",Body(0,"keepa",0),false);
            await Case(wire,account,"duplicate-other",Body(0,"keepb",0),false);
            await Case(wire,account,"reserved-global",Body(0,"reserveda",0),false);
            await Case(wire,account,"invalid-job",Body(16,"BadJob",0),false);
            await Case(wire,account,"blank-name",Body(0,"　",0),false);
            await Case(wire,account,"short",new byte[]{0},false);
            await Case(wire,account,"invalid-branch",Body(0,"WrongOpt",6),false);
            await Case(wire,account,"valid-chinese",Body(0,"角色甲",0),true);
            while(store.ListCharacters(account).Count<50){
                int n=store.ListCharacters(account).Count;
                await Case(wire,account,"fill-"+n,Body(0,"Fill"+n,0),true);
            }
            await Case(wire,account,"capacity",Body(0,"FullName",0),false);
        }
        await wire.WriteAsync(Packet(3,[0]));
    }
    if(matrixSuccess!=79)throw new InvalidOperationException("source raw career matrix "+matrixSuccess);
    var beforeFault=Capture();var beforeRows=Roles();var beforeRev=Rev();
    Sql("CREATE TRIGGER role_create_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated role creation rollback'");
    try{try{if(store.CreateCharacter(secondary,"Faulted",0,49,0)!=null)throw new InvalidOperationException("unexpected accepted source fault");}catch(MySqlException){}catch(System.IO.IOException){}}
    finally{Sql("DROP TRIGGER role_create_fault");}
    if(Rev()!=beforeRev||!Roles().SequenceEqual(beforeRows))throw new InvalidOperationException("source role creation rollback");
    using(var client=await Connect(secondary,"aabbccddef43")){
        await Case(client.GetStream(),secondary,"fault-retry",Body(0,"Faulted",0),true);
        await client.GetStream().WriteAsync(Packet(3,[0]));
    }
    File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=pin,Initial=initial,Cases=cases,MatrixSuccess=matrixSuccess,BeforeFault=beforeFault,Final=Capture()}));
    Console.WriteLine($"CSHARP_ROLE_CREATE_PASS matrix=96 valid=79 cases={cases.Count} authenticated=true capacity=true rollback=true");
}finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
