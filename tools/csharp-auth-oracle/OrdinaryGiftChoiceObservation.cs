using System.Reflection;
using System.Text.RegularExpressions;
using FreshRoot;

// Detached fixed-source membership observation. No gift planner, store,
// character, protocol handler or reward issuance is called.
internal static class NativeOrdinaryGiftChoiceObservation
{
    internal static void Pure()
    {
        if(Environment.GetEnvironmentVariable("SOURCE_COMMIT")!="68d38fbd5e2a26e6cbef6a500325a27299ddac1f")
            throw new InvalidDataException("Pinned ordinary gift choice source required");
        void Need(bool ok){if(!ok)throw new InvalidDataException("Detached ordinary gift choice observation mismatch");}
        const BindingFlags Private=BindingFlags.Static|BindingFlags.NonPublic;
        var catalog=typeof(GiftCatalog);
        var definitions=((Lazy<Dictionary<long,string>>)catalog.GetField("Definitions",Private)!.GetValue(null)!).Value;
        var section=catalog.GetMethod("Section",Private)!;
        var categories=catalog.GetMethod("Categories",Private)!;
        var numbers=catalog.GetMethod("Numbers",Private)!;
        string Section(string text,string tag)=>(string)section.Invoke(null,[text,tag])!;
        long[] Numbers(string text)=>(long[])numbers.Invoke(null,[text])!;
        var expected=new Dictionary<(long Parent,byte Category,byte Color),long[]>{
            [(10155152,0,0)]=[10155197],[(10155152,1,0)]=[10155198],
            [(10304847,0,0)]=[10304375,10304376],[(10304848,0,0)]=[10304375,10304376]
        };
        var observed=new Dictionary<(long Parent,byte Category,byte Color),long[]>();
        foreach(long parent in expected.Keys.Select(k=>k.Parent).Distinct().Order()){
            string text=definitions[parent];
            Need(Section(text,"stackable type").StartsWith("`[booster selection]`",StringComparison.Ordinal)&&
                Section(text,"booster selection num")=="1"&&Section(text,"minimum level")=="1"&&
                Section(text,"attach type")=="`[trade delete]`");
            foreach(string tag in new[]{"usable date","enable period","usable count","use limit"})
                Need(!Regex.IsMatch(text,@"(?m)^\["+Regex.Escape(tag)+@"\]"));
            foreach(Match block in (MatchCollection)categories.Invoke(null,[text])!){
                var match=Regex.Match(block.Groups[1].Value,@"^\s*(\d+)\s+(\d+)\s+");
                Need(match.Success);
                byte category=byte.Parse(match.Groups[1].Value),color=byte.Parse(match.Groups[2].Value);
                string content=block.Groups[1].Value[match.Length..];
                long[] values=Numbers(Section(content,"equipment"));
                Need(values.Length>0&&values.Length%2==0&&
                    Regex.Replace(content,@"(?ms)^\[equipment\]\s*.*?^\[/equipment\]","").Trim().Length==0);
                long[] choices=Enumerable.Range(0,values.Length/2).Select(i=>{
                    long child=values[2*i];
                    Need(values[2*i+1]==1&&definitions.TryGetValue(child,out var definition)&&
                        Section(definition!,"stackable type").StartsWith("`[booster selection]`",StringComparison.Ordinal));
                    return child;
                }).Order().ToArray();
                Need(choices.Distinct().Count()==choices.Length&&observed.TryAdd((parent,category,color),choices));
            }
        }
        Need(observed.Count==4&&observed.All(p=>expected.TryGetValue(p.Key,out var choices)&&p.Value.SequenceEqual(choices)));
        bool Match(long parent,byte category,byte color,long[] selected)=>
            selected.Length==1&&observed.TryGetValue((parent,category,color),out var choices)&&choices.Contains(selected[0]);
        ulong digest=0xcbf29ce484222325UL;
        void Feed(byte value){digest=unchecked((digest^value)*0x100000001b3UL);}
        void FeedLong(long value){for(int i=0;i<8;i++)Feed(unchecked((byte)(value>>(8*i))));}
        int valid=0;
        foreach(var pair in observed.OrderBy(p=>p.Key.Parent).ThenBy(p=>p.Key.Category).ThenBy(p=>p.Key.Color)){
            FeedLong(pair.Key.Parent);Feed(pair.Key.Category);Feed(pair.Key.Color);Feed(1);Feed(checked((byte)pair.Value.Length));
            foreach(long child in pair.Value){FeedLong(child);Need(Match(pair.Key.Parent,pair.Key.Category,pair.Key.Color,[child]));valid++;}
        }
        var invalid=new (long Parent,byte Category,byte Color,long[] Selected)[]{
            (0,0,0,[10304375]),(10304847,1,0,[10304375]),(10304848,0,1,[10304375]),
            (10304847,0,0,[]),(10304847,0,0,[10304375,10304375]),(10304848,0,0,[10304375,10304376]),
            (10155152,0,0,[10155198]),(10155152,1,0,[10155197]),(10304847,0,0,[10155197]),
            (10304848,0,0,[0])
        };
        foreach(var item in invalid)Need(!Match(item.Parent,item.Category,item.Color,item.Selected));
        Need(valid==6&&invalid.Length==10&&observed.Values.SelectMany(x=>x).Distinct().Count()==4&&digest==0x68cd28caea7d7250UL);
        Console.WriteLine($"CSHARP_ORDINARY_GIFT_CHOICE_OBSERVATION_PASS parents=3 categories=4 children=4 valid={valid} rejected={invalid.Length} digest={digest:x16} writes=0");
    }

