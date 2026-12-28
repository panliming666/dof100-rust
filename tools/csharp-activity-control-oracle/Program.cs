using FreshRoot;
using System.Text.Json;

if(args.Length != 1) throw new ArgumentException("output JSON path required");
string dir=Path.Combine(Path.GetTempPath(), "dof100-activity-control-"+Guid.NewGuid().ToString("N"));
Directory.CreateDirectory(dir);
try
{
    string path=Path.Combine(dir,"activities.json");
    var initial=new ActivityControl(dir).Read();
    bool initialReadOnly=!File.Exists(path);
    string legacy="""
        {"Revision":17,"MasterEnabled":true,"Events":[
            {"Id":2347,"Name":"在线福利","Enabled":true},
            {"Id":2107,"Name":"刃影之歌","Enabled":false},
            {"Id":320,"Name":"自定义名称","Enabled":true},
            {"Id":2403,"Name":"既有祈愿","Enabled":false},
            {"Id":2208,"Name":"累计签到","Enabled":false,"StartUtc":"2024-01-01T00:00:00+08:00","EndUtc":"2024-02-01T00:00:00+08:00"}
        ]}
        """;
    File.WriteAllText(path,legacy);
    var control=new ActivityControl(dir);
    var migrated=control.Read();
    bool migrationReadOnly=File.ReadAllText(path)==legacy;
    ActivityControl.Entry[] changes=[
        new(2208,"  累计签到  ",true,new DateTimeOffset(2026,1,1,0,0,0,TimeSpan.Zero),
            new DateTimeOffset(2026,2,1,0,0,0,TimeSpan.Zero)),
        new(60000,"新配置",false)
    ];
    var next=control.Update(17,true,changes);
    string persisted=File.ReadAllText(path);
    bool staleRejected=false, invalidRejected=false;
    try { control.Update(17,false,[]); } catch(InvalidDataException) { staleRejected=true; }
    try { control.Update(18,false,[new(1," ",true)]); } catch(InvalidDataException) { invalidRejected=true; }
    if(!initialReadOnly || !migrationReadOnly || !staleRejected || !invalidRejected ||
       File.ReadAllText(path)!=persisted) throw new InvalidOperationException("unexpected source config behavior");
    var reopened=new ActivityControl(dir).Read();
    File.WriteAllText(args[0],JsonSerializer.Serialize(new {
        Initial=initial, Legacy=legacy, Migrated=migrated, Changes=changes,
        Next=next, Persisted=persisted, Reopened=reopened, StaleRejected=staleRejected,
        InvalidRejected=invalidRejected, NoInitialWrite=initialReadOnly, NoMigrationWrite=migrationReadOnly
    },new JsonSerializerOptions { WriteIndented=true }));
    Console.WriteLine("ACTIVITY_CONTROL_SOURCE_PASS");
}
finally { Directory.Delete(dir,true); }
