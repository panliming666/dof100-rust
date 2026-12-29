using FreshRoot;
using MySqlConnector;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

// The old ordinary rune-moves source fixture established this career and
// source stone. This isolated initial image contains synthetic prior holdings,
// not natural acquisition, live player data, or an entitlement to a tool.
internal static class OrdinaryRuneRetuneSource
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private const uint Stone=100400002,OtherStone=100400003,WrongCareer=100400107,Tool=10317421;
    private const int ToolSlot=65,LockedSlot=66;
    private static string Phase="configuration";
    private static void Need(bool condition)
    {
        if(!condition)throw new InvalidOperationException("Original ordinary retune assertion failed");
    }
    private sealed record Physical(string[] Accounts,string[] Characters,long Revision,string Globals,string[] Documents);
    internal static async Task Run(string? privateReceipt=null,bool secondTemplate=false)
    {
        string? temp=null;
        uint stone=secondTemplate?OtherStone:Stone;
        uint otherStone=secondTemplate?Stone:OtherStone;
        string marker=secondTemplate?"CSHARP_ORDINARY_RUNE_RETUNE_SECOND_SOURCE":"CSHARP_ORDINARY_RUNE_RETUNE_SOURCE";
        try
        {
            Need(Environment.GetEnvironmentVariable("SOURCE_COMMIT")=="68d38fbd5e2a26e6cbef6a500325a27299ddac1f");
            Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[a-f0-9]{40}$"));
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
            temp=Directory.CreateTempSubdirectory("ordinary-rune-retune-").FullName;
            var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
            var log=new FileLog(Path.Combine(temp,"private-log"));
            var store=new CharStore(cfg,log,Path.Combine(temp,"private-world"));
            Need(store.Counts()==(0,0));

            Phase="fixture";
            string nonce=Guid.NewGuid().ToString("N")[..12];
            string owner="retune"+nonce,otherOwner="peer"+nonce;
            Need(store.CreateAccount(owner,Guid.NewGuid().ToString("N")));
            Need(store.CreateAccount(otherOwner,Guid.NewGuid().ToString("N")));
            var first=store.CreateCharacter(owner,"重调原石",0,0,0)!;
            var sibling=store.CreateCharacter(owner,"重调低级",0,1,0)!;
            var other=store.CreateCharacter(otherOwner,"独立观察",0,0,0)!;
            Need(first!=null&&sibling!=null&&other!=null&&first.Id!=sibling.Id&&
                first.Id!=other.Id&&sibling.AccountId==owner&&other.AccountId==otherOwner);
            var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
            var cap=(long)typeof(CharStore).GetMethod("StackCapacity",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[(long)Tool])!;
            Need(cap>=2&&!CharStore.SeparateCopies(Tool)&&FestivalSupplies.EventOf(Tool)==0);
            void Prior(CharRow role,int level,bool main)
            {
                var row=store.SetLevel(owner,role.Id,level)!;
                var state=JsonNode.Parse(row.StateJson)!.AsObject();
                // Same ordinary controlled prior fields as the old actual rune-moves fixture.
                state["tutorial_finished"]=true;
                state["grow_type"]=1;
                state["inventory"]=main
                    ?new JsonArray(new JsonArray(ToolSlot,Tool,2),new JsonArray(LockedSlot,Tool,1))
                    :new JsonArray(new JsonArray(ToolSlot,Tool,1));
                if(main)state["inventory_locks"]=new JsonObject{[LockedSlot.ToString()]=true};
                state["talisman_inventory"]=JsonSerializer.SerializeToNode(main
                    ?new CharStore.TalismanItem[]{new(0,stone,[1,2,3]),new(1,otherStone,[3,4,5]),new(2,WrongCareer,[2,3,4])}
                    :new CharStore.TalismanItem[]{new(0,stone,[1,2,3])});
                state["worn_talisman"]=new JsonArray();
                Need(commit.Invoke(store,[store.FindCharacter(row.Id)!,state.ToJsonString()])!=null);
                var saved=store.FindCharacter(row.Id)!;
                Need(saved.AccountId==owner&&saved.Level==level&&saved.Job==0&&CharStore.GetGrowType(saved)==1&&
                    CharStore.BagRange(saved,Tool).Start==65&&CharStore.AllowedBagPosition(saved,Tool,ToolSlot)&&
                    CharStore.GetInventory(saved).Count==(main?2:1)&&
                    CharStore.GetInventory(saved).Any(v=>v.Slot==ToolSlot&&v.ItemId==Tool&&v.Count==(main?2:1))&&
                    CharStore.GetTalismanItems(saved).Count==(main?3:1));
                var descriptor=RuneBook.Find(stone)!;
                Need(descriptor.Family==1&&descriptor.Rarity==3&&descriptor.Job==0&&descriptor.Grow==1&&
                    descriptor.Level==95&&descriptor.CanWear(saved)==main&&
                    CharStore.IsTalisman(stone)&&CharStore.IsTalisman(otherStone));
                Need(CharStore.LockedInBag(saved,LockedSlot)==main);
                if(main)Need(CharStore.AllowedBagPosition(saved,Tool,LockedSlot)&&
                    RuneBook.Find(otherStone)!.CanWear(saved)&&!RuneBook.Find(WrongCareer)!.CanWear(saved));
            }
            Prior(first,100,true);Prior(sibling,90,false);
            // Only synthetic controlled prior role fields, not account records,
            // credentials or source SQL. Native creates and authorizes its own roles.
            var primaryPrior=store.FindCharacter(first.Id)!;
            var siblingPrior=store.FindCharacter(sibling.Id)!;
            var nativeCases=new List<object>();
            object Projection(CharRow row)
            {
                var state=JsonNode.Parse(row.StateJson)!.AsObject();
                return new{Bag=state["inventory"]?.DeepClone(),Stones=state["talisman_inventory"]?.DeepClone(),
                    Locks=state["inventory_locks"]?.DeepClone(),Worn=state["worn_talisman"]?.DeepClone(),
                    Gold=CharStore.GetGold(row)};
            }
            object PriorReceipt(CharRow row)
            {
                // Explicitly only known source fixture fields; never an identity,
                // role snapshot, account row, or qualification/session credential.
                var original=JsonNode.Parse(row.StateJson)!.AsObject();
                return new{row.Level,row.Job,Grow=original["grow_type"]?.DeepClone(),
                    Tutorial=original["tutorial_finished"]?.DeepClone(),StoredLevel=original["level"]?.DeepClone(),
                    Exp=original["exp"]?.DeepClone(),Held=Projection(row)};
            }


            using var sql=new MySqlConnection(connection);sql.Open();
            string[] Rows(string command)
            {
                using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();
                var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();
            }
            void Sql(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
            Physical Capture()=>new(
                Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value"),
                Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value"),
                long.Parse(Rows("SELECT CAST(revision AS CHAR) FROM cn100_world WHERE singleton=1").Single()),
                Rows("SELECT globals_json FROM cn100_world WHERE singleton=1").Single(),
                Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key"));
            CharRow Own(Physical p,int id)=>p.Characters.Select(v=>JsonSerializer.Deserialize<CharRow>(v)!).Single(v=>v.Id==id);
            string[] Others(Physical p,int id)=>p.Characters.Where(v=>JsonSerializer.Deserialize<CharRow>(v)!.Id!=id).ToArray();
            bool Same(Physical a,Physical b)=>a.Accounts.SequenceEqual(b.Accounts)&&a.Characters.SequenceEqual(b.Characters)&&
                a.Revision==b.Revision&&a.Globals==b.Globals&&a.Documents.SequenceEqual(b.Documents);

            Phase="selection";
            // Existing source test dispatcher harness, normal C4 makes the selection.
            // No preset selected role, no phase/qualification set after selection.
            var game=new GameServer(cfg,store,log,new AuthPending());using var wire=new MemoryStream();
            var session=new GameSession{Authed=true,Account=owner,Roster=store.ListCharacters(owner),
                Phase="CharacterList",Stream=wire,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
            var dispatch=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;
            var listBody=typeof(GameServer).GetMethod("TalismanInventory",BindingFlags.Static|BindingFlags.NonPublic)!;
            async Task<byte[][]> Request(ushort op,byte[] body)
            {
                wire.SetLength(0);wire.Position=0;
                await (Task)dispatch.Invoke(game,[wire,session,"ordinary-retune-source",op,body,null,null])!;
                using var capture=new MemoryStream(wire.ToArray(),false);
                var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));
                return frames.ToArray();
            }
            ushort Op(byte[] f)=>BitConverter.ToUInt16(f,1);
            byte[] List(CharRow row)=>(byte[])listBody.Invoke(null,[row])!;
            byte[] Main(CharRow row)=>Packets.ItemMain13Town((uint)Math.Max(0,CharStore.GetGold(row)),
                CharStore.GetInventory(row),CharStore.GetExpansionExtraSlots(row),CharStore.GetUnsealed(row),CharStore.GetDurability(row));
            async Task Select(byte slot,int id)
            {
                if(session.Selected!=null)await Request(7,[]);
                var frames=await Request(4,[slot,0]);
                Need(session.Selected?.Id==id&&session.Selected.AccountId==owner&&session.Phase=="Town"&&session.SpecialRunKind==0&&
                    frames.Any(f=>f.Length>16&&f[0]==1&&Op(f)==4&&f[16]==1));
                var row=store.FindCharacter(id)!;
                Need(frames.Any(f=>f.Length>16&&f[0]==0&&Op(f)==13&&f.AsSpan(16).SequenceEqual(List(row))));
            }
            byte[] Change(ushort slot,uint item,ushort toolSlot)
            {
                var body=new byte[21];
                BitConverter.GetBytes(slot).CopyTo(body,13);
                BitConverter.GetBytes(item).CopyTo(body,15);
                BitConverter.GetBytes(toolSlot).CopyTo(body,19);
                return body;
            }
            int cases=0,successes=0,rejected=0;
            async Task Step(string name,byte[] body,bool success=false,bool fault=false)
            {
                Phase=name;var before=Capture();int id=session.Selected!.Id;
                if(fault)Sql("CREATE TRIGGER retune_source_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated source failure'");
                byte[][] frames;
                try{frames=await Request(1818,body);}
                finally{if(fault)Sql("DROP TRIGGER retune_source_fault");}
                var after=Capture();cases++;
                if(privateReceipt!=null)nativeCases.Add(new{Name=name,Slot=session.Selected!.Slot,Body=body,
                    Success=success,Fault=fault,Before=Projection(Own(before,id)),After=Projection(Own(after,id)),
                    Frames=frames.Select(f=>new{Class=f[0],Opcode=Op(f),Body=f[16..]}).ToArray()});
                if(!success)
                {
                    Need(frames.Length==3&&frames[0][0]==1&&Op(frames[0])==1818&&frames[0].AsSpan(16).SequenceEqual(Packets.Fail(20))&&
                        frames[1][0]==0&&Op(frames[1])==488&&frames[1][16]==2&&
                        frames[2][0]==0&&Op(frames[2])==488&&frames[2][16]==3&&
                        frames[1].AsSpan(17).SequenceEqual(frames[2].AsSpan(17))&&Same(before,after));
                    rejected++;return;
                }
                var old=Own(before,id);var saved=Own(after,id);
                Need(id==first.Id&&saved.AccountId==owner&&after.Revision==before.Revision+1&&
                    before.Accounts.SequenceEqual(after.Accounts)&&Others(before,id).SequenceEqual(Others(after,id))&&
                    before.Globals==after.Globals&&before.Documents.SequenceEqual(after.Documents)&&
                    old.Id==saved.Id&&old.Level==saved.Level&&old.Job==saved.Job&&old.Name==saved.Name&&old.Slot==saved.Slot);
                var prior=CharStore.GetInventory(old);
                var consumed=prior.Single(v=>v.Slot==ToolSlot);
                Need(consumed.ItemId==Tool&&consumed.Count>0);
                var expected=prior.Where(v=>v.Slot!=ToolSlot).ToList();
                if(consumed.Count>1)expected.Add((consumed.Slot,consumed.ItemId,consumed.Count-1));
                Need(expected.OrderBy(v=>v.Slot).SequenceEqual(CharStore.GetInventory(saved).OrderBy(v=>v.Slot)));
                var oldStones=CharStore.GetTalismanItems(old).OrderBy(v=>v.Slot).ToArray();
                var newStones=CharStore.GetTalismanItems(saved).OrderBy(v=>v.Slot).ToArray();
                Need(oldStones.Length==3&&newStones.Length==3);
                for(int i=0;i<oldStones.Length;i++)
                {
                    Need(oldStones[i].Slot==newStones[i].Slot&&oldStones[i].Item==newStones[i].Item);
                    if(oldStones[i].Slot!=0)Need(oldStones[i].Sockets.SequenceEqual(newStones[i].Sockets));
                    else Need(newStones[i].Item==stone&&newStones[i].Sockets.Length==3&&
                        newStones[i].Sockets.All(v=>v is >=1 and <=5)&&newStones[i].Sockets.Distinct().Count()==3);
                }
                var oldState=JsonNode.Parse(old.StateJson)!.AsObject();var newState=JsonNode.Parse(saved.StateJson)!.AsObject();
                foreach(string key in new[]{"inventory","talisman_inventory"}){oldState.Remove(key);newState.Remove(key);}
                Need(JsonNode.DeepEquals(oldState,newState)&&frames.Length==3&&
                    frames[0][0]==0&&Op(frames[0])==13&&frames[0].AsSpan(16).SequenceEqual(List(saved))&&
                    frames[1][0]==0&&Op(frames[1])==13&&frames[1].AsSpan(16).SequenceEqual(Main(saved))&&
                    frames[2][0]==1&&Op(frames[2])==1818&&frames[2].AsSpan(16).SequenceEqual(new byte[]{1}));
                successes++;
            }
            await Select(0,first.Id);
            await Step("malformed",[]);
            await Step("stale-stone",Change(0,otherStone,ToolSlot));
            await Step("missing-slot",Change(79,stone,ToolSlot));
            await Step("wrong-career",Change(2,WrongCareer,ToolSlot));
            await Step("missing-tool",Change(0,stone,67));
            await Step("locked-tool",Change(0,stone,LockedSlot));
            await Step("rollback",Change(0,stone,ToolSlot),fault:true);
            await Step("first",Change(0,stone,ToolSlot),success:true);
            Phase="cooldown";
            int key=-2000000000-1818;
            Need(session.PotionReadyAt.TryGetValue(key,out long deadline)&&deadline>Environment.TickCount64);
            await Step("cooldown",Change(0,stone,ToolSlot));
            await Task.Delay(1100);
            Need(deadline<=Environment.TickCount64);
            await Step("second",Change(0,stone,ToolSlot),success:true);
            await Task.Delay(1100);
            await Step("empty-tool",Change(0,stone,ToolSlot));
            Phase="reselect";
            string persisted=store.FindCharacter(first.Id)!.StateJson;
            await Select(1,sibling.Id);
            await Step("low-level",Change(0,stone,ToolSlot));
            Phase="reselect";
            await Select(0,first.Id);
            Need(store.FindCharacter(first.Id)!.StateJson==persisted&&cases==12&&successes==2&&rejected==10);
            if(privateReceipt!=null)
            {
                Phase="receipt";
                Need(nativeCases.Count==cases);
                if(secondTemplate)File.WriteAllBytes(privateReceipt,JsonSerializer.SerializeToUtf8Bytes(new{
                    SourceCommit=Environment.GetEnvironmentVariable("SOURCE_COMMIT"),RustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT"),
                    OrdinaryRuneRetune=true,Target=100400003,ControlledPrior=true,Complete=true,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),
                    Primary=PriorReceipt(primaryPrior),Sibling=PriorReceipt(siblingPrior),Cases=nativeCases}));
                else File.WriteAllBytes(privateReceipt,JsonSerializer.SerializeToUtf8Bytes(new{
                    SourceCommit=Environment.GetEnvironmentVariable("SOURCE_COMMIT"),RustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT"),
                    OrdinaryRuneRetune=true,ControlledPrior=true,Complete=true,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),
                    Primary=PriorReceipt(primaryPrior),Sibling=PriorReceipt(siblingPrior),Cases=nativeCases}));
            }
            Console.WriteLine(marker+"_PASS "+(secondTemplate?"template=100400003 ":"")+"cases=12 success=2 rejected=10 consumed=2 rollback=1 cooldown=1 reselect=1 controlled_prior=1 actual_draws=2");
        }
        catch
        {
            Console.WriteLine(marker+"_FAIL phase="+Phase);
            Environment.ExitCode=1;
        }
        finally
        {
            try{if(temp!=null&&Directory.Exists(temp))Directory.Delete(temp,true);}
            catch{Console.WriteLine(marker+"_FAIL phase=cleanup");Environment.ExitCode=1;}
        }
    }
}
