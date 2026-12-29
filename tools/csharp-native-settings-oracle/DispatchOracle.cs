using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class NativeSettingsDispatchOracle
{
    internal static async Task Run(string output)
    {
        // Match Program.Main before dispatching a real settings failure whose
        // feedback path encodes GB18030 without initializing Packets first.
        Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
        const string pin="c1a8d2be81b08db83ca07f8595bc9188253f1f09";
        const BindingFlags hidden=BindingFlags.Instance|BindingFlags.NonPublic;
        string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??throw new InvalidDataException("Dedicated source connection required");
        var options=new MySqlConnectionStringBuilder(connection);
        if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||
            !Regex.IsMatch(options.Database,"^dnf100_settings_source_[0-9]+$"))throw new InvalidDataException("Dedicated source database required");
        string directory=Path.GetDirectoryName(Path.GetFullPath(output))!;Directory.CreateDirectory(directory);
        var config=new AppConfig();CharStore.InitializeMySql(config);
        var log=new FileLog(Path.Combine(directory,"dispatch-source-log"));
        var store=new CharStore(config,log,Path.Combine(directory,"dispatch-source-world"));
        if(store.Counts()!=(0,0)||!store.CreateAccount("settings_dispatch","fixture-only"))throw new InvalidDataException("Fresh source database required");
        var first=store.CreateCharacter("settings_dispatch","选项甲",0,0,0)??throw new InvalidDataException("First source character");
        var second=store.CreateCharacter("settings_dispatch","选项乙",0,1,0)??throw new InvalidDataException("Second source character");
        var host=new GameServer(config,store,log,new AuthPending());
        var dispatch=typeof(GameServer).GetMethod("DispatchCoreAsync",hidden)!;
        var register=typeof(GameServer).GetMethod("RegisterOnline",hidden)!;
        using var stream=new MemoryStream();
        var session=new GameSession{Authed=true,Account=first.AccountId,Roster=store.ListCharacters(first.AccountId),Phase="CharacterList",NativeOptionsAccount=first.AccountId,Stream=stream,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
        using var sql=new MySqlConnection(connection);sql.Open();
        void Sql(string text){using var command=new MySqlCommand(text,sql);command.ExecuteNonQuery();}
        object Snapshot()
        {
            using var command=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql);
            using var reader=command.ExecuteReader();if(!reader.Read())throw new InvalidDataException("Missing world");
            return new{Revision=reader.GetInt64(0),Globals=JsonNode.Parse(reader.GetString(1)),Characters=store.ListCharacters(first.AccountId)};
        }
        var cases=new List<object>();
        async Task Step(string name,ushort opcode,byte[] body,bool saveFault=false)
        {
            var before=Snapshot();int? selected=session.Selected?.Id;
            var beforeOptions=store.ReadNativeOptions(first.AccountId);
            stream.SetLength(0);stream.Position=0;
            if(saveFault)Sql("CREATE TRIGGER reject_settings_dispatch BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='CI source settings failure'");
            string? error=null;
            try
            {
                try{await(Task)dispatch.Invoke(host,[stream,session,"settings-source",opcode,body,null,null])!;}
                catch(Exception ex){error=(ex is TargetInvocationException ? ex.InnerException! : ex).GetType().Name;}
            }
            finally{if(saveFault)Sql("DROP TRIGGER reject_settings_dispatch");}
            using var capture=new MemoryStream(stream.ToArray(),writable:false);
            var frames=new List<byte[]>();
            while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));
            var afterOptions=store.ReadNativeOptions(first.AccountId);
            cases.Add(new{Name=name,Opcode=opcode,Body=body,Selected=selected,Level=session.Selected?.Level,
                HideStory=store.ClientViews().HideStory,SaveFault=saveFault,Error=error,Before=before,After=Snapshot(),
                BeforeOptions=beforeOptions,AfterOptions=afterOptions,Frames=frames});
        }
        await Step("unselected-skip",1417,[0,0]);
        await Step("unselected-tracking",498,[0]);
        session.Selected=first;session.Phase="Town";register.Invoke(host,[session]);
        await Step("hidden-story",1438,[99,0,0,0]);
        await Step("skip-first",1417,[0,0]);
        await Step("skip-repeat",1417,[0,0]);
        await Step("skip-invalid",1417,[255,255]);
        await Step("tracking-first",498,[2,2,0,0,0,1,0,0,0]);
        await Step("tracking-repeat",498,[2,2,0,0,0,1,0,0,0]);
        await Step("tracking-invalid",498,[2,1,0,0,0,1,0,0,0]);
        await Step("tracking-clear",498,[0]);
        store.SaveClientViews(new(0,false));
        await Step("visible-story-level-not-body",1438,[99,0,0,0]);
        await Step("visible-story-repeat",1438,[]);
        await Step("skip-save-failure",1417,[1,0],saveFault:true);
        await Step("tracking-save-failure",498,[1,3,0,0,0],saveFault:true);
        session.Selected=second;register.Invoke(host,[session]);
        await Step("story-save-failure",1438,[],saveFault:true);
        await Step("story-sibling-success",1438,[255]);
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=pin,Cases=cases}));
        Console.WriteLine($"CSHARP_NATIVE_SETTINGS_DISPATCH_PASS cases={cases.Count}");
    }
}
