using System.Reflection;
using System.Text.Json.Nodes;
using FreshRoot;

// Fresh route fixtures feed the existing actual TCP source trace. Expected
// packets and counts always come from the original dispatcher and socket.
internal static class NativeTutorialNetworkOracle
{
    internal const int Count=18;
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal static CharRow Seed(CharStore store,CharRow row,int variant){
        var route=TutorialCatalog.Routes[variant];
        row=NativeGuildOracle.Seed(store,row,0);
        row=NativeSocialStateOracle.Seed(store,row,0);
        var state=JsonNode.Parse(CharStore.NewState(route.Job,1,(byte)route.Grow))!.AsObject();
        state["tutorial_finished"]=false;
        row=row with{Level=1,Job=route.Job,StateJson=state.ToJsonString()};
        var field=typeof(CharStore).GetField("_file",Private)!;var old=field.GetValue(store)!;
        var next=old.GetType().GetMethod("StageRoster")!.Invoke(old,null)!;
        var property=next.GetType().GetProperty("Characters")!;
        property.SetValue(next,((List<CharRow>)property.GetValue(old)!).Select(p=>p.Id==row.Id?row:p).ToList());
        typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);
        return store.ListCharacters(row.AccountId).Single(p=>p.Id==row.Id);
    }
    internal static (ushort Opcode,byte[] Body)[] Commands(int variant){
        var route=TutorialCatalog.Routes[variant];var layout=TutorialCatalog.Layouts.Single(p=>p.Id==route.Dungeon);
        var first=layout.Rooms[0];var second=layout.Rooms[1];
        byte[] next=route.Dungeon==7115?[1,0]:[checked((byte)second.X),checked((byte)second.Y)];
        byte[] back=route.Dungeon==7115?[1,255]:[checked((byte)first.X),checked((byte)first.Y)];
        return [(37,[]),(45,[0,0]),(120,[]),(37,[]),(37,[255,1,2]),
            (45,next),(37,[]),(143,[0,38,0,0,0,1]),(143,[0,38,0,0,0,1]),
            (45,back),(37,[]),(45,back),(37,[]),
            (42,[]),(42,[255]),(120,[]),(37,[]),(45,[0,0]),(143,[255]),(143,[])];
    }
}
