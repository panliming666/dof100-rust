using System.Reflection;
using System.Text.Json.Nodes;
using FreshRoot;

// Original storage metadata for three fixed older solo tickets only.
// No held item is constructed and no quest, owner, activation or slot
// entitlement operation is called. AllowedBagPosition is a layout query.
internal static class NativeOrdinaryTicketStorageObservation
{
    internal static void Pure()
    {
        if(Environment.GetEnvironmentVariable("SOURCE_COMMIT")!="68d38fbd5e2a26e6cbef6a500325a27299ddac1f")
            throw new InvalidDataException("Pinned ticket storage metadata required");
        void Need(bool ok){if(!ok)throw new InvalidDataException("Detached ticket storage observation mismatch");}
        const BindingFlags Private=BindingFlags.Static|BindingFlags.NonPublic;
        var split=typeof(CharStore).GetMethod("SplitLimit",Private)!;
        var capacity=typeof(CharStore).GetMethod("StackCapacity",Private)!;
        long[] items=[10319001,10319002,10319003];
        int[] positions=[0,1,2,3,8,9,64,65,96,97,120,121,65535];
        var state=JsonNode.Parse(CharStore.NewState(0))!.AsObject();
        state["inventory"]=new JsonArray();
        var neutral=new CharRow(1,"",0,"",1,0,state.ToJsonString());
        string original=neutral.StateJson;
        Need(CharStore.GetInventory(neutral).Count==0&&CharStore.GetExpansionExtraSlots(neutral)==0);
        ulong digest=0xcbf29ce484222325UL;
        void Feed(byte value){digest=unchecked((digest^value)*0x100000001b3UL);}
        void FeedNumber(long value,int bytes){for(int i=0;i<bytes;i++)Feed(unchecked((byte)(value>>(8*i))));}
        int allowed=0,rejected=0;
        foreach(long item in items){
            var category=CharStore.CategoryRange(item);
            var range=CharStore.BagRange(neutral,item);
            bool single=CompletionTickets.Single(item);
            bool protect=CompletionTickets.Protect(item);
            int splitLimit=(int)split.Invoke(null,[item])!;
            long stackCapacity=(long)capacity.Invoke(null,[item])!;
            Need(AdventureRules.Product(item)==null&&category==(65,120)&&range==(65,96)&&
                single&&protect&&CharStore.SeparateCopies(item)&&splitLimit==0&&stackCapacity==int.MaxValue);
            FeedNumber(item,8);FeedNumber(category.Start,4);FeedNumber(category.End,4);
            FeedNumber(range.Start,4);FeedNumber(range.End,4);Feed(single?(byte)1:(byte)0);Feed(protect?(byte)1:(byte)0);
            FeedNumber(splitLimit,4);FeedNumber(stackCapacity,8);
            foreach(int slot in positions){
                bool actual=CharStore.AllowedBagPosition(neutral,item,slot);
                bool expected=slot is >=3 and <=8 or >=65 and <=96;
                Need(actual==expected);
                FeedNumber(slot,4);Feed(actual?(byte)1:(byte)0);
                if(actual)allowed++;else rejected++;
            }
            Need(neutral.StateJson==original&&state.ToJsonString()==original&&CharStore.GetInventory(neutral).Count==0);
        }
        Need(items.Length==3&&allowed==12&&rejected==27&&digest==0x49486cc814ade136UL);
        Console.WriteLine($"CSHARP_ORDINARY_TICKET_STORAGE_OBSERVATION_PASS templates=3 protected=3 separate=3 non-adventure=3 split-metadata=3 allowed={allowed} rejected={rejected} digest={digest:x16} held=0 writes=0");
    }
}
