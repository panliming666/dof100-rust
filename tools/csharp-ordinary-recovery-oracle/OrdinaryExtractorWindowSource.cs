using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

// The original ordinary alchemy extractor selection window only.
// No extraction, profession learning, consumption, grant or natural acquisition.
internal static class OrdinaryExtractorWindowSource
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private const uint Tool=2600463;
    private static string Phase="configuration";
    private static void Need(bool condition)
    {
        if(!condition)throw new InvalidDataException("Original ordinary extractor window observation");
    }
    private sealed record Physical(string[] Accounts,string[] Characters,long Revision,string Globals,string[] Documents);
    internal static async Task Run(string? privateReceipt=null)
    {
        string? temp=null;
        try
        {
            Need(Environment.GetEnvironmentVariable("SOURCE_COMMIT")=="68d38fbd5e2a26e6cbef6a500325a27299ddac1f"&&
                Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[a-f0-9]{40}$"));
            if(privateReceipt!=null)
            {
                string root=Path.GetFullPath(Environment.GetEnvironmentVariable("RUNNER_TEMP")!)+Path.DirectorySeparatorChar;
                privateReceipt=Path.GetFullPath(privateReceipt);
                Need(privateReceipt.StartsWith(root,StringComparison.Ordinal)&&!File.Exists(privateReceipt)&&
                    Directory.Exists(Path.GetDirectoryName(privateReceipt)!));
            }
            var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")!;
            var options=new MySqlConnectionStringBuilder(connection);
            Need(options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID=="cn100_audit"&&
                Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$"));
            Phase="metadata";
            var path=ExpertJobs.Paths.Single(p=>p.Id==2);
            Need(path.Tool==Tool&&path.Skill==193&&path.Recipe==2600149&&ExpertJobs.IsTool(Tool)&&!ExpertJobs.IsRecipe(Tool)&&
                FestivalSupplies.EventOf(Tool)==0&&CharStore.CategoryRange(Tool)==(65,120)&&
                !CharStore.IsKnownEquipment(Tool)&&CharStore.VoucherDays(Tool)==0&&
                !RegularPotions.Items.ContainsKey(Tool)&&!ModCatalog.Data.Gifts.ContainsKey(Tool)&&AvatarCraftCatalog.Tool(Tool)==null);
            Phase="fixture";
            temp=Directory.CreateTempSubdirectory("ordinary-extractor-window-").FullName;
            var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
            var log=new FileLog(Path.Combine(temp,"private-log"));
            var store=new CharStore(cfg,log,Path.Combine(temp,"private-world"));
            Need(store.Counts()==(0,0));
            string nonce=Guid.NewGuid().ToString("N")[..12];
            string owner="extractor"+nonce,otherOwner="peer"+nonce;
            Need(store.CreateAccount(owner,Guid.NewGuid().ToString("N")));
            Need(store.CreateAccount(otherOwner,Guid.NewGuid().ToString("N")));
            var first=store.CreateCharacter(owner,"提取本人",0,0,0)!;
            var sibling=store.CreateCharacter(owner,"提取同户",0,1,0)!;
            var other=store.CreateCharacter(otherOwner,"提取异户",0,0,0)!;
            Need(first!=null&&sibling!=null&&other!=null&&first.Level==1&&first.Job==0&&first.AccountId==owner&&
                sibling.AccountId==owner&&other.AccountId==otherOwner&&first.Id!=sibling.Id&&first.Id!=other.Id&&
                !CharStore.GetInventory(sibling).Any(v=>v.Slot==65)&&!CharStore.GetInventory(other).Any(v=>v.Slot==65));
            // Preserve the previously source-validated ordinary job2/rank1
            // expert-giveup fixture as controlled historical prior. This is
            // not a naturally acquired profession, tool or experience.
            first=store.SetLevel(owner,first.Id,30)!;
            Need(first.Level==30&&first.AccountId==owner);
            var state=JsonNode.Parse(first.StateJson)!.AsObject();
            state["tutorial_finished"]=true;state["gold"]=1000;
            state["accepted_quests"]=new JsonArray(path.Quests[2],11007,3181);
            state["completed_quests"]=new JsonArray(path.Quests[0],path.Quests[1],2702,3145);
            state["npc_quest_ready"]=new JsonObject{[path.Quests[2].ToString()]=true,["3181"]=true};
            state["expert_job"]=new JsonObject{["id"]=2,["exp"]=5,["level"]=1,["durability"]=0,["machine_level"]=0,
                ["giveups"]=0,["recipes"]=new JsonArray(path.Recipe),["lesson_tool_slot"]=65};
            Need(CharStore.AllowedBagPosition(first,Tool,65)&&CharStore.AllowedBagPosition(first,Tool,66));
            state["inventory"]=new JsonArray(new JsonArray(65,Tool,1),new JsonArray(66,Tool,1));
            state["inventory_locks"]=new JsonObject{["66"]=true};
            var skills=CharStore.GetSkills(first);ExpertJobs.LearnSkill(first,path,skills);
            var withSkills=typeof(CharStore).GetMethod("WithSkillsAndSpSpent",BindingFlags.Static|BindingFlags.NonPublic)!;
            var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
            string seeded=(string)withSkills.Invoke(null,[state.ToJsonString(),skills,CharStore.GetSpSpent(first)])!;
            Need(commit.Invoke(store,[store.FindCharacter(first.Id)!,seeded])!=null);
            var held=store.FindCharacter(first.Id)!;
            Need(ExpertJobs.Current(held)==2&&ExpertJobs.CanExtract(held,Tool)&&
                CharStore.GetInventory(held).Single(v=>v.Slot==65)==(65,(long)Tool,1L)&&
                CharStore.GetInventory(held).Single(v=>v.Slot==66)==(66,(long)Tool,1L)&&
                CharStore.LockedInBag(held,66)&&!CharStore.LockedInBag(held,65)&&
                !CharStore.GetInventory(held).Any(v=>v.Slot==67));

            // Other same-owner role has only a detached held ordinary tool,
            // no expert profession. Its explicit rejection isolates CanExtract.
            var siblingState=JsonNode.Parse(sibling.StateJson)!.AsObject();
            Need(ExpertJobs.Current(sibling)==0&&!ExpertJobs.CanExtract(sibling,Tool)&&
                CharStore.AllowedBagPosition(sibling,Tool,65)&&!CharStore.LockedInBag(sibling,65));
            siblingState["inventory"]!.AsArray().Add(new JsonArray(65,Tool,1));
            Need(commit.Invoke(store,[store.FindCharacter(sibling.Id)!,siblingState.ToJsonString()])!=null);
            var siblingHeld=store.FindCharacter(sibling.Id)!;
            Need(ExpertJobs.Current(siblingHeld)==0&&!ExpertJobs.CanExtract(siblingHeld,Tool)&&
                CharStore.GetInventory(siblingHeld).Single(v=>v.Slot==65)==(65,(long)Tool,1L)&&!CharStore.LockedInBag(siblingHeld,65));

            // Only the necessary known synthetic business fields and
            // exact original response bodies leave this process, privately.
            var nativeCases=new List<object>();
            object Projection(CharRow row)
            {
                var current=JsonNode.Parse(row.StateJson)!.AsObject();
                return new{Bag=current["inventory"]?.DeepClone(),Locks=current["inventory_locks"]?.DeepClone(),
                    Expert=current["expert_job"]?.DeepClone(),Gold=CharStore.GetGold(row)};
            }
            object PriorReceipt(CharRow row)
            {
                var current=JsonNode.Parse(row.StateJson)!.AsObject();
                return new{row.Level,row.Job,Grow=CharStore.GetGrowType(row),StoredLevel=current["level"]?.DeepClone(),
                    Exp=current["exp"]?.DeepClone(),Tutorial=current["tutorial_finished"]?.DeepClone(),
                    Accepted=current["accepted_quests"]?.DeepClone(),Completed=current["completed_quests"]?.DeepClone(),
                    Ready=current["npc_quest_ready"]?.DeepClone(),Skills=current["skills"]?.DeepClone(),SpSpent=CharStore.GetSpSpent(row),
                    Held=Projection(row)};
            }
            using var sql=new MySqlConnection(connection);sql.Open();
            string[] Rows(string command)
            {
                using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();
                var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();
            }
            Physical Capture()=>new(
                Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value"),
                Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value"),
                long.Parse(Rows("SELECT CAST(revision AS CHAR) FROM cn100_world WHERE singleton=1").Single()),
                Rows("SELECT globals_json FROM cn100_world WHERE singleton=1").Single(),
                Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key"));
            bool Same(Physical a,Physical b)=>a.Accounts.SequenceEqual(b.Accounts)&&a.Characters.SequenceEqual(b.Characters)&&
                a.Revision==b.Revision&&a.Globals==b.Globals&&a.Documents.SequenceEqual(b.Documents);
            CharRow Own(Physical all,int id)=>all.Characters.Select(raw=>JsonSerializer.Deserialize<CharRow>(raw)!).Single(r=>r.Id==id);
            // Existing source normal selection harness. Observe the outer
            // DispatchAsync and its actual C44 wire wrapping, never an
            // internal three-byte Fail as the final response.
            Phase="selection";
            var game=new GameServer(cfg,store,log,new AuthPending());
            using var wire=new MemoryStream();
            var session=new GameSession{Authed=true,Account=owner,Roster=store.ListCharacters(owner),Phase="CharacterList",
                Stream=wire,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
            var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
            async Task<byte[][]> Request(ushort opcode,byte[] body)
            {
                wire.SetLength(0);wire.Position=0;
                await (Task)dispatch.Invoke(game,[wire,session,"ordinary-extractor-window",opcode,body])!;
                using var capture=new MemoryStream(wire.ToArray(),false);
                var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));
                return frames.ToArray();
            }
            ushort Op(byte[] f)=>BitConverter.ToUInt16(f,1);
            async Task Select(byte slot,int id)
            {
                if(session.Selected!=null)await Request(7,[]);
                var frames=await Request(4,[slot,0]);
                Need(session.Selected?.Id==id&&session.Selected.AccountId==owner&&session.Phase=="Town"&&session.SpecialRunKind==0&&
                    frames.Any(f=>f.Length>16&&f[0]==1&&Op(f)==4&&f[16]==1));
            }
            // Compact ordinary request, nonzero original item code, opaque
            // source instance echoed only as a response field.
            byte[] Open(ushort slot,uint instance,uint item)
            {
                var body=new byte[10];
                BitConverter.GetBytes(slot).CopyTo(body,0);
                BitConverter.GetBytes(instance).CopyTo(body,2);
                BitConverter.GetBytes(item).CopyTo(body,6);
                return body;
            }
            int cases=0,successes=0,rejected=0;
            async Task Step(string name,ushort slot,uint instance,uint code,bool success)
            {
                Phase=name;var before=Capture();int id=session.Selected!.Id;
                var actual=await Request(44,Open(slot,instance,code));
                var after=Capture();
                if(privateReceipt!=null)nativeCases.Add(new{Name=name,Slot=session.Selected!.Slot,Body=Open(slot,instance,code),
                    Success=success,Before=Projection(Own(before,id)),After=Projection(Own(after,id)),
                    Frames=actual.Select(f=>new{Class=f[0],Opcode=Op(f),Body=f[16..]}).ToArray()});
                Need(Same(before,after)&&actual.Length==(success?2:1)&&actual[0][0]==1&&Op(actual[0])==44);
                byte[] ack=new byte[12];
                if(success)
                {
                    ack[0]=1;BitConverter.GetBytes(slot).CopyTo(ack,1);
                    BitConverter.GetBytes(instance).CopyTo(ack,4);BitConverter.GetBytes(code).CopyTo(ack,8);
                    var prior=Own(before,id);
                    var item=CharStore.GetInventory(prior).Single(v=>v.Slot==slot);
                    Need(id==first.Id&&slot==65&&item.ItemId==Tool&&item.Count==1&&ExpertJobs.CanExtract(prior,Tool)&&!CharStore.LockedInBag(prior,slot)&&
                        code==Tool&&actual[1][0]==0&&Op(actual[1])==14&&
                        actual[1].AsSpan(16).SequenceEqual(Packets.UpdateItem14(slot,item.ItemId,item.Count,
                            CharStore.GetUnsealed(prior),CharStore.GetDurability(prior))));
                    successes++;
                }
                else
                {
                    ack[1]=20;BitConverter.GetBytes(instance).CopyTo(ack,4);BitConverter.GetBytes(code).CopyTo(ack,8);
                    rejected++;
                }
                Need(actual[0].AsSpan(16).SequenceEqual(ack));cases++;
            }
            await Select(0,first.Id);
            await Step("open",65,42,Tool,true);
            await Step("repeat",65,43,Tool,true);
            await Step("locked",66,44,Tool,false);
            await Step("empty",67,45,Tool,false);
            await Step("wrong-code",65,46,15,false);
            await Step("zero-code",65,47,0,false);
            Phase="reselect";
            string prior=store.FindCharacter(first.Id)!.StateJson;
            await Select(1,sibling.Id);
            Need(session.Selected!=null&&ExpertJobs.Current(session.Selected)==0&&!ExpertJobs.CanExtract(session.Selected,Tool));
            await Step("sibling-no-expert",65,48,Tool,false);
            await Step("sibling-empty",67,49,Tool,false);
            Phase="reselect";
            await Select(0,first.Id);
            Need(store.FindCharacter(first.Id)!.StateJson==prior);
            await Step("reselect-open",65,50,Tool,true);
            Need(cases==9&&successes==3&&rejected==6);
            if(privateReceipt!=null)
            {
                Phase="receipt";
                Need(nativeCases.Count==cases);
                File.WriteAllBytes(privateReceipt,JsonSerializer.SerializeToUtf8Bytes(new{
                    SourceCommit=Environment.GetEnvironmentVariable("SOURCE_COMMIT"),RustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT"),
                    OrdinaryExtractorWindow=true,ControlledPrior=true,Complete=true,
                    Primary=PriorReceipt(held),Sibling=PriorReceipt(siblingHeld),Cases=nativeCases}));
            }
            Console.WriteLine("CSHARP_ORDINARY_EXTRACTOR_WINDOW_SOURCE_PASS tool=2600463 cases=9 success=3 rejected=6 consumed=0 writes=0 reselect=1 controlled_prior=1");
        }
        catch
        {
            Console.WriteLine("CSHARP_ORDINARY_EXTRACTOR_WINDOW_SOURCE_FAIL phase="+Phase);Environment.ExitCode=1;
        }
        finally
        {
            try{if(temp!=null&&Directory.Exists(temp))Directory.Delete(temp,true);}
            catch{Console.WriteLine("CSHARP_ORDINARY_EXTRACTOR_WINDOW_SOURCE_FAIL phase=cleanup");Environment.ExitCode=1;}
        }
    }
}
