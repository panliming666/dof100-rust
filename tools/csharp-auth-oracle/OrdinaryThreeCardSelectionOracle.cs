using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

internal static class NativeOrdinaryThreeCardSelectionOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal const int Count=4;
    internal static CharRow Seed(CharStore store,CharRow prototype,int variant){if(variant is <0 or >=Count)throw new ArgumentOutOfRangeException(nameof(variant));return NativeOrdinaryThreeCardClaimOracle.Seed(store,prototype,1);}
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
        for(int variant=0;variant<Count;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"ordinary-three-card-selection-preview"));var seed=Seed(fixture.Store,prototype,variant);var peer=fixture.Store.CreateCharacter(seed.AccountId,"卡轮切换角色",0,10,0)??throw new InvalidDataException("Original card-selection peer creation");var state=JsonNode.Parse(peer.StateJson)!.AsObject();state["tutorial_finished"]=true;peer=(CharRow?)commit.Invoke(fixture.Store,[peer,state.ToJsonString()])??throw new InvalidDataException("Original card-selection peer commit");var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new MemoryStream();var s=new GameSession{Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            object View()=>JsonSerializer.SerializeToElement(new{SelectedId=s.Selected?.Id,Runtime=NativeRoomLoadingOracle.View(s),Cards=NativeOrdinaryThreeSettlementOracle.Cards(s)});
            async Task<byte[][]> Call(ushort op,byte[] body){stream.SetLength(0);stream.Position=0;await(Task)dispatch.Invoke(game,[stream,s,"ordinary-three-card-selection",op,body])!;stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();}
            try{
                var initial=await Call(4,BitConverter.GetBytes(checked((ushort)s.Roster.FindIndex(r=>r.Id==seed.Id))));
                if(variant!=0){s.CardEquipment=DungeonRewards.Card(s.Selected!.Level);s.CardRound=new SettlementCardRound([s]);s.CardRound.Deadline=DateTimeOffset.UtcNow.AddSeconds(8);s.AutoCardDue=s.CardRound.Deadline;s.SettlementPublished=true;s.CardLayoutReady=s.CardScrollReady=true;if(variant>=2){s.FreeCardIndex=0;s.FreeCardClaimed=true;s.CardRound.FreeOwners[0]=0;s.CardRound.PublishedFree[s]=new(){0};}if(variant==3){s.PaidCardIndex=1;s.PaidCardRevealed=true;s.CardRound.PaidOwners[1]=0;s.CardRound.PublishedPaid[s]=new(){1};}}
                var commands=new List<object>();
                foreach(int id in new[]{peer.Id,0,seed.Id,0,peer.Id}){ushort op=id==0?(ushort)7:(ushort)4;byte[] body=id==0?[]:BitConverter.GetBytes(checked((ushort)s.Roster.FindIndex(r=>r.Id==id)));var before=View();var frames=await Call(op,body);commands.Add(new{Name=id==0?"deselect":"select",Opcode=op,Body=body,Before=before,After=View(),Frames=frames});if(s.Selected?.Id!=(id==0?null:(int?)id))throw new InvalidDataException("Original card-selection command denied");if(id==0){foreach(ushort missing in new ushort[]{71,72}){var emptyBefore=View();byte[] request=missing==71?new byte[]{0}:new byte[]{2,1,1};var emptyFrames=await Call(missing,request);commands.Add(new{Name="unselected-card-command",Opcode=missing,Body=request,Before=emptyBefore,After=View(),Frames=emptyFrames});}}}
                cases.Add(new{Name=$"ordinary3-card-selection-{variant}",Variant=variant,OriginalId=seed.Id,PeerId=peer.Id,FixtureKind="original-solo-round-retained-session-reference",InitialFrames=initial,Commands=commands});
            }finally{s.Stream=null;unregister.Invoke(game,[s]);}
        }
        Console.WriteLine($"CSHARP_ORDINARY3_CARD_SELECTION_SOURCE_PASS families={cases.Count} selection-commands=20 unselected-card-commands=16 retained-round=true null-selected=observed session-keys=source");return new{Cases=cases};
    }
}