    // Only requests that must fail before ReadSelection/ReadRandom.
    // The detached inputs intentionally carry no choice payload at all.
    // There is never a successful plan, preview, session, or store call.
    internal static void BulkRejectPure()
    {
        if(Environment.GetEnvironmentVariable("SOURCE_COMMIT")!="68d38fbd5e2a26e6cbef6a500325a27299ddac1f")
            throw new InvalidDataException("Pinned bulk rejection source required");
        void Need(bool ok){if(!ok)throw new InvalidDataException("Detached bulk rejection mismatch");}
        int countReject=0,heldReject=0,missingReject=0,lockReject=0;
        foreach(long parent in new long[]{10304847,10304848,10155152}){
            Need(GiftCatalog.Contains(parent));
            foreach(var (slot,count,locked,reason,category) in new (ushort,uint,bool,string,int)[]{
                (65,0,false,"Gift batch count must be between one and one hundred",0),
                (65,101,false,"Gift batch count must be between one and one hundred",0),
                (65,2,false,"礼盒数量不足。",1),
                (66,2,false,"礼盒数量不足。",1),
                (66,1,false,"No gift definition for the item in this slot",2),
                (65,1,true,"礼盒所在格已锁定。",3)
            }){
                var state=System.Text.Json.Nodes.JsonNode.Parse(CharStore.NewState(0))!.AsObject();
                state["inventory"]=new System.Text.Json.Nodes.JsonArray(new System.Text.Json.Nodes.JsonArray(65,parent,1));
                if(locked)state["inventory_locks"]=new System.Text.Json.Nodes.JsonObject{["65"]=true};
                var row=new CharRow(1,"",0,"",1,0,state.ToJsonString());
                string prior=row.StateJson;
                Need(CharStore.GetInventory(row).Count==1&&CharStore.GetInventory(row).Single()==(65,parent,1L)&&
                    CharStore.LockedInBag(row,65)==locked);
                // Minimal rejected header only, never a complete selection.
                byte[] incomplete=new byte[6];
                BitConverter.GetBytes(slot).CopyTo(incomplete,0);
                BitConverter.GetBytes(count).CopyTo(incomplete,2);
                bool rejected=false;
                try{_ = GiftCatalog.Build(row,incomplete,160,1800000000,0);}
                catch(InvalidDataException error){rejected=error.Message==reason;}
                Need(rejected&&row.StateJson==prior&&state.ToJsonString()==prior);
                switch(category){
                    case 0:countReject++;break;
                    case 1:heldReject++;break;
                    case 2:missingReject++;break;
                    case 3:lockReject++;break;
                }
            }
        }
        Need(countReject==6&&heldReject==6&&missingReject==3&&lockReject==3);
        Console.WriteLine("CSHARP_ORDINARY_GIFT_BULK_REJECT_PASS parents=3 rejected=18 count=6 held=6 missing=3 locked=3 outputs=0 writes=0");
    }
}
