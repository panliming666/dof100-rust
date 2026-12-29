using FreshRoot;
using MySqlConnector;
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;

internal static class NativeGoldenCapsuleCore
{
    const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    const long Capsule=490710140;
    sealed class ObservedStream:MemoryStream
    {
        internal Func<object>? Observe;internal ushort? FailOpcode;internal int FailOccurrence=1;internal int Attempts;
        internal List<object> Writes=new();
        public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){
            token.ThrowIfCancellationRequested();ushort op=BitConverter.ToUInt16(buffer.Span[1..3]);
            if(op==FailOpcode&&++Attempts==FailOccurrence)throw new IOException("golden capsule original publication fault");
            base.Write(buffer.Span);if(Observe!=null)Writes.Add(new{Frame=buffer.ToArray(),State=Observe()});return ValueTask.CompletedTask;
        }
    }
    internal static async Task Read(string output)
    {
        string Required(string name)=>Environment.GetEnvironmentVariable(name)??throw new InvalidDataException("Explicit golden capsule environment required");
        bool Hex(string value,string prefix,int length)=>value.StartsWith(prefix,StringComparison.Ordinal)&&value.Length==prefix.Length+length&&value[prefix.Length..].All(char.IsAsciiHexDigitLower);
        string account=Required("RUST_GOLDEN_CAPSULE_ACCOUNT"),user=Required("RUST_GOLDEN_CAPSULE_SQL_USER"),password=Required("RUST_GOLDEN_CAPSULE_LOGIN_PASSWORD"),mac=Required("RUST_GOLDEN_CAPSULE_MAC"),connection=Required("CN100_MYSQL_CONNECTION");
        var options=new MySqlConnectionStringBuilder(connection);
        if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=user||!Hex(user,"cn100_audit_",12)||!Hex(account,"goldenfd72_",8)||!Hex(password,"",48)||!Hex(options.Password,"",48)||!Hex(mac,"",12)||!options.Database.StartsWith("dnf100_golden_source_",StringComparison.Ordinal)||!options.Database["dnf100_golden_source_".Length..].All(char.IsAsciiDigit))throw new InvalidDataException("Dedicated golden capsule schema required");
        string folder=Path.GetDirectoryName(output)!;string client=Path.Combine(folder,"isolated-factory-client");Directory.CreateDirectory(client);SoloLogin.ConfigureRemoteClientDirectory(client);
        if(ModCatalog.Data.Kinds.Count!=0||ModCatalog.Data.Binding.Count!=0)throw new InvalidDataException("Original factory profile required");
        var config=new AppConfig();CharStore.InitializeMySql(config);var log=new FileLog(Path.Combine(folder,"source-log"));var store=new CharStore(config,log,Path.Combine(folder,"source-world"));
        if(store.Counts()!=(0,0))throw new InvalidOperationException("Fresh golden capsule source world required");
        using var sql=new MySqlConnection(connection);sql.Open();
        object Checkpoint(){
            JsonArray Rows(string table){using var q=new MySqlCommand("SELECT snapshot_json FROM "+table+" ORDER BY ordinal_value",sql);using var r=q.ExecuteReader();var result=new JsonArray();while(r.Read())result.Add(JsonNode.Parse(r.GetString(0)));return result;}
            long revision;JsonNode globals;using(var q=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql))using(var r=q.ExecuteReader()){r.Read();revision=r.GetInt64(0);globals=JsonNode.Parse(r.GetString(1))!;}
            var documents=new JsonArray();using(var q=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))using(var r=q.ExecuteReader())while(r.Read())documents.Add(new JsonObject{["Key"]=r.GetString(0),["Revision"]=r.GetInt64(1),["Payload"]=JsonNode.Parse(r.GetString(2))});
            return new{Revision=revision,Globals=globals,Accounts=Rows("cn100_accounts"),Rows=Rows("cn100_characters"),Documents=documents};
        }
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        var growth=typeof(CharStore).GetMethod("WithExpAndLevel",BindingFlags.Static|BindingFlags.NonPublic)!;
        var total=typeof(CharStore).GetMethod("TotalExpForLevel",BindingFlags.Static|BindingFlags.Public|BindingFlags.NonPublic)!;
        var property=typeof(CharRow).GetProperty("FixedMaterialRevision",Private|BindingFlags.Public)!;
        var cases=new List<object>();var awards=new List<object>();var storage=new List<object>();
        var inputs=new List<(string Name,int Level,int Count,int Slot,int Stage,bool Pool,bool Compact,uint Code,int JsonLevel,ushort? Fault,int Occurrence)> {
            ("level-one",1,1,65,0,false,false,(uint)Capsule,1,null,1),
            ("level-fifty",50,2,65,0,false,false,(uint)Capsule,50,null,1),
            ("level-eighty-five-compact",85,1,65,0,false,true,(uint)Capsule,85,null,1),
            ("wildcard-instance-zero",85,1,65,0,false,false,0,85,null,1),
            ("quickbar",85,2,3,0,false,false,(uint)Capsule,85,null,1),
            ("expanded-last-slot",85,1,120,3,false,false,(uint)Capsule,85,null,1),
            ("positive-fixed-pool",85,1,65,0,true,false,(uint)Capsule,85,null,1),
            ("legacy-json-level",85,2,65,0,true,false,(uint)Capsule,50,null,1),
        };
        foreach(var fault in new ushort[]{44,14,37,19,561,342,21,1337,1765,1331,1878,2})inputs.Add(("fault-"+fault,85,1,65,0,true,false,(uint)Capsule,85,fault,1));
        inputs.Add(("award-freed-slot",85,1,65,0,true,false,(uint)Capsule,85,null,1));
        inputs.Add(("award-still-full",85,2,65,0,true,false,(uint)Capsule,85,null,1));
        inputs.Add(("award-locked-empty",85,2,65,0,true,false,(uint)Capsule,85,null,1));
        inputs.Add(("award-fault-inventory",85,1,65,0,true,false,(uint)Capsule,85,14,2));
        inputs.Add(("award-fault-receipt",85,1,65,0,true,false,(uint)Capsule,85,488,1));
        inputs.Add(("save-role",85,1,65,0,true,false,(uint)Capsule,85,null,1));
        inputs.Add(("save-world",85,1,65,0,true,false,(uint)Capsule,85,null,1));
        inputs.Add(("save-challenges-after-progress",85,1,65,0,true,false,(uint)Capsule,85,null,1));
        int variant=0;
        foreach(var input in inputs){
            Console.WriteLine("GOLDEN_CAPSULE_SOURCE_CASE "+input.Name);string owner=account+"_"+variant.ToString("D2");variant++;
            if(!store.CreateAccount(owner,password))throw new InvalidOperationException("Unique source owner required");
            var main=store.CreateCharacter(owner,"成长主角"+variant,0,0,0)??throw new InvalidOperationException("Unique source main required");
            var sibling=store.CreateCharacter(owner,"成长同户"+variant,0,1,0)??throw new InvalidOperationException("Unique source sibling required");
            var state=JsonNode.Parse((string)growth.Invoke(null,[main.StateJson,total.Invoke(null,[input.JsonLevel])!,input.JsonLevel])!)!.AsObject();
            state["tutorial_finished"]=true;state["inventory_expansion_stage"]=input.Stage;state["inventory"]=new JsonArray(new JsonArray(input.Slot,Capsule,input.Count),new JsonArray(70,6002,3));
            bool award=input.Name.StartsWith("award-",StringComparison.Ordinal);
            if(award){
                state["inventory"]=new JsonArray();
                var held=state["inventory"]!.AsArray();
                for(int slot=3;slot<=8;slot++)if(input.Name!="award-locked-empty"||slot!=8)held.Add(new JsonArray(slot,6002,3));
                for(int slot=65;slot<=96;slot++)held.Add(new JsonArray(slot,slot==65?Capsule:6002,slot==65?input.Count:3));
                if(input.Name=="award-locked-empty")state["inventory_locks"]=new JsonObject{["8"]=true};
            }
            if(input.Pool)state["inventory"]!.AsArray().Add(new JsonArray(363,3033,23));
            state["unknown_golden_state"]=new JsonObject{["keep+"]=new JsonArray("成长<&",7,true)};
            if(award){
                var held=CharStore.GetInventory(main with{StateJson=state.ToJsonString()});
                string written=(string?)typeof(CharStore).GetMethod("WriteReceivedItems",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[main,state.ToJsonString(),held])??throw new InvalidOperationException("Original complete bag receipt setup rejected");
                state=JsonNode.Parse(written)!.AsObject();
            }
            if(commit.Invoke(store,[main,state.ToJsonString(),input.Level]) is not CharRow)throw new InvalidOperationException("Original source seed commit rejected");
            if(award){
                // An existing settled clear is recorded by the original store
                // authority. No Finished/Claimed entry is injected or inferred
                // from this capsule. This fixture does not emulate that map.
                var history=new GameSession{Account=owner,Selected=store.FindCharacter(main.Id),DungeonId=9749,SettlementStarted=true,SettlementPublished=true};
                typeof(CharStore).GetMethod("RecordAdventureDungeon",Private)!.Invoke(store,[history,null]);
                var earned=(ChallengeView[])typeof(CharStore).GetMethod("AdventureChallenges",Private)!.Invoke(store,[owner,false])!;
                if(!earned.Any(c=>c.Id==214&&c.Completed&&!c.Claimed))throw new InvalidOperationException("Original earned challenge receipt required");
            }
            var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
            var login=((int,object))typeof(AuthHttpHost).GetMethod("Login",Private)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac}),null])!;
            if(login.Item1!=200)throw new InvalidOperationException("Original login rejected");
            var game=new GameServer(config,store,log,pending);using var stream=new ObservedStream();var session=new GameSession{Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;
            async Task Call(ushort opcode,byte[] data){stream.SetLength(0);stream.Position=0;await(Task)dispatch.Invoke(game,[stream,session,"golden-capsule-source",opcode,data])!;}
            await Call(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray());await Call(8,[]);await Call(4,[0,0]);
            if(session.Selected?.Id!=main.Id||session.Selected.Level!=input.Level||session.Phase!="Town"||session.Town!=38||session.Area!=1)throw new InvalidOperationException("Original capsule place and current selection required");
            if(input.JsonLevel!=input.Level || input.Fault!=null&&!award){
                var fresh=store.FindCharacter(main.Id)!;var adjusted=JsonNode.Parse(fresh.StateJson)!.AsObject();
                adjusted["exp"]=input.Fault!=null?JsonValue.Create(0UL):JsonSerializer.SerializeToNode(total.Invoke(null,[input.JsonLevel]));
                if(input.JsonLevel!=input.Level){adjusted["level"]=input.JsonLevel;foreach(string key in new[]{"skills","sp_spent","expert_job"}){if(state[key]==null)adjusted.Remove(key);else adjusted[key]=state[key]!.DeepClone();}}
                var updated=(CharRow?)commit.Invoke(store,[fresh,adjusted.ToJsonString(),input.Level])??throw new InvalidOperationException("Original postselection legacy setup rejected");
                typeof(GameServer).GetMethod("ApplyTicketRow",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[session,updated]);
                await(Task)typeof(GameServer).GetMethod("UpdateAdventureProgressAsync",Private)!.Invoke(game,[stream,session])!;
            }
            object View()=>new{Selected=JsonSerializer.SerializeToElement(session.Selected),Roster=session.Roster.Select(row=>new{Row=JsonSerializer.SerializeToElement(row),FixedRevision=property.GetValue(row)}).ToArray(),SelectedFixedRevision=session.Selected==null?null:property.GetValue(session.Selected),
                session.AdventureOwner,session.AdventureDay,session.Adventure,session.LastMasteryExperience,session.ChallengeMasteryLevel,session.LastChallengeState,session.ChallengeAwardPending,
                Challenge1763=session.ChallengeRows==null?null:Packets.AdventureChallenges(session.ChallengeRows,session.FeaturedChallenge),session.BackpackInitSent};
            byte[] body=new byte[input.Compact?10:15];BitConverter.GetBytes((ushort)input.Slot).CopyTo(body,0);BitConverter.GetBytes(input.Code==0?0u:37u).CopyTo(body,input.Compact?2:3);BitConverter.GetBytes(input.Code).CopyTo(body,input.Compact?6:7);
            long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var before=JsonSerializer.SerializeToElement(Checkpoint());var sessionBefore=JsonSerializer.SerializeToElement(View());
            string? faultTable=null;long? faultRevision=null;
            if(input.Name.StartsWith("save-",StringComparison.Ordinal)){
                faultTable=input.Name=="save-role"?"cn100_characters":"cn100_world";
                if(faultTable=="cn100_world")faultRevision=before.GetProperty("Revision").GetInt64()+(input.Name=="save-challenges-after-progress"?1:0);
                string condition=faultRevision==null?"":"IF OLD.revision="+faultRevision+" THEN ";
                string end=faultRevision==null?"":" END IF;";
                using var trigger=new MySqlCommand("CREATE TRIGGER golden_capsule_guard BEFORE UPDATE ON "+faultTable+" FOR EACH ROW BEGIN "+condition+"SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='fixture';"+end+" END",sql);trigger.ExecuteNonQuery();
            }
            stream.SetLength(0);stream.Position=0;stream.FailOpcode=input.Fault;stream.FailOccurrence=input.Occurrence;stream.Observe=()=>new{Checkpoint=Checkpoint(),Session=View()};Exception? caught=null;
            try{await(Task)core.Invoke(game,[stream,session,"golden-capsule-core-source",(ushort)44,body,null,null])!;}catch(Exception error){caught=error is TargetInvocationException wrapped?wrapped.InnerException??error:error;}finally{stream.Observe=null;}
            if(faultTable!=null){using var drop=new MySqlCommand("DROP TRIGGER golden_capsule_guard",sql);drop.ExecuteNonQuery();}
            var after=JsonSerializer.SerializeToElement(Checkpoint());var sessionAfter=JsonSerializer.SerializeToElement(View());using var captured=new MemoryStream(stream.ToArray(),false);var frames=new List<byte[]>();while(captured.Position<captured.Length)frames.Add(await Wire.ReadServerFrameAsync(captured,CancellationToken.None));
            bool rejectedSave=input.Name is "save-role" or "save-world";
            if(session.Selected?.Level!=(rejectedSave?85:95))throw new InvalidOperationException("Original committed level boundary changed");
            if(input.Fault==null&&!rejectedSave&&(frames.Count<7||frames[0][16]!=1))throw new InvalidOperationException("Original complete success prefix required");
            if(input.Fault!=null&&stream.Attempts==0)throw new InvalidOperationException("Original configured publication point was not reached");
            var observation=new{Name=input.Name,Owner=owner,Now=now,Body=body,FaultOpcode=input.Fault,FaultOccurrence=input.Occurrence,FaultTable=faultTable,FaultRevision=faultRevision,Error=caught?.GetType().Name,TransportFailed=session.TransportFailed,Before=before,After=after,SessionBefore=sessionBefore,SessionAfter=sessionAfter,Frames=frames,Trace=stream.Writes.ToArray()};
            if(faultTable!=null)storage.Add(observation);else if(award)awards.Add(observation);else cases.Add(observation);
            typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);
        }
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit="fd72e69992bcdf9cf46257469944832420df8a28",Cases=cases,Awards=awards,Storage=storage}));
        Console.WriteLine($"CSHARP_GOLDEN_CAPSULE_CORE_PASS cases={cases.Count} complete=8 fault=12");
        Console.WriteLine($"CSHARP_GOLDEN_CAPSULE_AWARDS_PASS cases={awards.Count} earned=214 originalHistory=true");
        Console.WriteLine($"CSHARP_GOLDEN_CAPSULE_STORAGE_PASS cases={storage.Count} independentStages=true");
    }
}
