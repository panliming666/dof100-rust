using FreshRoot;
using MySqlConnector;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

// The old ordinary rune-moves source fixture established this career and
// source stone. This isolated initial image contains synthetic prior holdings,
// not natural acquisition, live player data, or an entitlement to a tool.
internal static class OrdinaryRuneAlternatingSource
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private const uint Stone=100400002,OtherStone=100400003,WrongCareer=100400107,RetuneTool=10317421,ReforgeMaterial=490014022;
    private const int RetuneSlot=65,ReforgeSlot=121;
    private const ushort Retune=1818,Reforge=1766;
    private static string Phase="configuration";
    private static void Need(bool condition)
    {
        if(!condition)throw new InvalidOperationException("Original ordinary alternating assertion failed");
    }
    private sealed record Physical(string[] Accounts,string[] Characters,long Revision,string Globals,string[] Documents);
    internal static async Task Run(string? privateReceipt=null)
    {
        string? temp=null;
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
            temp=Directory.CreateTempSubdirectory("ordinary-rune-alternating-").FullName;
            var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
            var log=new FileLog(Path.Combine(temp,"private-log"));
            var store=new CharStore(cfg,log,Path.Combine(temp,"private-world"));
            Need(store.Counts()==(0,0));

            Phase="fixture";
            string nonce=Guid.NewGuid().ToString("N")[..12];
            string owner="alternate"+nonce,otherOwner="peer"+nonce;
            Need(store.CreateAccount(owner,Guid.NewGuid().ToString("N")));
            Need(store.CreateAccount(otherOwner,Guid.NewGuid().ToString("N")));
            var first=store.CreateCharacter(owner,"双工原石",0,0,0)!;
            var sibling=store.CreateCharacter(owner,"双工同户",0,1,0)!;
            var other=store.CreateCharacter(otherOwner,"独立观察",0,0,0)!;
            Need(first!=null&&sibling!=null&&other!=null&&first.Id!=sibling.Id&&
                first.Id!=other.Id&&sibling.AccountId==owner&&other.AccountId==otherOwner);
            var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
            var capacity=typeof(CharStore).GetMethod("StackCapacity",BindingFlags.Static|BindingFlags.NonPublic)!;
            foreach(var ordinary in new[]{(Item:RetuneTool,Count:2,Start:65,End:120),(Item:ReforgeMaterial,Count:4,Start:121,End:176)})
            {
                long cap=(long)capacity.Invoke(null,[(long)ordinary.Item])!;
                Need(cap>=ordinary.Count&&!CharStore.SeparateCopies(ordinary.Item)&&FestivalSupplies.EventOf(ordinary.Item)==0&&
                    CharStore.CategoryRange(ordinary.Item)==(ordinary.Start,ordinary.End)&&CharStore.VoucherDays(ordinary.Item)==0&&
                    !CharStore.IsKnownEquipment(ordinary.Item)&&!ModCatalog.Data.Gifts.ContainsKey(ordinary.Item));
            }
            // Combine only the two already actual-proven ordinary controlled
            // prior holdings, not natural acquisition, rewards or live roles.
            var prior=store.SetLevel(owner,first.Id,100)!;
            var initial=JsonNode.Parse(prior.StateJson)!.AsObject();
            initial["tutorial_finished"]=true;initial["grow_type"]=1;
            initial["inventory"]=new JsonArray(new JsonArray(RetuneSlot,RetuneTool,2),new JsonArray(ReforgeSlot,ReforgeMaterial,4));
            initial["talisman_inventory"]=JsonSerializer.SerializeToNode(
                new CharStore.TalismanItem[]{new(0,Stone,[1,2,3]),new(1,OtherStone,[3,4,5]),new(2,WrongCareer,[2,3,4])});
            initial["worn_talisman"]=new JsonArray();
            Need(commit.Invoke(store,[store.FindCharacter(prior.Id)!,initial.ToJsonString()])!=null);
            var primaryPrior=store.FindCharacter(first.Id)!;
            Need(primaryPrior.AccountId==owner&&primaryPrior.Level==100&&primaryPrior.Job==0&&CharStore.GetGrowType(primaryPrior)==1&&
                CharStore.BagRange(primaryPrior,RetuneTool).Start==RetuneSlot&&CharStore.AllowedBagPosition(primaryPrior,RetuneTool,RetuneSlot)&&
                CharStore.BagRange(primaryPrior,ReforgeMaterial).Start==ReforgeSlot&&CharStore.AllowedBagPosition(primaryPrior,ReforgeMaterial,ReforgeSlot)&&
                !CharStore.LockedInBag(primaryPrior,RetuneSlot)&&!CharStore.LockedInBag(primaryPrior,ReforgeSlot)&&
                CharStore.GetInventory(primaryPrior).Count==2&&
                CharStore.GetInventory(primaryPrior).Any(v=>v.Slot==RetuneSlot&&v.ItemId==RetuneTool&&v.Count==2)&&
                CharStore.GetInventory(primaryPrior).Any(v=>v.Slot==ReforgeSlot&&v.ItemId==ReforgeMaterial&&v.Count==4)&&
                CharStore.GetTalismanItems(primaryPrior).Count==3);
            var descriptor=RuneBook.Find(Stone)!;
            Need(descriptor.Family==1&&descriptor.Rarity==3&&descriptor.Job==0&&descriptor.Grow==1&&descriptor.Level==95&&
                descriptor.CanWear(primaryPrior)&&CharStore.IsTalisman(Stone)&&CharStore.IsTalisman(OtherStone)&&
                RuneBook.Find(OtherStone)!.CanWear(primaryPrior)&&!RuneBook.Find(WrongCareer)!.CanWear(primaryPrior));
            // Synthetic business-only receipt; never identity, credentials or SQL rows.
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
            byte[] Change(ushort op)
            {
                var body=new byte[21];
                if(op==Retune)
                {
                    BitConverter.GetBytes((ushort)0).CopyTo(body,13);
                    BitConverter.GetBytes(Stone).CopyTo(body,15);
                    BitConverter.GetBytes((ushort)RetuneSlot).CopyTo(body,19);
                }
                else
                {
                    Need(op==Reforge);
                    BitConverter.GetBytes(ReforgeSlot).CopyTo(body,13);
                    BitConverter.GetBytes(0).CopyTo(body,17);
                }
                return body;
            }
            byte[] ExpectedAck(ushort op)
            {
                if(op==Retune)return [1];
                Need(op==Reforge);
                var result=new byte[13];result[0]=1;
                BitConverter.GetBytes(Stone).CopyTo(result,1);
                BitConverter.GetBytes(0u).CopyTo(result,5);
                BitConverter.GetBytes(0u).CopyTo(result,9);
                return result;
            }
            long? Timer(ushort op)=>session.PotionReadyAt.TryGetValue(-2000000000-op,out long next)?next:null;
            int cases=0,successes=0,rejected=0,cross=0,ownCooldown=0,retuneDebit=0,reforgeDebit=0;
            async Task Step(string name,ushort op,bool success,bool crossActive=false,bool ownActive=false)
            {
                Phase=name;var before=Capture();int id=session.Selected!.Id;
                Need(id==first.Id&&(op==Retune||op==Reforge));
                ushort otherOp=op==Retune?Reforge:Retune;
                var ownBefore=Timer(op);var otherBefore=Timer(otherOp);
                byte[] body=Change(op);
                Phase="timing";
                long start=Environment.TickCount64;
                if(crossActive)Need(otherBefore.HasValue&&otherBefore.Value>start);
                if(ownActive)Need(ownBefore.HasValue&&ownBefore.Value>start);
                else Need(!ownBefore.HasValue||ownBefore.Value<=start);
                Phase=name;
                var frames=await Request(op,body);
                long ended=Environment.TickCount64;
                Phase="timing";
                if(crossActive)Need(otherBefore.HasValue&&otherBefore.Value>ended);
                if(ownActive)Need(ownBefore.HasValue&&ownBefore.Value>ended);
                Phase=name;
                var ownAfter=Timer(op);var otherAfter=Timer(otherOp);
                Need(otherAfter==otherBefore&&
                    (success?ownAfter.HasValue&&ownAfter.Value>ended:ownAfter==ownBefore));
                if(crossActive)cross++;
                if(ownActive)ownCooldown++;
                var after=Capture();cases++;
                if(privateReceipt!=null)nativeCases.Add(new{Name=name,Opcode=op,Slot=session.Selected!.Slot,Body=body,
                    Success=success,CrossActive=crossActive,OwnActive=ownActive,Before=Projection(Own(before,id)),After=Projection(Own(after,id)),
                    Frames=frames.Select(f=>new{Class=f[0],Opcode=Op(f),Body=f[16..]}).ToArray()});
                if(!success)
                {
                    Need(frames.Length==3&&frames[0][0]==1&&Op(frames[0])==op&&frames[0].AsSpan(16).SequenceEqual(Packets.Fail(20))&&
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
                int slot=op==Retune?RetuneSlot:ReforgeSlot;
                uint material=op==Retune?RetuneTool:ReforgeMaterial;
                int cost=op==Retune?1:2;
                var inventory=CharStore.GetInventory(old);
                var consumed=inventory.Single(v=>v.Slot==slot);
                Need(consumed.ItemId==material&&consumed.Count>=cost);
                var expected=inventory.Where(v=>v.Slot!=slot).ToList();
                if(consumed.Count>cost)expected.Add((consumed.Slot,consumed.ItemId,consumed.Count-cost));
                if(op==Retune)retuneDebit+=cost;else reforgeDebit+=cost;
                Need(expected.OrderBy(v=>v.Slot).SequenceEqual(CharStore.GetInventory(saved).OrderBy(v=>v.Slot)));
                var oldStones=CharStore.GetTalismanItems(old).OrderBy(v=>v.Slot).ToArray();
                var newStones=CharStore.GetTalismanItems(saved).OrderBy(v=>v.Slot).ToArray();
                Need(oldStones.Length==3&&newStones.Length==3);
                for(int i=0;i<oldStones.Length;i++)
                {
                    Need(oldStones[i].Slot==newStones[i].Slot&&oldStones[i].Item==newStones[i].Item);
                    if(oldStones[i].Slot!=0)Need(oldStones[i].Sockets.SequenceEqual(newStones[i].Sockets));
                    else Need(newStones[i].Item==Stone&&newStones[i].Sockets.Length==3&&
                        newStones[i].Sockets.All(v=>v is >=1 and <=5)&&newStones[i].Sockets.Distinct().Count()==3);
                }
                var oldState=JsonNode.Parse(old.StateJson)!.AsObject();var newState=JsonNode.Parse(saved.StateJson)!.AsObject();
                foreach(string key in new[]{"inventory","talisman_inventory"}){oldState.Remove(key);newState.Remove(key);}
                Need(JsonNode.DeepEquals(oldState,newState)&&frames.Length==3&&
                    frames[0][0]==0&&Op(frames[0])==13&&frames[0].AsSpan(16).SequenceEqual(List(saved))&&
                    frames[1][0]==0&&Op(frames[1])==13&&frames[1].AsSpan(16).SequenceEqual(Main(saved))&&
                    frames[2][0]==1&&Op(frames[2])==op&&frames[2].AsSpan(16).SequenceEqual(ExpectedAck(op)));
                successes++;
            }
            await Select(0,first.Id);
            Need(!Timer(Retune).HasValue&&!Timer(Reforge).HasValue);
            await Step("retune-first",Retune,true);
            await Step("reforge-cross",Reforge,true,crossActive:true);
            await Step("reforge-own-cooldown",Reforge,false,ownActive:true);
            await Task.Delay(1100);
            await Step("reforge-second",Reforge,true);
            await Step("retune-cross",Retune,true,crossActive:true);
            await Step("retune-own-cooldown",Retune,false,ownActive:true);
            await Task.Delay(1100);
            await Step("retune-empty",Retune,false);
            await Step("reforge-empty",Reforge,false);
            Phase="reselect";
            string persisted=store.FindCharacter(first.Id)!.StateJson;
            await Select(0,first.Id);
            Need(store.FindCharacter(first.Id)!.StateJson==persisted&&cases==8&&successes==4&&rejected==4&&
                cross==2&&ownCooldown==2&&retuneDebit==2&&reforgeDebit==4&&CharStore.GetInventory(store.FindCharacter(first.Id)!).Count==0);
            if(privateReceipt!=null)
            {
                Phase="receipt";
                Need(nativeCases.Count==cases);
                File.WriteAllBytes(privateReceipt,JsonSerializer.SerializeToUtf8Bytes(new{
                    SourceCommit=Environment.GetEnvironmentVariable("SOURCE_COMMIT"),RustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT"),
                    OrdinaryRuneAlternating=true,ControlledPrior=true,Complete=true,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),
                    Primary=PriorReceipt(primaryPrior),Cases=nativeCases}));
            }
            Console.WriteLine("CSHARP_ORDINARY_RUNE_ALTERNATING_SOURCE_PASS cases=8 success=4 rejected=4 retune_debit=2 reforge_debit=4 cross=2 own_cooldown=2 reselect=1 controlled_prior=1 actual_draws=4");
        }
        catch
        {
            Console.WriteLine("CSHARP_ORDINARY_RUNE_ALTERNATING_SOURCE_FAIL phase="+Phase);
            Environment.ExitCode=1;
        }
        finally
        {
            try{if(temp!=null&&Directory.Exists(temp))Directory.Delete(temp,true);}
            catch{Console.WriteLine("CSHARP_ORDINARY_RUNE_ALTERNATING_SOURCE_FAIL phase=cleanup");Environment.ExitCode=1;}
        }
    }
}
