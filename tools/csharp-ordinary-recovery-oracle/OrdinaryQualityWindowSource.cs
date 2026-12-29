using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

// The original ordinary adjustment box window only. No confirmation
// C81, quality roll, new item, payment, activation, or natural acquisition.
internal static class OrdinaryQualityWindowSource
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private const uint Tool=15;
    private static string Phase="configuration";
    private static void Need(bool condition)
    {
        if(!condition)throw new InvalidDataException("Original ordinary quality window observation");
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
            Need(EquipmentAdjustments.Data.Value.Quality.TryGetValue(Tool,out var rule)&&
                rule.Kind==0&&rule.MinimumLevel==1&&rule.Jobs.SequenceEqual(new[]{"[all]"})&&
                rule.MinimumPercent==-1&&rule.MaximumPercent==-1&&rule.Parts.Length==0&&
                rule.ExcludedRarities.Length==0&&rule.RequiredRarity==-1&&
                FestivalSupplies.EventOf(Tool)==0&&CharStore.CategoryRange(Tool)==(65,120)&&
                !CharStore.IsKnownEquipment(Tool)&&!CharStore.SeparateCopies(Tool)&&CharStore.VoucherDays(Tool)==0&&
                !RegularPotions.Items.ContainsKey(Tool)&&!ModCatalog.Data.Gifts.ContainsKey(Tool)&&AvatarCraftCatalog.Tool(Tool)==null);
            var cap=(long)typeof(CharStore).GetMethod("StackCapacity",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[(long)Tool])!;
            Need(cap>=2);
            Phase="fixture";
            temp=Directory.CreateTempSubdirectory("ordinary-quality-window-").FullName;
            var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
            var log=new FileLog(Path.Combine(temp,"private-log"));
            var store=new CharStore(cfg,log,Path.Combine(temp,"private-world"));
            Need(store.Counts()==(0,0));
            string nonce=Guid.NewGuid().ToString("N")[..12];
            string owner="quality"+nonce,otherOwner="peer"+nonce;
            Need(store.CreateAccount(owner,Guid.NewGuid().ToString("N")));
            Need(store.CreateAccount(otherOwner,Guid.NewGuid().ToString("N")));
            var first=store.CreateCharacter(owner,"品级本人",0,0,0)!;
            var sibling=store.CreateCharacter(owner,"品级同户",0,1,0)!;
            var other=store.CreateCharacter(otherOwner,"品级异户",0,0,0)!;
            Need(first!=null&&sibling!=null&&other!=null&&first.Level==1&&first.Job==0&&first.AccountId==owner&&
                sibling.AccountId==owner&&other.AccountId==otherOwner&&first.Id!=sibling.Id&&first.Id!=other.Id&&
                !CharStore.GetInventory(sibling).Any(v=>v.Slot==65)&&!CharStore.GetInventory(other).Any(v=>v.Slot==65));
            // Normal original created role. Only these controlled synthetic
            // prior holdings and the original lock are installed before any
            // current gameplay command; no original acquisition is asserted.
            var state=JsonNode.Parse(first.StateJson)!.AsObject();
            var bag=state["inventory"]!.AsArray();
            Need(!CharStore.GetInventory(first).Any(v=>v.Slot is >=65 and <=67)&&
                !bag.Any(v=>v![0]!.GetValue<int>() is >=65 and <=67));
            foreach(int slot in new[]{65,66,67})
            {
                Need(CharStore.AllowedBagPosition(first,Tool,slot)&&!CharStore.LockedInBag(first,slot));
                foreach(string key in new[]{"equipment_lock","inventory_locks","sort_lock","unsealed","durability","equipment_craft","change_ability","adventure_item_expiry"})
                    Need(state[key]==null||state[key] is JsonObject map&&!map.ContainsKey(slot.ToString()));
            }
            bag.Add(new JsonArray(65,Tool,2));bag.Add(new JsonArray(66,Tool,1));
            state["inventory_locks"]??=new JsonObject();state["inventory_locks"]!["66"]=true;
            var replacement=first with{StateJson=state.ToJsonString()};
            var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
            Need(commit.Invoke(store,[store.FindCharacter(first.Id)!,replacement.StateJson])!=null);
            var held=store.FindCharacter(first.Id)!;
            Need(CharStore.GetInventory(held).Single(v=>v.Slot==65)==(65,(long)Tool,2L)&&
                CharStore.GetInventory(held).Single(v=>v.Slot==66)==(66,(long)Tool,1L)&&
                CharStore.LockedInBag(held,66)&&!CharStore.LockedInBag(held,65)&&
                !CharStore.GetInventory(held).Any(v=>v.Slot==67));

            // Runner-private synthetic business projection only. Account,
            // character identity, credential and physical SQL rows never leave this process.
            var nativeCases=new List<object>();
            object Projection(CharRow row)
            {
                var current=JsonNode.Parse(row.StateJson)!.AsObject();
                return new{Bag=current["inventory"]?.DeepClone(),Locks=current["inventory_locks"]?.DeepClone(),
                    Gold=CharStore.GetGold(row)};
            }
            object PriorReceipt(CharRow row)=>new{row.Level,row.Job,Grow=CharStore.GetGrowType(row),Held=Projection(row)};
            var siblingPrior=store.FindCharacter(sibling.Id)!;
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
                await (Task)dispatch.Invoke(game,[wire,session,"ordinary-quality-window",opcode,body])!;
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
                    Need(id==first.Id&&slot==65&&item.ItemId==Tool&&item.Count==2&&!CharStore.LockedInBag(prior,slot)&&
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
            await Step("wrong-code",65,46,16,false);
            await Step("zero-code",65,47,0,false);
            Phase="reselect";
            string prior=store.FindCharacter(first.Id)!.StateJson;
            await Select(1,sibling.Id);
            await Step("sibling-empty",65,48,Tool,false);
            Phase="reselect";
            await Select(0,first.Id);
            Need(store.FindCharacter(first.Id)!.StateJson==prior);
            await Step("reselect-open",65,49,Tool,true);
            Need(cases==8&&successes==3&&rejected==5);
            if(privateReceipt!=null)
            {
                Phase="receipt";
                Need(nativeCases.Count==cases);
                File.WriteAllBytes(privateReceipt,JsonSerializer.SerializeToUtf8Bytes(new{
                    SourceCommit=Environment.GetEnvironmentVariable("SOURCE_COMMIT"),RustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT"),
                    OrdinaryQualityWindow=true,ControlledPrior=true,Complete=true,
                    Primary=PriorReceipt(held),Sibling=PriorReceipt(siblingPrior),Cases=nativeCases}));
            }
            Console.WriteLine("CSHARP_ORDINARY_QUALITY_WINDOW_SOURCE_PASS tool=15 cases=8 success=3 rejected=5 consumed=0 writes=0 reselect=1 controlled_prior=1");
        }
        catch
        {
            Console.WriteLine("CSHARP_ORDINARY_QUALITY_WINDOW_SOURCE_FAIL phase="+Phase);Environment.ExitCode=1;
        }
        finally
        {
            try{if(temp!=null&&Directory.Exists(temp))Directory.Delete(temp,true);}
            catch{Console.WriteLine("CSHARP_ORDINARY_QUALITY_WINDOW_SOURCE_FAIL phase=cleanup");Environment.ExitCode=1;}
        }
    }
}
