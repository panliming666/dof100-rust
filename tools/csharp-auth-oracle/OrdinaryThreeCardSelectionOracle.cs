using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeOrdinaryThreeCardSelectionOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal const int Count=4;
    private static CharRow Physical(string connection,int id){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id",db);cmd.Parameters.AddWithValue("id",id);return JsonSerializer.Deserialize<CharRow>((string)cmd.ExecuteScalar()!)!;}
    internal static CharRow Seed(CharStore store,CharRow prototype,int variant){if(variant is <0 or >=Count)throw new ArgumentOutOfRangeException(nameof(variant));return NativeOrdinaryThreeCardClaimOracle.Seed(store,prototype,1);}
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
        for(int variant=0;variant<Count;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"ordinary-three-card-selection-preview"));var seed=Seed(fixture.Store,prototype,variant);var peer=fixture.Store.CreateCharacter(seed.AccountId,"卡轮切换角色",0,10,0)??throw new InvalidDataException("Original card-selection peer creation");var state=JsonNode.Parse(peer.StateJson)!.AsObject();state["tutorial_finished"]=true;peer=(CharRow?)commit.Invoke(fixture.Store,[peer,state.ToJsonString()])??throw new InvalidDataException("Original card-selection peer commit");var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new MemoryStream();var s=new GameSession{Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            object View()=>JsonSerializer.SerializeToElement(new{SelectedId=s.Selected?.Id,Selected=s.Selected,Roster=s.Roster.ToArray(),Runtime=NativeRoomLoadingOracle.View(s),Cards=NativeOrdinaryThreeSettlementOracle.Cards(s)});
            async Task<byte[][]> Call(ushort op,byte[] body){stream.SetLength(0);stream.Position=0;await(Task)dispatch.Invoke(game,[stream,s,"ordinary-three-card-selection",op,body])!;stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();}
            try{
                var initial=await Call(4,BitConverter.GetBytes(checked((ushort)s.Roster.FindIndex(r=>r.Id==seed.Id))));
                if(variant!=0){s.CardEquipment=DungeonRewards.Card(s.Selected!.Level);s.CardRound=new SettlementCardRound([s]);s.CardRound.Deadline=DateTimeOffset.UtcNow.AddSeconds(8);s.AutoCardDue=s.CardRound.Deadline;s.SettlementPublished=true;s.CardLayoutReady=s.CardScrollReady=true;if(variant>=2){s.FreeCardIndex=0;s.FreeCardClaimed=true;s.CardRound.FreeOwners[0]=0;s.CardRound.PublishedFree[s]=new(){0};}if(variant==3){s.PaidCardIndex=1;s.PaidCardRevealed=true;s.CardRound.PaidOwners[1]=0;s.CardRound.PublishedPaid[s]=new(){1};}}
                if(variant==2)s.ChannelReconnect=true;
                // Nonzero original session inputs prove that C4/C7 update in
                // place. They are not new persistent role data or fake saves.
                if(variant==3){
                    s.Town=38;s.Area=1;s.X=451;s.Y=235;s.Dir=7;s.PreDungeonTown=37;s.PreDungeonArea=7;s.PreDungeonX=901;s.PreDungeonY=902;s.PreDungeonDir=3;
                    s.DungeonId=3;s.DungeonDifficulty=4;s.MapId=58553;s.Room=5;s.DungeonEnteredAt=DateTimeOffset.UtcNow.AddMinutes(-1);s.PaidRevivalEntry=s.DungeonEnteredAt;
                    s.RoomKills.Add(426);s.KilledByMap[58553]=new(){426};s.LoadedRooms[(2,3)]=58553;s.PendingRoom=(2,3,58553);s.DestroyedQuestObjects[(58553,12)]=2;
                    s.GroundDrops[200001]=new(200001,2001,3030,1,58553);s.PickedDrops.Add(200001);s.SpecialPeerReadyMap=303;s.SpecialPeerPublishedMap=304;s.Kills=9;s.Op43Count=7;s.Op31Sent=true;
                    s.SettlementStarted=true;s.PlayerDead=true;s.PcRoomBuff=1250;s.PrivilegeBuffEntry=12345;s.RoomLoad=new RoomLoadTiming(s);s.NeedTownAvatarResend=true;s.TownAvatarRefreshPending=true;
                    s.PotionReadyAt[8474]=12345;s.PendingStoryObject=new(seed.Id,s.DungeonEnteredAt,3205,3,58553,12,[1,2]);s.AcceptedQuests=new(){3346};
                    s.ChannelEntryAreaPending=true;s.SeriaEntryTown=39;s.SeriaDoorSentUntil=12345;s.SeriaMotion=new(seed.Id,450,327,100,12345);s.PendingStoryWalk=(seed.Id,3346,38,1,12345);
                    s.SirocoChainQuest=3205;s.EntryPetSerial=98765;s.MaterialRunPaid=true;s.PetFatiguePaid=9;
                }
                var commands=new List<object>();
                foreach(int id in new[]{peer.Id,0,seed.Id,0,peer.Id}){if(id==0&&variant==3){s.PotionReadyAt[8474]=56789;s.SeriaEntryTown=39;s.SeriaDoorSentUntil=56789;s.SeriaMotion=new(s.Selected!.Id,450,327,100,56789);s.PrivilegeBuffEntry=56789;s.RoomLoad=new RoomLoadTiming(s);s.RoomKills.Add(427);}ushort op=id==0?(ushort)7:(ushort)4;byte[] body=id==0?[]:BitConverter.GetBytes(checked((ushort)s.Roster.FindIndex(r=>r.Id==id)));var before=View();int physicalId=id==0?s.Selected!.Id:id;var physical=Physical(sql,physicalId);bool reconnect=s.ChannelReconnect;var frames=await Call(op,body);commands.Add(new{Name=id==0?"deselect":"select",Opcode=op,Body=body,Before=before,After=View(),Frames=frames,PhysicalBeforeRow=physical,PhysicalAfterRow=Physical(sql,physicalId),ChannelReconnect=reconnect,RoomType=s.Perks.RoomType,fixture.Store.PostgresUp});if(s.Selected?.Id!=(id==0?null:(int?)id))throw new InvalidDataException("Original card-selection command denied");if(id==0){foreach(ushort missing in new ushort[]{71,72}){var emptyBefore=View();byte[] request=missing==71?new byte[]{0}:new byte[]{2,1,1};var emptyFrames=await Call(missing,request);commands.Add(new{Name="unselected-card-command",Opcode=missing,Body=request,Before=emptyBefore,After=View(),Frames=emptyFrames});}}}
                cases.Add(new{Name=$"ordinary3-card-selection-{variant}",Variant=variant,OriginalId=seed.Id,PeerId=peer.Id,FixtureKind="original-solo-round-retained-session-reference",InitialFrames=initial,Commands=commands});
            }finally{s.Stream=null;unregister.Invoke(game,[s]);}
        }
        Console.WriteLine($"CSHARP_ORDINARY3_CARD_SELECTION_SOURCE_PASS families={cases.Count} selection-commands=20 unselected-card-commands=16 retained-round=true null-selected=observed session-keys=source");return new{Cases=cases};
    }
}
