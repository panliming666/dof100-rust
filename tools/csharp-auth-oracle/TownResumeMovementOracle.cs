using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

// Source commands and SQL execute only in the existing isolated preview.
// Per-frame observations prove the original before/after scene save boundary.
internal static class NativeTownResumeMovementOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private const string Commit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
    private static readonly MethodInfo Save=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
    private static JsonElement World(string sql){using var db=new MySqlConnection(sql);db.Open();using var cmd=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",db);return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);}
    private static long Revision(string sql){using var db=new MySqlConnection(sql);db.Open();using var cmd=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",db);return Convert.ToInt64(cmd.ExecuteScalar());}
    private static CharRow Physical(string sql,int id){using var db=new MySqlConnection(sql);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id",db);cmd.Parameters.AddWithValue("id",id);return JsonSerializer.Deserialize<CharRow>((string)cmd.ExecuteScalar()!)!;}
    private static JsonElement Account(string sql,string id){using var db=new MySqlConnection(sql);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_accounts WHERE account_id=@id",db);cmd.Parameters.AddWithValue("id",id);return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);}
    private static void Fault(string sql,bool enabled){using var db=new MySqlConnection(sql);db.Open();using var cmd=new MySqlCommand(enabled?"CREATE TRIGGER native_resume_movement_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='town resume movement rollback proof'":"DROP TRIGGER IF EXISTS native_resume_movement_fault",db);cmd.ExecuteNonQuery();}
    // Source WriteNativeAsync closes the original transport after IOException.
    // ToArray retains its written prefix; decode a separate read-only reader.
    private static async Task<byte[][]> Frames(MemoryStream stream){using var captured=new MemoryStream(stream.ToArray(),writable:false);var result=new List<byte[]>();while(captured.Position<captured.Length)result.Add(await Wire.ReadServerFrameAsync(captured,CancellationToken.None));return result.ToArray();}
    private static byte[] Move(int x,int y,byte dir=5){var body=new byte[7];BitConverter.GetBytes((ushort)x).CopyTo(body,0);BitConverter.GetBytes((ushort)y).CopyTo(body,2);body[4]=dir;return body;}
    private static byte[] Area(uint town,byte area,int x,int y,byte dir=5,int length=20){var body=new byte[length];BitConverter.GetBytes(town).CopyTo(body,0);body[4]=area;BitConverter.GetBytes((ushort)x).CopyTo(body,5);BitConverter.GetBytes((ushort)y).CopyTo(body,7);if(length>9)body[9]=dir;return body;}
    private sealed class ObservedStream:MemoryStream {
        internal Func<object>? Observe;internal readonly List<object> Published=new();
        internal ushort? FailOpcode;internal int FailedWrites;
        public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){token.ThrowIfCancellationRequested();if(buffer.Span[0]==0&&FailOpcode==BitConverter.ToUInt16(buffer.Span[1..3])){FailedWrites++;throw new IOException("original town resume area publication boundary");}base.Write(buffer.Span);if(Observe!=null)Published.Add(new{Frame=buffer.ToArray(),State=Observe()});return ValueTask.CompletedTask;}
        internal void Reset(){SetLength(0);Position=0;Published.Clear();FailedWrites=0;}
    }
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype)
    {
        var metadata=JsonSerializer.SerializeToElement(NativeTownResumeOracle.Metadata(prototype));
        var quests=metadata.GetProperty("Regions").EnumerateArray().Select(e=>e.GetProperty("Rule").GetProperty("Quest").GetUInt32()).Where(q=>q!=0).Concat(new uint[]{6201,12353}).Distinct().ToArray();
        var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;
        var cases=new List<object>();var admissions=new List<object>();
        for(int variant=0;variant<18;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"town-resume-movement-preview"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;var seed=NativeSwitchLoadingOracle.Seed(fixture.Store,prototype,2);var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new ObservedStream();var s=new GameSession{Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            try{
                await(Task)dispatch.Invoke(game,[stream,s,"town-resume-movement-setup",(ushort)4,BitConverter.GetBytes(checked((ushort)s.Roster.FindIndex(r=>r.Id==seed.Id)))])!;
                var data=JsonNode.Parse(s.Selected!.StateJson)!.AsObject();data["tutorial_finished"]=true;data["completed_quests"]=JsonSerializer.SerializeToNode(quests);data["last_public_town"]=variant==5?new JsonObject():JsonSerializer.SerializeToNode(new TownResume(39,0,600,220,5));s.Selected=(CharRow?)Save.Invoke(fixture.Store,[s.Selected,data.ToJsonString()])??throw new InvalidDataException("Original movement seed commit rejected");s.Roster=fixture.Store.ListCharacters(seed.AccountId);
                s.Phase=variant==11?"Dungeon":"Town";s.Town=variant is 2 or 3 or 4?39u:38u;s.Area=variant is 2 or 3 or 4?0u:1u;s.X=s.Town==39?600:450;s.Y=s.Town==39?220:234;s.Dir=5;s.InLoginRoom=s.Town==38;s.BackpackInitSent=true;s.ChannelEntryAreaPending=false;s.SeriaEntryTown=0;s.SeriaDoorSentUntil=0;s.SeriaMotion=null;s.PendingStoryWalk=null;s.SpecialRunKind=variant==9?(byte)1:(byte)0;
                ushort opcode=variant is 0 or 3 or 5 or 9 or 10 or 12 or 14 or 15?(ushort)35:(ushort)36;byte[] body=opcode==35?Move(450,330,2):Area(38,0,622,196);bool held=variant==6;
                if(variant==2)body=Area(38,1,450,234);if(variant==3)body=Move(620,220,255);if(variant==4)body=Area(40,0,470,180);if(variant is 10 or 12){s.Town=variant==10?39u:9u;s.Area=0;s.X=variant==10?582:215;s.Y=variant==10?177:210;s.InLoginRoom=false;s.SeriaDoorSentUntil=Environment.TickCount64+10000;body=Move(450,360);}
                if(variant==13){s.Town=39;s.Area=0;s.X=600;s.Y=220;s.InLoginRoom=false;body=Area(39,0,600,220);}
                long tick=Environment.TickCount64;if(held){opcode=0;body=[];s.Y=250;s.Dir=2;s.SeriaMotion=new(seed.Id,450,250,110,tick-600);}
                if(variant==7){var changed=JsonNode.Parse(s.Selected!.StateJson)!.AsObject();changed["gold"]=CharStore.GetGold(s.Selected)+1;if(Save.Invoke(fixture.Store,[fixture.Store.FindCharacter(seed.Id),changed.ToJsonString()])==null)throw new InvalidDataException("Original movement stale seed rejected");}
                var selected=s.Selected!;var before=NativeTownMovementOracle.View(s);var physical=Physical(sql,seed.Id);var world=World(sql);long revision=Revision(sql),now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();bool owner=(bool)current.Invoke(game,[s])!;stream.Reset();stream.Observe=()=>new{Runtime=NativeTownMovementOracle.View(s),Selected=s.Selected,PhysicalRow=Physical(sql,seed.Id),Revision=Revision(sql),World=World(sql)};
                ushort? failedOpcode=variant is 14 or 16?(ushort)23:variant is 15 or 17?(ushort)24:null;stream.FailOpcode=failedOpcode;string? error=null;
                if(variant==8)Fault(sql,true);try{if(held)await(Task)typeof(GameServer).GetMethod("CheckHeldSeriaDoorAsync",Private)!.Invoke(game,[stream,s])!;else{var args=new object?[core.GetParameters().Length];args[0]=stream;args[1]=s;args[2]="town-resume-movement-source";args[3]=opcode;args[4]=body;await(Task)core.Invoke(game,args)!;}}catch(Exception ex){error=ex.GetBaseException().GetType().FullName;}finally{stream.Observe=null;stream.FailOpcode=null;if(variant==8)Fault(sql,false);}
                if(failedOpcode!=null&&(error!=typeof(IOException).FullName||stream.FailedWrites!=1)||failedOpcode==null&&error!=null)throw new InvalidDataException("Original town resume movement publication result differed from the requested stream boundary");
                if(variant==17&&(opcode!=36||Revision(sql)!=revision+1||stream.Published.Count!=1))throw new InvalidDataException("Original C36 N24 failure must keep the saved N23 prefix");
                if(s.SeriaDoorSentUntil>0&&variant is not(10 or 12))tick=s.SeriaDoorSentUntil-2000;
                cases.Add(new{Name=$"resume-movement-{variant}",Variant=variant,Opcode=opcode,Body=body,Held=held,Tick=tick,Now=now,CurrentOwner=owner,ChannelType=22,SpecialRunKind=variant==9?1:0,BladeRestricted=false,Account=Account(sql,seed.AccountId),Characters=new[]{physical},PhysicalBeforeRow=physical,SelectedBefore=selected,BeforeRuntime=before,BeforeWorld=world,BeforeRevision=revision,AfterRuntime=NativeTownMovementOracle.View(s),PhysicalAfterRow=Physical(sql,seed.Id),SelectedAfter=s.Selected,AfterWorld=World(sql),AfterRevision=Revision(sql),Frames=await Frames(stream),Published=stream.Published.ToArray(),SqlFault=variant==8,Stale=variant==7,FailedPublishOpcode=failedOpcode,TransportException=error,FailedWrites=stream.FailedWrites});
            }finally{stream.Observe=null;s.Stream=null;unregister.Invoke(game,[s]);}
        }
        foreach(var (name,value) in new(string,JsonNode?)[]{("null",null),("string",JsonValue.Create("bad")),("empty-object",new JsonObject()),("bad-number",new JsonObject{["Town"]="bad"}),("boolean",JsonValue.Create(true)),("array",new JsonArray(1)),("invalid-dir",JsonSerializer.SerializeToNode(new TownResume(39,0,600,220,255)))}){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"town-resume-admission-preview"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;var row=fixture.Store.CreateCharacter(prototype.AccountId,"城镇准入源",0,1,0)??throw new InvalidDataException("Original admission role creation rejected");NativeGuildOracle.Seed(fixture.Store,row,0);row=fixture.Store.FindCharacter(row.Id)!;var data=JsonNode.Parse(row.StateJson)!.AsObject();data["last_public_town"]=value?.DeepClone();row=(CharRow?)Save.Invoke(fixture.Store,[row,data.ToJsonString()])??throw new InvalidDataException("Original admission saved-value setup rejected");var before=Physical(sql,row.Id);var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new MemoryStream();var s=new GameSession{Authed=true,Account=row.AccountId,Roster=fixture.Store.ListCharacters(row.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            try{await(Task)dispatch.Invoke(game,[stream,s,"town-resume-admission-source",(ushort)4,BitConverter.GetBytes(checked((ushort)s.Roster.FindIndex(r=>r.Id==row.Id)))])!;if(s.Selected?.Id!=row.Id||!(bool)current.Invoke(game,[s])!)throw new InvalidDataException("Original Source C4 rejected a malformed saved location");admissions.Add(new{Name=name,RowBefore=before,SelectedAfter=s.Selected,LastRead=TownResume.Read(s.Selected),Frames=await Frames(stream)});}finally{s.Stream=null;unregister.Invoke(game,[s]);}
        }
        Console.WriteLine($"CSHARP_TOWN_RESUME_MOVEMENT_SOURCE_PASS cases={cases.Count} admission={admissions.Count} C36=remember-before-scene direct-held=remember-after-scene per-frame-SQL=actual source={Commit}");
        return new{SourceCommit=Commit,Metadata=metadata,Cases=cases,AdmissionCases=admissions};
    }
}
