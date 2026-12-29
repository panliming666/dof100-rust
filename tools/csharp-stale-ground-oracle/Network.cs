using FreshRoot;
using System.Text.Json;
using System.Text.Json.Nodes;

internal static class NativeStaleGroundNetwork
{
    internal static async Task<object> Run(GameServer game,GameSession session,CharStore store,
        Func<ushort,byte[],Task<byte[][]>> call,Func<object> checkpoint,DungeonGroundDrop gold,List<byte[]> publications,
        string owner,long initialNow,JsonElement initial,object entryEntropy,byte[] area)
    {
        var rooms=Packets.DungeonRooms(3).Select(map=>new{Map=map,Actors=Packets.BaseRoomMonsters(map).Select(actor=>(uint)actor.Item1).ToArray()}).ToArray();
        uint firstMap=session.MapId;var firstActors=rooms.Single(room=>room.Map==firstMap).Actors;
        foreach(uint actor in firstActors)if(!session.RoomKills.Contains(actor))await call(39,BitConverter.GetBytes(actor));
        var steps=new List<object>();int rejected=0;
        object View()=>new{session.Phase,session.Account,session.Selected,session.MapId,GroundDrops=session.GroundDrops.Values.ToArray()};
        async Task Step(string name,ushort opcode,byte[] body,bool reject=false){
            Console.WriteLine("STALE_GROUND_TCP_SOURCE_CASE "+name);long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var before=JsonSerializer.SerializeToElement(checkpoint());var view=JsonSerializer.SerializeToElement(View());
            var frames=await call(opcode,body);var after=JsonSerializer.SerializeToElement(checkpoint());var next=JsonSerializer.SerializeToElement(View());
            if(reject){rejected++;if(!JsonNode.DeepEquals(JsonNode.Parse(before.GetRawText()),JsonNode.Parse(after.GetRawText()))||!JsonNode.DeepEquals(JsonNode.Parse(view.GetRawText()),JsonNode.Parse(next.GetRawText()))||frames.Length!=1||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=43||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,22,0}))throw new InvalidOperationException("Original network stale rejection changed ground or assets");}
            steps.Add(new{Name=name,Opcode=opcode,Body=body,NowMillis=now,Before=before,After=after,Runtime=view,RuntimeAfter=next,Reject=reject,Frames=frames});
        }
        if(Packets.RoomAt(3,1,1).MapId==0)throw new InvalidOperationException("Original adjacent room required");
        await Step("next-room",45,[1,1]);await Step("load-neighbor",37,[]);
        if(session.MapId==firstMap)throw new InvalidOperationException("Original legal room transition required");
        await Step("old-map-rejected",43,BitConverter.GetBytes(gold.Key),true);
        foreach(uint actor in rooms.Single(room=>room.Map==session.MapId).Actors)await Step("neighbor-kill-"+actor,39,BitConverter.GetBytes(actor));
        await Step("return-original-room",45,[0,1]);await Step("load-original-room",37,[]);
        if(session.MapId!=firstMap||session.GroundDrops[gold.Key].Picked)throw new InvalidOperationException("Original stale request must retain same unpicked instance");
        await Step("same-instance-retry",43,BitConverter.GetBytes(gold.Key));
        if(!session.GroundDrops[gold.Key].Picked)throw new InvalidOperationException("Original retry must pick original instance");
        await Step("same-instance-repeat",43,BitConverter.GetBytes(gold.Key));
        await Step("retreat-town",42,[]);await Step("town-stale-rejected",43,BitConverter.GetBytes(gold.Key),true);
        await Step("deselect",7,[]);await Step("unselected-stale-rejected",43,BitConverter.GetBytes(gold.Key),true);
        await Step("reselect",4,[0,0]);await Step("reselected-stale-rejected",43,BitConverter.GetBytes(gold.Key),true);
        Console.WriteLine($"CSHARP_STALE_GROUND_NETWORK_PASS rejected={rejected} retry=actual-room-return source-ground=actual39");
        return new{Schema=1,SourceCommit="fd72e69992bcdf9cf46257469944832420df8a28",Owner=owner,InitialNowMillis=initialNow,Initial=initial,EntryEntropy=entryEntropy,AreaBody=area,Rooms=rooms,PublicationFrames=publications,Published=gold,Steps=steps};
    }
}
