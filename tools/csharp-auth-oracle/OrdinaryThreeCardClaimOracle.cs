using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeOrdinaryThreeCardClaimOracle
{
    private const BindingFlags StaticPrivate=BindingFlags.Static|BindingFlags.NonPublic;
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal const int Count=32;
    internal static object Metadata(){
        var gear=((Lazy<DungeonRewards.Gear[]>)typeof(DungeonRewards).GetField("CardGear",StaticPrivate)!.GetValue(null)!).Value;
        var shared=typeof(CharStore).GetMethod("SharedStone",StaticPrivate)!;
        var items=gear.Select(g=>new{Item=g.Id,g.Level,CardRarity=g.Rarity,Rarity=EquipmentMetadata.Rarity(g.Id),WornSlot=EquipmentMetadata.WornSlot(g.Id),Durability=RepairCatalog.MaxDurability(checked((int)g.Id)),VoucherDays=CharStore.VoucherDays(g.Id),SharedStone=(bool)shared.Invoke(null,[g.Id])!,Rune=CharStore.IsRune(g.Id),Talisman=CharStore.IsTalisman(g.Id),Jade=JadeInventory.IsJade(g.Id),Compass=JadeInventory.IsCompass(g.Id)}).ToArray();
        object Empty(string name)=>JsonSerializer.SerializeToElement(Activator.CreateInstance(typeof(GameServer).GetNestedType(name,BindingFlags.NonPublic)!,true)!);
        return new{Schema=1,SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Dungeon=3,Items=items,DefaultMail=Empty("AuctionMail"),DefaultAttachment=Empty("AuctionMailItem"),PaidCost=SettlementCardRound.PaidCost};
    }
    private static JsonElement World(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",db);return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);}
    private static CharRow Physical(string connection,int id){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id",db);cmd.Parameters.AddWithValue("id",id);return JsonSerializer.Deserialize<CharRow>((string)cmd.ExecuteScalar()!)!;}
    private static JsonElement? Mailbox(CharStore store){var bytes=store.ReadNativeDocument("auction-mailbox");return bytes==null?null:JsonSerializer.Deserialize<JsonElement>(bytes);}
    private static object? CacheObject(GameServer game)=>typeof(GameServer).GetField("_auctionState",Private)!.GetValue(game);
    private static JsonElement? Cache(GameServer game){var value=CacheObject(game);return value==null?null:JsonSerializer.SerializeToElement(value);}
    private static async Task<byte[][]> Frames(MemoryStream stream){stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();}
    private static void Fault(string connection,int kind,bool add,int id){using var db=new MySqlConnection(connection);db.Open();string name=$"ordinary_card_fault_{kind}";string sql=kind switch{1=>$"CREATE TRIGGER {name} BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='card asset rollback proof'",2=>$"CREATE TRIGGER {name} BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='card document partial proof'; END IF; END",3=>$"CREATE TRIGGER {name} BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={id} AND JSON_CONTAINS_PATH(JSON_UNQUOTE(JSON_EXTRACT(NEW.snapshot_json,'$.StateJson')),'one','$.pending_story_card_mail')=0 AND JSON_CONTAINS_PATH(JSON_UNQUOTE(JSON_EXTRACT(NEW.snapshot_json,'$.StateJson')),'one','$.dungeon_reward_receipts')=1 THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='card confirm partial proof'; END IF; END",_=>throw new InvalidDataException()};using var cmd=new MySqlCommand(add?sql:$"DROP TRIGGER IF EXISTS {name}",db);cmd.ExecuteNonQuery();}
    internal static CharRow Seed(CharStore store,CharRow prototype,int variant){
        if(variant is <0 or >=Count)throw new ArgumentOutOfRangeException(nameof(variant));var row=NativeOrdinaryThreeCombatOracle.Seed(store,prototype,6);var state=JsonNode.Parse(row.StateJson)!.AsObject();state["inventory"]=new JsonArray();state["gold"]=variant is 1 or 17?100000:variant==7?4000:variant==5?int.MaxValue:0;foreach(string key in new[]{"dungeon_reward_receipts","pending_story_cards","pending_story_card_mail","inventory_locks","equipment_lock","sort_lock"})state.Remove(key);
        return(CharRow?)typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString()])??throw new InvalidDataException("Original card receipt seed rejected");
    }
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;var ensure=typeof(GameServer).GetMethod("EnsureAuctionStateAsync",Private)!;var deliver=typeof(GameServer).GetMethod("DeliverStoryCardMailAsync",Private)!;var append=typeof(GameServer).GetMethod("AppendAuctionMail",Private)!;
        for(int variant=0;variant<Count;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"ordinary-three-card-claim-preview"));var seed=Seed(fixture.Store,prototype,variant);string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new MemoryStream();var s=new GameSession{Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            async Task Call(ushort op,byte[] body){stream.SetLength(0);stream.Position=0;await(Task)dispatch.Invoke(game,[stream,s,"ordinary-three-card-claim-setup",op,body])!;}
            void Setup(Action<JsonObject> change){var root=JsonNode.Parse(s.Selected!.StateJson)!.AsObject();change(root);s.Selected=(CharRow?)commit.Invoke(fixture.Store,[fixture.Store.FindCharacter(seed.Id),root.ToJsonString()])??throw new InvalidDataException($"Original card claim setup {variant} rejected");s.AcceptedQuests=CharStore.GetAcceptedQuests(s.Selected);}
            async Task<object> Step(string name,string kind,byte[] body,bool asset=true,bool reserve=true,bool doc=true,bool confirm=true){var row=s.Selected!;var physical=Physical(sql,seed.Id);var world=World(sql);var runtime=NativeRoomLoadingOracle.View(s);var cards=NativeOrdinaryThreeSettlementOracle.Cards(s);var mailbox=Mailbox(fixture.Store);var cache=Cache(game);var now=DateTimeOffset.UtcNow;bool owner=(bool)current.Invoke(game,[s])!;stream.SetLength(0);stream.Position=0;string? error=null;try{if(kind=="Deliver")await(Task)deliver.Invoke(game,[s])!;else{var args=new object?[core.GetParameters().Length];args[0]=stream;args[1]=s;args[2]="ordinary-three-card-claim-core";args[3]=(ushort)71;args[4]=body;await(Task)core.Invoke(game,args)!;}}catch(Exception e){error=e.GetBaseException().GetType().FullName;}var after=DateTimeOffset.UtcNow;
                return new{Name=name,Kind=kind,Body=body,Row=row,PhysicalBeforeRow=physical,PhysicalAfterRow=Physical(sql,seed.Id),SelectedAfter=s.Selected,BeforeWorld=world,AfterWorld=World(sql),BeforeRuntime=runtime,AfterRuntime=NativeRoomLoadingOracle.View(s),CardsBefore=cards,CardsAfter=NativeOrdinaryThreeSettlementOracle.Cards(s),MailboxBefore=mailbox,MailboxAfter=Mailbox(fixture.Store),CacheBefore=cache,CacheAfter=Cache(game),Now=now.ToUnixTimeSeconds(),ClockAfter=after.ToUnixTimeSeconds(),NowTicks=now.UtcTicks,ClockAfterTicks=after.UtcTicks,CurrentOwner=owner,AssetStoreOk=asset,ReserveStoreOk=reserve,MailStoreOk=doc,ConfirmStoreOk=confirm,Exception=error,Frames=await Frames(stream)};
            }
            try{
                await Call(4,BitConverter.GetBytes(checked((ushort)s.Roster.FindIndex(r=>r.Id==seed.Id))));s.Phase="Town";s.Town=38;s.Area=2;s.X=300;s.Y=250;s.Dir=5;await Call(16,[3,0,0,0,0]);await Call(37,[]);
                // Explicit original frozen-round input to C71. Full actual
                // six-room C39->C46->C71 is exported by SettlementOracle.Read.
                s.SettlementStarted=s.SettlementPublished=true;s.CardScrollReady=s.CardLayoutReady=true;s.CardEquipment=DungeonRewards.Card(s.Selected!.Level);s.CardRound=new SettlementCardRound([s]);s.CardRound.Deadline=DateTimeOffset.UtcNow.AddSeconds(8);s.AutoCardDue=s.CardRound.Deadline;
                await(Task)ensure.Invoke(game,[])!;
                var key=$"card:{s.DungeonEnteredAt.UtcTicks}";uint reward=s.CardEquipment;
                Setup(root=>{
                    if(variant is 2 or 4 or 19 or 20 or 21 or 22 or 25 or 26 or 28)root["inventory"]=new JsonArray(Enumerable.Range(9,32).Select(slot=>(JsonNode)new JsonArray(slot,reward,1)).ToArray());
                    if(variant is 3 or 26)root["inventory_locks"]=new JsonObject(Enumerable.Range(9,32).Select(slot=>new KeyValuePair<string,JsonNode?>(slot.ToString(),JsonValue.Create(false))));
                    if(variant==4)root["inventory_expansion_stage"]=1;
                    if(variant==29)root["inventory"]=new JsonArray(new JsonArray(121,3030,1),new JsonArray(121,3030,2));
                    if(variant==30){root["inventory"]=new JsonArray(new JsonArray(177,10149045,1));root["adventure_item_expiry"]=new JsonObject{{"177",new JsonArray(10149045,DateTimeOffset.UtcNow.ToUnixTimeSeconds()-1)}};}
                    if(variant==22){root["dungeon_reward_receipts"]=new JsonObject{{key,true}};root["pending_story_card_mail"]=new JsonObject{{key,reward}};root["gold"]=s.CardRound.Gold[0];}
                });
                if(variant==11)s.Phase="Town";if(variant==12)s.SettlementPublished=false;if(variant==13)s.CardLayoutReady=false;
                if(variant==14)s.CardRound.FreeOwners[0]=0;if(variant==15)s.CardRound.PaidOwners[0]=0;if(variant==16){s.FreeCardClaimed=true;s.FreeCardIndex=1;s.CardRound.FreeOwners[1]=0;}if(variant==17){s.PaidCardRevealed=true;s.PaidCardIndex=1;s.CardRound.PaidOwners[1]=0;}
                if(variant is 22 or 25){var auction=CacheObject(game)!;void Add(int id,string owner,bool read,bool expired){var mail=append.Invoke(game,[auction,id,owner,"赛丽亚","地下城通关奖励","装备栏已满，通关翻牌获得的装备已寄到邮箱。请腾出空间后领取。",0L,0L,new List<(long,long)>{(reward,1)},null,true])!;if(read)mail.GetType().GetProperty("Read")!.SetValue(mail,true);if(expired)mail.GetType().GetProperty("ExpiresAt")!.SetValue(mail,DateTimeOffset.UtcNow.ToUnixTimeSeconds()-1);}
                    if(variant==22){Add(seed.Id,seed.AccountId,false,false);((HashSet<string>)auction.GetType().GetProperty("StoryCardDeliveries")!.GetValue(auction)!).Add($"{seed.AccountId}/{seed.Id}/{key}");}
                    else{Add(seed.Id,seed.AccountId,false,false);Add(seed.Id,seed.AccountId,true,false);Add(seed.Id,seed.AccountId,false,true);Add(99,seed.AccountId,false,false);Add(seed.Id,"other_card_owner",false,false);}
                }
                if(variant==26){var field=typeof(GameServer).GetField("_auctionState",Private)!;var document=JsonNode.Parse(JsonSerializer.Serialize(CacheObject(game)))!.AsObject();var historyType=typeof(GameServer).GetNestedType("AuctionHistory",BindingFlags.NonPublic)!;var h=JsonSerializer.SerializeToNode(Activator.CreateInstance(historyType,true))!;document["History"]=new JsonArray(Enumerable.Range(0,2001).Select(_=>h.DeepClone()).ToArray());field.SetValue(game,JsonSerializer.Deserialize(document.ToJsonString(),field.FieldType));}
                fixture.Store.SaveNativeDocument("auction-mailbox",JsonSerializer.SerializeToUtf8Bytes(CacheObject(game)));
                if(variant==23){s.Selected=fixture.Store.GrantDungeonLoot(s.Selected,key,[(reward,1)],checked((int)s.CardRound.Gold[0]))??throw new InvalidDataException("Original card receipt replay setup failed");s.AcceptedQuests=CharStore.GetAcceptedQuests(s.Selected);}
                if(variant is 27 or 28){var root=JsonNode.Parse(s.Selected!.StateJson)!.AsObject();root["gold"]=1;if(commit.Invoke(fixture.Store,[fixture.Store.FindCharacter(seed.Id),root.ToJsonString()])==null)throw new InvalidDataException("Original card stale setup rejected");}
                if(variant==31)unregister.Invoke(game,[s]);
                byte[] request=variant switch{1=>[1,3],6 or 7 or 15 or 17=>[1,0],8=>[],9=>[4],10=>[0,0,0],24=>[0,2],_=>[0]};
                int fault=variant is 18 or 19?1:variant==20?2:variant==21?3:0;var commands=new List<object>();if(fault!=0)Fault(sql,fault,true,seed.Id);
                try{commands.Add(await Step("first","Claim",request,variant is not(18 or 19 or 27 or 28),variant is not(18 or 19 or 27 or 28),variant!=20,variant!=21));}finally{if(fault!=0)Fault(sql,fault,false,seed.Id);}
                if(variant is 27 or 28){s.Selected=fixture.Store.FindCharacter(seed.Id)!;s.AcceptedQuests=CharStore.GetAcceptedQuests(s.Selected);}commands.Add(await Step("repeat-or-retry","Claim",request));
                if(variant is 20 or 21){commands.Add(await Step("resume-pending-mail","Deliver",[]));commands.Add(await Step("resume-repeat","Deliver",[]));}
                if(variant==16)commands.Add(await Step("same-already-free","Claim",[1]));else if(variant==17)commands.Add(await Step("same-already-paid","Claim",[1,1]));else if(variant is 1 or 6 or 7 or 15)commands.Add(await Step("free-after-paid","Claim",[0]));else commands.Add(await Step("paid-after-free","Claim",[1,0]));
                cases.Add(new{Name=$"ordinary3-card-claim-{variant}",Variant=variant,FixtureKind="original-frozen-solo-round",Commands=commands});
            }finally{s.Stream=null;unregister.Invoke(game,[s]);}
        }
        Console.WriteLine($"CSHARP_ORDINARY3_CARD_CLAIM_SOURCE_PASS families={cases.Count} original-grant=true mail-asset-document-confirm=independent cache=source");return new{Metadata=Metadata(),Cases=cases};
    }
}
