#nullable enable
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

// Dedicated ordinary-3 growth source receipt. The original source's actual
// full dispatcher supplies the entry, paid fatigue ledger, rooms and C46.
internal static class NativeOrdinaryPetGrowthOracle
{
    private const string Source="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private static readonly (uint Adult,uint Egg)[] AllowedForms=[
        (63008,63013),(63009,63014),(63010,63015),(63011,63016),(63012,63017),
        (63040,63039),(63042,63041),(63044,63043),(63046,63045),(63048,63047),
        (63052,63051),(63054,63053),(63056,63055),(63062,63061),(63064,63063),
        (63066,63065),(63068,63067),(63072,63071),(63074,63073),(63076,63075),
        (63078,63077),(63080,63079),(63082,63081),(63088,63087),(63090,63089),
        (63092,63091),(63094,63093),(63096,63095),(63098,63097),(63100,63099),
        (63102,63101),(63104,63103),(63106,63105),(63108,63107),(63110,63109),
        (63112,63111),(63114,63113),
        (63144,63143),(63146,63145),(63148,63147),(63150,63149),(63152,63151),
        (63154,63153),(63156,63155),(63164,63163),(63166,63165),(63168,63167),
        (63170,63169),(63172,63171),(63174,63173),(63176,63175),(63178,63177),
        (63198,63209),(63199,63210),(63245,63244),(63246,63247),(63248,63249),
        (63270,63271),(63272,63273),(63274,63275),(63276,63277),(63278,63279),
        (63280,63281),(63282,63283),(63284,63285),(63286,63287),(63288,63289),
        (63310,63348),(63311,63349),(63312,63350),(63313,63351),(63314,63352),
        (63315,63353),(63316,63354),(63317,63355),(63318,63356),(63319,63357),
        (63320,63358),(63321,63359),(63322,63360),(63323,63361),(63324,63362),
        (63325,63363),(63326,63364),(63327,63365),(63328,63366),(63329,63367),
        (63330,63368),(63331,63369),(63332,63370),(63333,63371),(63334,63372),
        (63335,63373),(63336,63374),(63337,63375),(63338,63376),(63339,63377),
        (63340,63378),(63341,63379),(63342,63380),(63343,63381),(63344,63382),
        (63345,63383),(63346,63384),(63347,63385),(63405,63403),(63406,63404),
        (63423,63421),(63424,63422),(63474,63477),(63475,63478),(63476,63479)
    ];
    private static object Metadata()
    {
        var thresholds=(uint[])typeof(PetProgress).GetField("Thresholds",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;
        var forms=new List<uint[]>();
        foreach(var (item,eggItem) in AllowedForms){
            var adult=PetProgress.Definition(item)!;var egg=PetProgress.Definition(eggItem)!;
            if(adult is not{Egg:false,Start:1,Max:50,Output:0,At:0,Quest:false,Kind:not(178 or 377)}||
               egg is not{Egg:true,Start:1,Max:50,At:0,Quest:false}||egg.Output!=item||egg.Kind!=adult.Kind||
               ModCatalog.Data.Pets.ContainsKey(item)||ModCatalog.Data.Pets.ContainsKey(eggItem)||
               FestivalSupplies.EventOf(item)!=0||FestivalSupplies.EventOf(eggItem)!=0||
               CharStore.VoucherDays(item)!=0||CharStore.VoucherDays(eggItem)!=0)
                throw new InvalidOperationException($"Original ordinary pet form mismatch adult={item} egg={eggItem}");
            forms.Add([item,eggItem,(uint)adult.Kind,adult.Start,adult.Max]);
        }
        return new{SourceCommit=Source,Thresholds=thresholds,Forms=forms};
    }
    internal static void Pure(string expectedPath)
    {
        if(!JsonNode.DeepEquals(JsonNode.Parse(File.ReadAllText(expectedPath)),JsonSerializer.SerializeToNode(Metadata())))
            throw new InvalidOperationException("Actual source pet growth metadata mismatch");
        // Pure source rule only: no persistence, session, entitlement, or
        // claim. The actual paid natural dispatcher is exercised below.
        foreach(var (adultItem,eggItem) in AllowedForms){
        var egg=PetProgress.New(0,eggItem,101);
        var p=PetProgress.Hatch(egg)! with{Slot=1000};
        var row=new CharRow(1,"pure",0,"纯规则",17,0,PetInventory.Write("{}",[p]));
        string first=PetProgress.Grow(row,row.StateJson,101,1);
        var firstRow=row with{StateJson=first};
        string second=PetProgress.Grow(firstRow,first,101,1);
        var secondRow=row with{StateJson=second};
        if(p.Item!=adultItem||p.Level!=1||p.Exp!=0||p.Serial!=101||
           PetInventory.Read(firstRow)[0] != (p with{Exp=1}) ||
           PetInventory.Read(secondRow)[0] != (p with{Exp=2,Level=2}) ||
           PetProgress.Grow(row,row.StateJson,102,1)!=row.StateJson ||
           PetProgress.Grow(row,row.StateJson,101,0)!=row.StateJson)
            throw new InvalidOperationException($"Original pure growth rule changed adult={adultItem} egg={eggItem}");
        }
        Console.WriteLine("CSHARP_ORDINARY_PET_GROWTH_PURE_PASS forms=112 thresholds=55");
    }
    // Read-only source metadata. No pet instance, character, account, paid
    // settlement, quest completion, eligibility or persistence is constructed.
    // An automatic-form boundary and a quest Step are different observations;
    // neither result authorizes an evolution or awards experience.
    internal static void EvolutionCatalogPure()
    {
        static void Need(bool condition)
        {
            if(!condition)throw new InvalidOperationException("Original pet evolution metadata mismatch");
        }
        Need(Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Source);
        const BindingFlags Flags=BindingFlags.Static|BindingFlags.NonPublic;
        var forms=(Dictionary<uint,PetProgress.Form>)typeof(PetProgress).GetField("Forms",Flags)!.GetValue(null)!;
        var thresholds=(uint[])typeof(PetProgress).GetField("Thresholds",Flags)!.GetValue(null)!;
        var floor=typeof(PetProgress).GetMethod("Floor",Flags)!;
        uint ReadFloor(int level)=>(uint)floor.Invoke(null,[level])!;
        Need(thresholds.Length==55&&thresholds[0]==2&&
            thresholds.Zip(thresholds.Skip(1),(a,b)=>a<b).All(x=>x));
        (uint Item,uint Next,int At,uint Threshold)[] expected=[
            (63000,63001,20,315),(63019,63020,20,315),(63027,63029,22,388),
            (63032,63033,20,315),(63036,63037,10,71),(63188,63189,3,5)
        ];
        var automatic=forms.Where(p=>!p.Value.Egg&&p.Value.Max>0&&!p.Value.Quest&&
            p.Value.At>0&&p.Value.Output>0).OrderBy(p=>p.Key).ToArray();
        Need(automatic.Select(p=>p.Key).SequenceEqual(expected.Select(p=>p.Item)));
        foreach(var (item,next,at,threshold) in expected)
        {
            var form=PetProgress.Definition(item);
            var target=PetProgress.Definition(next);
            Need(form is {Egg:false,Quest:false,Start:1,Max:50}&&
                form.Output==next&&form.At==at&&at>form.Start&&at<=form.Max&&
                target is {Egg:false,Quest:true,Max:50}&&target.Start<=at&&
                !ModCatalog.Data.Pets.ContainsKey(item)&&!ModCatalog.Data.Pets.ContainsKey(next));
            Need(ReadFloor(at)==threshold&&thresholds[at-2]==threshold&&
                ReadFloor(at-1)<threshold);
        }
        var quests=forms.Where(p=>!p.Value.Egg&&p.Value.Quest).OrderBy(p=>p.Key).ToArray();
        Need(quests.Select(p=>p.Key).SequenceEqual(new uint[]
            {63001,63003,63020,63029,63033,63037,63189,63190}));
        Need(quests.All(p=>p.Value.At>0&&p.Value.At<=p.Value.Max&&
            p.Value.Start<=p.Value.At&&ReadFloor(p.Value.At)==thresholds[p.Value.At-2]));
        var steps=PetProgress.Steps.OrderBy(p=>p.Key).ToArray();
        Need(steps.Length==13&&steps.Count(p=>p.Value.Next>0)==11&&
            steps.Count(p=>p.Value.Next==0)==2&&
            steps.Count(p=>p.Value.Material>0)==6&&steps.Count(p=>p.Value.Dungeon>0)==5);
        Need(steps.All(p=>PetProgress.Evolves(p.Key)==(p.Value.Next>0)));
        Need(!PetProgress.Evolves(0)&&!PetProgress.Evolves(uint.MaxValue)&&
            PetProgress.Definition(0)==null&&PetProgress.Definition(uint.MaxValue)==null);
        Console.WriteLine("CSHARP_ORDINARY_PET_EVOLUTION_CATALOG_PASS automatic=6 quest_forms=8 steps=13 quest_evolves=11 no_evolve=2 material_steps=6 dungeon_steps=5 thresholds=55 unknown=2 read_only=1");
    }
    // Detached numerical boundary observations only. The inputs are invented
    // unit-test numbers, not a real player's earned EXP or quest eligibility.
    // Grow returns a new JSON string; no store, DB, session or dispatcher is
    // opened, and the returned data is never saved or published.
    internal static void EvolutionBoundaryPure()
    {
        static void Need(bool condition)
        {
            if(!condition)throw new InvalidOperationException("Original detached pet evolution boundary mismatch");
        }
        Need(Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Source);
        Need(PetProgress.Definition(63036) is {Egg:false,Start:1,Max:50,Output:63037,At:10,Quest:false}&&
            PetProgress.Definition(63037) is {Egg:false,Start:1,Max:50,At:30,Quest:true});
        const uint serial=101;
        int cases=0,unchanged=0;
        void Observe(PetItem input,uint observedSerial,int fatigue,PetItem expected)
        {
            // Sentinel identity only; the row is not registered or persisted.
            const string marker="{\"detached_observation\":1}";
            string prior=PetInventory.Write(marker,[input]);
            var row=new CharRow(0,"",0,"",1,0,prior);
            Need(!PetArtifacts.Active(row,PetInventory.Read(row)).Any());
            string result=PetProgress.Grow(row,prior,observedSerial,fatigue);
            Need(row.StateJson==prior&&PetInventory.Read(row).SequenceEqual(new[]{input}));
            Need(PetInventory.Read(row with{StateJson=result}).SequenceEqual(new[]{expected}));
            var other=JsonNode.Parse(result)!.AsObject();
            other.Remove("pet_inventory");
            Need(JsonNode.DeepEquals(other,JsonNode.Parse(marker)));
            if(expected==input){
                Need(result==prior);
                unchanged++;
            }
            cases++;
        }
        var before=new PetItem(1000,63036,serial,Level:9,Exp:69);
        Observe(before,serial,1,before with{Exp=70});
        var edge=before with{Exp=70};
        Observe(edge,serial,1,edge with{Item=63037,Level=10,Exp=71});
        Observe(edge,serial+1,1,edge);
        Observe(edge,serial,0,edge);
        var hungry=edge with{Satiety=0};
        Observe(hungry,serial,1,hungry);
        // The quest-tagged form grows normally but never performs its task
        // transition solely because the numerical level reaches the boundary.
        var questEdge=new PetItem(1000,63037,serial,Level:29,Exp:784);
        Observe(questEdge,serial,1,questEdge with{Level=30,Exp=785});
        Need(cases==6&&unchanged==3);
        Console.WriteLine("CSHARP_ORDINARY_PET_EVOLUTION_BOUNDARY_PASS cases=6 adjacent=1 auto=1 unchanged=3 quest_no_auto=1 read_only=1");
    }
    // Detached task-shape observation only: no accepted task, current
    // player, progress, fee, reward, session or database is constructed.
    // Evolve returns a new JSON string, never a completion authorization.
    internal static void TaskEvolutionBoundaryPure()
    {
        static void Need(bool condition)
        {
            if(!condition)throw new InvalidOperationException("Original detached task evolution boundary mismatch");
        }
        Need(Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Source);
        var floor=typeof(PetProgress).GetMethod("Floor",BindingFlags.Static|BindingFlags.NonPublic)!;
        uint ReadFloor(int level)=>(uint)floor.Invoke(null,[level])!;
        const uint serial=101;
        (uint Quest,uint Item,uint Next,byte Level)[] edges=[
            (2102,63001,63002,32),(2104,63029,63030,36),(2108,63020,63021,35),
            (2111,63033,63034,35),(2112,63037,63038,30)
        ];
        int positive=0,rejected=0,writerRejected=0;
        void Observe(uint quest,PetItem input,uint bound,PetItem? expected)
        {
            var marker=new JsonObject{
                ["detached_observation"]=1,
                ["pet_quest_serial"]=new JsonObject{[quest.ToString()]=bound}
            };
            // The original physical-format writer itself rejects a zero
            // serial; never manufacture an invalid persisted JSON shape to
            // reach Evolve. Other cases must actually reach the pure reducer.
            if(input.Serial==0){
                Need(expected==null);
                bool denied=false;
                try{_=PetInventory.Write(marker.ToJsonString(),[input]);}
                catch(InvalidDataException){denied=true;}
                Need(denied&&!marker.ContainsKey("pet_inventory"));
                writerRejected++;
                return;
            }
            string prior=PetInventory.Write(marker.ToJsonString(),[input]);
            var row=new CharRow(0,"",0,"",1,0,prior);
            string? result=PetProgress.Evolve(row,prior,quest);
            Need(row.StateJson==prior&&PetInventory.Read(row).SequenceEqual(new[]{input}));
            if(expected==null){
                Need(result==null);
                rejected++;
                return;
            }
            Need(result!=null);
            Need(PetInventory.Read(row with{StateJson=result!}).SequenceEqual(new[]{expected}));
            var rest=JsonNode.Parse(result!)!.AsObject();
            rest.Remove("pet_inventory");
            Need(JsonNode.DeepEquals(rest,marker));
            positive++;
        }
        foreach(var (quest,item,next,level) in edges)
        {
            var form=PetProgress.Definition(item);
            var target=PetProgress.Definition(next);
            Need(form is {Egg:false,Quest:true}&&form.Output==next&&
                target is {Egg:false,Max:>0}&&target.Start<=level&&
                PetProgress.Steps[quest].Level==level&&
                PetProgress.Steps[quest].Kind==form.Kind&&
                PetProgress.Steps[quest].Next==target.Kind);
            // Invented mathematical boundary values, never earned EXP.
            var input=new PetItem(1000,item,serial,Level:level,Exp:ReadFloor(level),Satiety:73)
                {ExpHundredths=17};
            Observe(quest,input,serial,input with{Item=next});
            Observe(quest,input with{Level=(byte)(level-1),Exp=ReadFloor(level-1)},serial,null);
            Observe(quest,input,serial+1,null);
            Observe(quest,input with{Serial=0},0,null);
            Observe(quest,input with{Slot=0},serial,null);
            Observe(quest,input with{Item=uint.MaxValue},serial,null);
        }
        var noEvolution=new PetItem(1000,63033,serial,Level:35,Exp:ReadFloor(35));
        Observe(2109,noEvolution,serial,null);
        Observe(2110,noEvolution,serial,null);
        Need(positive==5&&rejected==22&&writerRejected==5);
        Console.WriteLine("CSHARP_ORDINARY_PET_TASK_EVOLUTION_BOUNDARY_PASS forms=5 positive=5 rejected=22 writer_rejected=5 no_evolve=2 detached=1 read_only=1");
    }
    // Original detached read-only display rows, not a real pet inventory.
    // The PetItem values here are only synthetic numeric display arguments.
    // No Write, Use, Equip, Enchant, session, account or store is invoked.
    internal static void PetCoreDisplayPure()
    {
        static void Need(bool condition)
        {
            if(!condition)throw new InvalidOperationException("Original detached pet core display mismatch");
        }
        Need(Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Source);
        Need(PetProgress.Definition(63000) is {Egg:false}&&
            PetBeads.Rules.Value[10006118].Card==10006119&&
            PetArtifacts.Items.TryGetValue(2747170,out var artifactRule)&&artifactRule.Group==PetArtifacts.Color.Blue&&
            artifactRule.ExperienceRate==0);
        PetItem[] args=[
            new(0,63000,101),new(159,63000,102,EnchantCard:10006119),
            new(1000,63000,103,EnchantCard:10006119),
            new(162,2747170,701),new(1028,2747170,702),
            new(216,24,1),new(271,25,7)
        ];
        uint[] quantity=[101,102,103,1,1,1,7];
        int creature=0,artifact=0,food=0;
        ulong hash=14695981039346656037UL;
        void Digest(byte[] bytes){
            foreach(byte value in bytes)hash=unchecked((hash^value)*1099511628211UL);
        }
        for(int i=0;i<args.Length;i++)
        {
            var input=args[i];var before=input with{};
            byte[] row=PetInventory.Core(input);
            Need(input==before&&row.Length==153&&BitConverter.ToUInt16(row,0)==input.Slot&&
                BitConverter.ToUInt32(row,2)==input.Item&&BitConverter.ToUInt32(row,6)==quantity[i]);
            if(PetInventory.IsCreatureSlot(input.Slot)){
                Need(BitConverter.ToUInt32(row,14)==input.EnchantCard&&row[18]==input.EnchantStage&&
                    BitConverter.ToUInt32(row,22)==uint.MaxValue);
                creature++;
            }else{
                Need(BitConverter.ToUInt32(row,14)==0&&row[18]==0&&BitConverter.ToUInt32(row,22)==0);
                if(PetInventory.IsArtifactSlot(input.Slot)||PetArtifacts.Worn(input.Slot))artifact++;
                else if(PetInventory.IsFoodSlot(input.Slot))food++;
                else Need(false);
            }
            Digest(row);
        }
        // Source display order follows supplied rows and excludes worn slots.
        PetItem[] detachedDisplay=[args[6],args[2],args[3],args[0],args[4],args[5],args[1]];
        var prior=detachedDisplay.ToArray();
        var bag=PetInventory.Bag(detachedDisplay);
        PetItem[] expected=[args[6],args[3],args[0],args[5],args[1]];
        Need(detachedDisplay.SequenceEqual(prior)&&bag.Length==3+5*153&&bag[0]==7&&BitConverter.ToUInt16(bag,1)==5);
        for(int i=0;i<expected.Length;i++)Need(bag.AsSpan(3+i*153,153).SequenceEqual(PetInventory.Core(expected[i])));
        Digest(bag);
        var empty=PetInventory.Bag(Array.Empty<PetItem>());
        Need(empty.SequenceEqual(new byte[]{7,0,0}));
        Digest(empty);
        Need(creature==3&&artifact==2&&food==2);
        Console.WriteLine($"CSHARP_ORDINARY_PET_CORE_DISPLAY_PASS core=7 creature={creature} artifact={artifact} food={food} bag=2 visible=5 detached=1 read_only=1 digest={hash:x16}");
    }
    // Original read-only PetSupplyReady, not actual feeding/rename. Only
    // synthetic deadline metadata and a fixed mathematical clock are used.
    internal static void PetSupplyDeadlineBoundaryPure()
    {
        static void Need(bool condition)
        {
            if(!condition)throw new InvalidOperationException("Original detached pet supply deadline mismatch");
        }
        Need(Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Source);
        var ready=typeof(CharStore).GetMethod("PetSupplyReady",BindingFlags.Static|BindingFlags.NonPublic)!;
        const long now=10000;
        int cases=0,allowed=0,rejected=0;
        void Observe(uint sku,string json,bool expected)
        {
            var state=JsonNode.Parse(json)!.AsObject();
            string before=state.ToJsonString();
            bool actual=(bool)ready.Invoke(null,[state,sku,now])!;
            Need(actual==expected&&state.ToJsonString()==before);
            cases++;
            if(actual)allowed++;else rejected++;
        }
        foreach(uint sku in new uint[]{24,25})
        {
            uint other=sku==24?25u:24u;
            string Deadline(uint key,string value)=>"{\"pet_supply_until\":{\""+key+"\":"+value+"}}";
            Observe(sku,"{}",true);
            Observe(sku,"{\"pet_supply_until\":null}",true);
            Observe(sku,"{\"pet_supply_until\":{}}",true);
            Observe(sku,"{\"pet_supply_until\":[]}",false);
            Observe(sku,"{\"pet_supply_until\":\"invalid\"}",false);
            Observe(sku,"{\"pet_supply_until\":1}",false);
            Observe(sku,Deadline(sku,"null"),true);
            Observe(sku,Deadline(other,"10001"),true);
            Observe(sku,Deadline(other,"\"invalid\""),true);
            (string Raw,bool Expected)[] boundaries=[
                ("-9223372036854775808",true),("-1",true),("0",true),("9999",true),("10000",true),
                ("10001",false),("9223372036854775807",false),
                ("9223372036854775808",false),("-9223372036854775809",false),
                ("10000.0",false),("\"10000\"",false),("true",false),("[]",false),("{}",false)
            ];
            foreach(var (raw,expected) in boundaries)Observe(sku,Deadline(sku,raw),expected);
        }
        Need(cases==46&&allowed==22&&rejected==24);
        Console.WriteLine("CSHARP_ORDINARY_PET_SUPPLY_DEADLINE_PASS skus=2 cases=46 ready=22 rejected=24 detached=1 read_only=1");
    }
    // Ordinary companion display composition, detached from any real role,
    // owned inventory, skin entitlement, growth, wear or persistence.
    internal static void PetWornDetailsDisplayPure()
    {
        static void Need(bool condition)
        {
            if(!condition)throw new InvalidOperationException("Original detached pet worn/details display mismatch");
        }
        Need(Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Source);
        Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
        var encoding=Encoding.GetEncoding(54936);
        Need(PetProgress.Definition(63000) is {Egg:false}&&
            PetArtifacts.Items[2747155].Group==PetArtifacts.Color.Red&&
            PetArtifacts.Items[2747170].Group==PetArtifacts.Color.Blue&&
            PetArtifacts.Items[2747185].Group==PetArtifacts.Color.Green);
        var main=new PetItem(1000,63000,101,Name:"小龙",Level:3,Exp:33,Satiety:77,EnchantCard:10006119);
        var bagPet=new PetItem(159,63000,102,Level:1,Exp:0,Satiety:100);
        var red=new PetItem(1027,2747155,701);
        var blue=new PetItem(1028,2747170,702);
        var green=new PetItem(1029,2747185,703);
        var bagArtifact=new PetItem(162,2747170,704);
        var food=new PetItem(216,24,7);
        (PetItem[] Input,PetItem[] Detail,PetItem[] Worn)[] cases=[
            ([],[],[]),
            ([main],[main],[main]),
            ([food,green,bagPet,blue,main,red,bagArtifact],[bagPet,main],[main,red,blue,green]),
            ([bagPet],[bagPet],[])
        ];
        ulong hash=14695981039346656037UL;
        void Digest(byte[] bytes){foreach(byte value in bytes)hash=unchecked((hash^value)*1099511628211UL);}
        int totalDetails=0,totalWorn=0,emptyMain=0;
        foreach(var (input,detail,worn) in cases)
        {
            var prior=input.ToArray();
            var detailBytes=PetInventory.Details(input);
            using(var stream=new MemoryStream(detailBytes,writable:false))
            using(var reader=new BinaryReader(stream)){
                Need(reader.ReadByte()==detail.Length);
                foreach(var p in detail){
                    Need(reader.ReadUInt32()==p.Serial&&reader.ReadByte()==p.Satiety&&reader.ReadByte()==0&&
                        reader.ReadUInt32()==p.Exp&&reader.ReadByte()==p.Level);
                    byte[] name=encoding.GetBytes(p.Name);
                    Need(reader.ReadInt32()==name.Length&&reader.ReadBytes(name.Length).SequenceEqual(name)&&reader.ReadByte()==0);
                }
                Need(stream.Position==stream.Length);
            }
            totalDetails+=detail.Length;
            Digest(detailBytes);
            // Only the already ordinary unextended companion presentation.
            var wornBytes=PetInventory.Worn(input,false);
            int rows=worn.Length==0?1:worn.Length;
            Need(wornBytes.Length==3+rows*153&&wornBytes[0]==3&&BitConverter.ToUInt16(wornBytes,1)==rows);
            if(worn.Length==0){
                var empty=new byte[153];
                BitConverter.GetBytes((ushort)26).CopyTo(empty,0);
                BitConverter.GetBytes(uint.MaxValue).CopyTo(empty,2);
                Need(wornBytes.AsSpan(3).SequenceEqual(empty));
                emptyMain++;
            }else{
                for(int i=0;i<worn.Length;i++){
                    var p=worn[i];int target=i==0?26:p.Slot-1000;
                    Need(wornBytes.AsSpan(3+i*153,153).SequenceEqual(PetInventory.Core(p,target)));
                }
            }
            Need(input.SequenceEqual(prior));
            totalWorn+=rows;
            Digest(wornBytes);
        }
        Need(totalDetails==4&&totalWorn==7&&emptyMain==2);
        Console.WriteLine($"CSHARP_ORDINARY_PET_WORN_DETAILS_PASS cases=4 details={totalDetails} worn={totalWorn} empty_main={emptyMain} ordinary_skin=0 detached=1 read_only=1 digest={hash:x16}");
    }
    internal static async Task Run(string output,bool evolutionPrior=false,bool evolutionNativeReceipt=false,bool evolution63006=false,bool evolution63006Native=false,string? evolutionBatch=null,bool evolutionBatchNative=false,bool avatarFallback=false)
    {
        string phase="metadata";
        try{
        _=Metadata();
        if(avatarFallback&&(!evolutionPrior||!evolutionNativeReceipt||evolution63006||evolutionBatch!=null||evolutionBatchNative))throw new InvalidOperationException("Original ordinary avatar fallback mode required");
        if((evolution63006&&(!evolutionPrior||evolutionNativeReceipt!=evolution63006Native))||
           (evolution63006Native&&!evolution63006))throw new InvalidOperationException("Original ordinary boundary mode required");
        // Three new independently fixed source-only cases. A test selector
        // cannot choose any other form, XP, threshold, native receipt or task.
        (uint Egg,uint Adult,uint Next,uint PriorExp,byte PriorLevel,byte TargetStart) batchShape=evolutionBatch switch{
            "63018"=>(63018,63019,63020,314,19,20),
            "63031"=>(63031,63032,63033,314,19,20),
            "63028"=>(63028,63027,63029,387,21,22),
            null=>default,
            _=>throw new InvalidOperationException("Unknown original automatic source test case")
        };
        bool batch=evolutionBatch!=null;
        if((batch&&(!evolutionPrior||evolutionNativeReceipt!=evolutionBatchNative||evolution63006||evolution63006Native))||
           (evolutionBatchNative&&!batch))
            throw new InvalidOperationException("Original automatic source batch mode required");
        uint adultItem=batch?batchShape.Adult:evolutionPrior?(evolution63006?63000u:63036u):63008u;
        uint nextItem=batch?batchShape.Next:evolution63006?63001u:63037u;
        uint priorExp=batch?batchShape.PriorExp:evolution63006?314u:70u;
        uint crossedExp=priorExp+1;
        byte priorLevel=batch?batchShape.PriorLevel:evolution63006?(byte)19:(byte)9;
        byte crossedLevel=(byte)(priorLevel+1);
        byte nextStart=batch?batchShape.TargetStart:evolution63006?(byte)20:(byte)1;
        if(Environment.GetEnvironmentVariable("ORDINARY_PET_GROWTH_ADULT") is {} requested&&
           (evolutionPrior||!uint.TryParse(requested,out adultItem)||!AllowedForms.Any(v=>v.Adult==adultItem)))
            throw new InvalidOperationException("Exact original ordinary form required");
        uint eggItem=batch?batchShape.Egg:evolutionPrior?(evolution63006?63006u:63035u):AllowedForms.Single(v=>v.Adult==adultItem).Egg;
        var artifactMode=Environment.GetEnvironmentVariable("ORDINARY_PET_GROWTH_ZERO_ARTIFACT");
        bool zeroArtifact=artifactMode=="2747170";
        if(artifactMode!=null&&(evolutionPrior||!zeroArtifact||adultItem!=63040||eggItem!=63039))
            throw new InvalidOperationException("Exact separately verified ordinary pet and artifact pair required");
        const uint artifactTemplate=2747170,artifactSerial=713;
        var artifactBeforeWear=new PetItem(162,artifactTemplate,artifactSerial);
        var artifactAfterWear=artifactBeforeWear with{Slot=1027};
        if(zeroArtifact&&(!PetArtifacts.Items.TryGetValue(artifactTemplate,out var originalRule)||
           originalRule.Group!=PetArtifacts.Color.Blue||originalRule.OwnerLevel!=10||originalRule.PetLevel!=0||
           originalRule.Fame!=21||originalRule.ExperienceRate!=0||originalRule.First!=0||originalRule.Second!=0||
           FestivalSupplies.EventOf(artifactTemplate)!=0||CharStore.VoucherDays(artifactTemplate)!=0))
            throw new InvalidOperationException("Original zero-rate ordinary artifact rule required");
        phase="environment";
        System.Text.Encoding.RegisterProvider(System.Text.CodePagesEncodingProvider.Instance);
        var source=Environment.GetEnvironmentVariable("SOURCE_COMMIT")!;
        var rust=Environment.GetEnvironmentVariable("RUST_COMMIT")!;
        if(source!=Source||!Regex.IsMatch(rust,"^[a-f0-9]{40}$"))throw new InvalidOperationException("Pinned commits required");
        var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")!;
        var options=new MySqlConnectionStringBuilder(connection);
        var dbUser=Environment.GetEnvironmentVariable("CN100_DB_USER")!;
        var owner=Environment.GetEnvironmentVariable("ORDINARY_PET_GROWTH_TEST_OWNER")!;
        if(!Regex.IsMatch(dbUser,"^audit_[a-f0-9]{12}$")||!Regex.IsMatch(owner,"^pgr_[a-f0-9]{12}$")||
           options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=dbUser||
           !Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$"))throw new InvalidOperationException("Dedicated source DB");
        var dir=Path.GetDirectoryName(Path.GetFullPath(output))!;Directory.CreateDirectory(dir);
        phase="source-database-initialize";
        var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
        var log=new FileLog(Path.Combine(dir,"pet-growth-source-log"));
        var store=new CharStore(cfg,log,Path.Combine(dir,"pet-growth-source-world"));
        if(store.Counts()!=(0,0)||!store.CreateAccount(owner,FixtureCredentials.LoginSecret))throw new InvalidOperationException("Fresh isolated source owner");
        phase="source-existing-owner-and-egg";
        var role=store.CreateCharacter(owner,"普通参战",0,0,0)!;
        role=store.SetLevel(owner,role.Id,17)!;
        var state=JsonNode.Parse(role.StateJson)!.AsObject();
        state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();
        state["gold"]=10000;
        const uint serial=7101;
        // An already-owned ordinary egg in the isolated role; no EXP seeded.
        var existingEgg=PetProgress.New(0,eggItem,serial);
        var initialHeld=existingEgg;
        if(evolutionPrior){
            phase="evolution-prior";
            // Source-controlled synthetic retained history, NOT naturally
            // acquired or paid EXP. Only detached original source values
            // exist in this loop; no DB/session/role mutation occurs here.
            var hatched=PetProgress.Hatch(existingEgg);
            if(hatched is not{Slot:0,Level:1,Exp:0,Serial:serial,Satiety:100}||hatched.Item!=adultItem||
               PetProgress.Definition(eggItem) is not{Egg:true,Start:1,Max:50} eggForm||eggForm.Output!=adultItem||
               PetProgress.Definition(adultItem) is not{Egg:false,Quest:false,Max:50} adultForm||
               adultForm.At!=crossedLevel||adultForm.Output!=nextItem||
               PetProgress.Definition(nextItem) is not{Egg:false,Quest:true,Max:50} targetForm||targetForm.Start!=nextStart||
               ModCatalog.Data.Pets.ContainsKey(eggItem)||ModCatalog.Data.Pets.ContainsKey(adultItem)||
               FestivalSupplies.EventOf(eggItem)!=0||FestivalSupplies.EventOf(adultItem)!=0||
               CharStore.VoucherDays(eggItem)!=0||CharStore.VoucherDays(adultItem)!=0||
               ((evolution63006||batch)&&(ModCatalog.Data.Pets.ContainsKey(nextItem)||FestivalSupplies.EventOf(nextItem)!=0||
                   CharStore.VoucherDays(nextItem)!=0)))
                throw new InvalidOperationException("Original controlled prior form mismatch");
            var detachedPet=hatched with{Slot=1000};
            string detached=PetInventory.Write("{}",[detachedPet]);
            var priorRow=new CharRow(0,"",0,"",1,0,detached);
            for(uint xp=1;xp<=priorExp;xp++){
                var before=detached;
                var prior=priorRow with{StateJson=before};
                detached=PetProgress.Grow(prior,before,serial,1);
                var observed=PetInventory.Read(prior with{StateJson=detached}).Single();
                if(prior.StateJson!=before||observed.Item!=adultItem||observed.Exp!=xp||
                   observed!=(detachedPet with{Exp=xp,Level=observed.Level}))
                    throw new InvalidOperationException("Original controlled prior pure observation mismatch");
            }
            var retained=PetInventory.Read(priorRow with{StateJson=detached}).Single();
            if(retained is not{Serial:serial,Satiety:100}||retained.Item!=adultItem||retained.Level!=priorLevel||retained.Exp!=priorExp)
                throw new InvalidOperationException("Original controlled prior threshold mismatch");
            // Initial isolated fixture holds the original adult in the bag,
            // never preselects or wears it. Current test starts afterwards.
            initialHeld=retained with{Slot=0};
            phase="evolution-initial";
        }
        // Exact already-verified low artifact fixture from #211; no claim of
        // natural acquisition. Never seed the worn slot or any pet experience.
        state["pet_inventory"]=JsonSerializer.SerializeToNode(zeroArtifact?
            new[]{initialHeld,artifactBeforeWear}:new[]{initialHeld});
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
        role=(CharRow)commit.Invoke(store,[store.FindCharacter(role.Id)!,state.ToJsonString()])!;
        if(role==null)throw new InvalidOperationException("Source existing egg fixture rejected");
        using var sql=new MySqlConnection(connection);sql.Open();
        string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
        void Sql(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
        string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}
        object[] Docs(){using var q=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql);using var r=q.ExecuteReader();var rows=new List<object>();while(r.Read())rows.Add(new{Key=r.GetString(0),Revision=r.GetInt64(1),Payload=JsonNode.Parse(r.GetString(2))});return rows.ToArray();}
        object Snapshot()=>new{
            Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value").Select(s=>JsonNode.Parse(s)).ToArray(),
            Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value").Select(s=>JsonNode.Parse(s)).ToArray(),
            Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),
            Globals=JsonNode.Parse(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1")),
            Documents=Docs()
        };
        CharRow Physical()=>JsonSerializer.Deserialize<CharRow>(Scalar($"SELECT snapshot_json FROM cn100_characters WHERE character_id={role.Id}"))!;
        PetItem Owned()=>PetInventory.Read(Physical()).Single(p=>p.Serial==serial);
        PetItem? Artifact()=>zeroArtifact?PetInventory.Read(Physical()).Single(p=>p.Serial==artifactSerial):null;
        void RequireExactPetPair(){
            var current=Physical();
            var raw=JsonNode.Parse(current.StateJson)?["pet_inventory"];
            if(current.Id!=role.Id||current.AccountId!=owner||raw is not JsonArray{Count:2}||
               !PetInventory.Read(current).Select(p=>p.Serial).Order().SequenceEqual(new[]{serial,artifactSerial}.Order()))
                throw new InvalidOperationException("Original existing pet pair not retained");
        }
        void RequireExactEvolutionPet(){
            var current=Physical();
            var pets=PetInventory.Read(current);
            if(current.AccountId!=owner||current.Id!=role.Id||pets.Count!=1||pets[0].Serial!=serial||
               (pets[0].Item!=adultItem&&pets[0].Item!=nextItem)||pets[0].Satiety==0)
                throw new InvalidOperationException("Original single controlled pet custody mismatch");
        }
        if(evolutionPrior){
            RequireExactEvolutionPet();
            if(Owned()!=initialHeld)throw new InvalidOperationException("Original controlled bag hold mismatch");
        }
        if(zeroArtifact){
            RequireExactPetPair();
            if(Artifact()!=artifactBeforeWear)throw new InvalidOperationException("Exact isolated preheld artifact");
        }
        CharRow? otherRole=null;
        string? otherOwner=null,otherPhysical=null,otherAccount=null;
        string OtherAccount(){
            using var q=new MySqlCommand("SELECT snapshot_json FROM cn100_accounts WHERE account_id=@owner",sql);
            q.Parameters.AddWithValue("@owner",otherOwner);
            return Convert.ToString(q.ExecuteScalar())!;
        }
        void RequireOtherUnchanged(){
            if(otherRole!=null&&(Scalar($"SELECT snapshot_json FROM cn100_characters WHERE character_id={otherRole.Id}")!=otherPhysical||
               OtherAccount()!=otherAccount))throw new InvalidOperationException("Independent original owner physical state changed");
        }
        if(evolutionNativeReceipt){
            phase="evolution-other-owner";
            otherOwner=Environment.GetEnvironmentVariable("ORDINARY_PET_EVOLUTION_OTHER_OWNER");
            string? otherSecret=Environment.GetEnvironmentVariable("ORDINARY_PET_EVOLUTION_OTHER_SECRET");
            if(!evolutionPrior||otherOwner==null||otherOwner==owner||
               !Regex.IsMatch(otherOwner,"^pgr_[a-f0-9]{12}$")||string.IsNullOrEmpty(otherSecret)||
               !store.CreateAccount(otherOwner,otherSecret))throw new InvalidOperationException("Independent synthetic owner creation failed");
            otherRole=store.CreateCharacter(otherOwner,"独立同行",0,0,0);
            if(otherRole==null||otherRole.AccountId!=otherOwner||otherRole.Id==role.Id)
                throw new InvalidOperationException("Independent synthetic role creation failed");
            otherPhysical=Scalar($"SELECT snapshot_json FROM cn100_characters WHERE character_id={otherRole.Id}");
            otherAccount=OtherAccount();
            RequireOtherUnchanged();
        }
        var initial=Snapshot();
        var game=new GameServer(cfg,store,log,new AuthPending());
        using var stream=new MemoryStream();
        var session=new GameSession{Authed=true,Account=owner,Roster=store.ListCharacters(owner),Phase="CharacterList",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
        var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
        var steps=new List<object>();
        // Private, actual source-side wear proof for the single 63006 native
        // case. All values are observed from this test owner's physical row.
        // CombatWear draws independently for each of six entered rooms.
        Dictionary<int,(int Actor,uint Item,int Max,int Current)> WearObservation(CharRow current){
            var result=new Dictionary<int,(int Actor,uint Item,int Max,int Current)>();
            var durability=CharStore.GetDurability(current);
            foreach(var e in CharStore.EquipmentForClient(current).Where(e=>
                (e.EquipSlot is 11 or 25 or >=12 and <=16)&&GiftCatalog.AvatarSlot(e.ItemId)<0)){
                int max=RepairCatalog.MaxDurability((int)e.ItemId);
                int observed=max<=0?0:durability.TryGetValue(65536+e.EquipSlot,out int value)?Math.Clamp(value,0,max):max;
                if(!result.TryAdd(e.EquipSlot,(CharStore.ActorSlotForEquipSlot(e.EquipSlot),e.ItemId,Math.Max(0,max),observed)))
                    throw new InvalidOperationException("Original current worn slot not unique");
            }
            return result;
        }
        Dictionary<int,(int Actor,uint Item,int Max,int Current)>? wearBefore=null;
        bool avatarReadyPending=false;
        async Task<byte[][]> Step(string name,ushort op,byte[] body){
            phase=name+"-before";
            if(evolutionPrior)RequireExactEvolutionPet();
            if(evolutionNativeReceipt)RequireOtherUnchanged();
            if(zeroArtifact)RequireExactPetPair();
            var before=Owned();var artBefore=Artifact();int fatigue=CharStore.GetFatigue(Physical());
            if((evolution63006Native||evolutionBatchNative)&&name=="entry-1")wearBefore=WearObservation(Physical());
            stream.SetLength(0);stream.Position=0;
            phase=name+"-dispatch";
            await(Task)dispatch.Invoke(game,[stream,session,"ordinary-pet-growth-source",op,body])!;
            if(avatarReadyPending&&name=="town-ready")
                await(Task)typeof(GameServer).GetMethod("CompleteInitialTownAppearanceAsync",Private)!.Invoke(game,[stream,session,op,body])!;
            using var capture=new MemoryStream(stream.ToArray(),writable:false);
            var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));
            phase=name+"-verify";
            if(evolutionPrior)RequireExactEvolutionPet();
            if(evolutionNativeReceipt)RequireOtherUnchanged();
            if(zeroArtifact)RequireExactPetPair();
            var after=Owned();var artAfter=Artifact();int remaining=CharStore.GetFatigue(Physical());
            if(zeroArtifact){
                if(name=="existing-zero-artifact-wear"){
                    if(artBefore!=artifactBeforeWear||artAfter!=artifactAfterWear||before!=after)
                        throw new InvalidOperationException("Original artifact wear did not conserve instances");
                }else if(artBefore!=artAfter)
                    throw new InvalidOperationException("Unrelated ordinary step changed original artifact");
                steps.Add(new{Name=name,Opcode=op,Body=body,Frames=frames,Before=before,After=after,FatigueBefore=fatigue,FatigueAfter=remaining,ArtifactBefore=artBefore,ArtifactAfter=artAfter});
            }else if((evolution63006Native||evolutionBatchNative)&&name=="settle-1"){
                phase="evolution-worn-physical";
                var current=Physical();
                var wear=WearObservation(current);
                var beforeWear=wearBefore??throw new InvalidOperationException("Original own worn observation missing");
                if(beforeWear.Count!=wear.Count||wear.Count==0)
                    throw new InvalidOperationException("Original own worn observation missing");
                int growth=frames.FindIndex(f=>f.Length>=3&&f[0]==0&&BitConverter.ToUInt16(f,1)==102);
                var projected=Packets.WornSnapshot13(current);
                if(growth<0||growth+3>=frames.Count||!frames[growth+3].AsSpan(16).SequenceEqual(projected)||
                   projected.Length<3||projected[0]!=3||projected.Length!=3+153*BitConverter.ToUInt16(projected,1))
                    throw new InvalidOperationException("Original actual worn notification is not own physical projection");
                var evidence=new List<object>();
                foreach(var (part,v) in wear){
                    if(!beforeWear.TryGetValue(part,out var prior)||prior.Actor!=v.Actor||prior.Item!=v.Item||prior.Max!=v.Max||
                       v.Current>prior.Current||prior.Current-v.Current>6)
                        throw new InvalidOperationException("Original own equipped wear bound mismatch");
                    int matching=0;
                    for(int pos=3;pos<projected.Length;pos+=153){
                        if(BitConverter.ToUInt16(projected,pos)!=v.Actor)continue;
                        matching++;
                        if(BitConverter.ToUInt32(projected,pos+2)!=v.Item||BitConverter.ToUInt16(projected,pos+11)!=v.Current)
                            throw new InvalidOperationException("Original own worn durability mismatch");
                    }
                    if(matching!=1)throw new InvalidOperationException("Original own worn row not unique");
                    evidence.Add(new{Part=part,Slot=v.Actor,Item=v.Item,Max=v.Max,Before=prior.Current,After=v.Current});
                }
                steps.Add(new{Name=name,Opcode=op,Body=body,Frames=frames,Before=before,After=after,FatigueBefore=fatigue,FatigueAfter=remaining,WornDurability=evidence});
                Console.WriteLine("CSHARP_ORDINARY_PET_EVOLUTION_WORN_PHYSICAL_PASS own_projection=1 current_durability=1 wear_bound=1");
                phase="evolution-weapon-physical";
                // Original SendPetsAsync fourth inventory refresh: current
                // own equipped weapon projection, using original source
                // durability and seal helpers. No extra payload is exported.
                var weapon=CharStore.GetEquipment(current).FirstOrDefault(e=>e.EquipSlot==11);
                var projectedWeapon=Packets.WornUpdate14(12,11,weapon.ItemId,
                    CharStore.GetUnsealed(current),CharStore.GetDurability(current));
                if(growth+4>=frames.Count||frames[growth+4].Length<16||
                   frames[growth+4][0]!=0||BitConverter.ToUInt16(frames[growth+4],1)!=14||
                   !frames[growth+4].AsSpan(16).SequenceEqual(projectedWeapon))
                    throw new InvalidOperationException("Original actual weapon notification is not own physical projection");
                Console.WriteLine("CSHARP_ORDINARY_PET_EVOLUTION_WEAPON_PHYSICAL_PASS own_projection=1");
            }else if(avatarFallback&&name.StartsWith("avatar-fallback-",StringComparison.Ordinal))
                steps.Add(new{Name=name,Opcode=op,Body=body,Frames=Array.Empty<byte[]>(),Before=before,After=after,FatigueBefore=fatigue,FatigueAfter=remaining});
            else steps.Add(new{Name=name,Opcode=op,Body=body,Frames=frames,Before=before,After=after,FatigueBefore=fatigue,FatigueAfter=remaining});
            return frames.ToArray();
        }
        byte[] Select()=>BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(r=>r.Id==role.Id)));
        // These are the exact already-tested ordinary acquisition operations,
        // not injected runtime fields: actual source C44 hatch, C19 wear.
        byte[] Use(ushort slot,uint id,uint code)=>[..BitConverter.GetBytes(slot),7,..BitConverter.GetBytes(id),..BitConverter.GetBytes(code),..new byte[4]];
        byte[] Move(byte from,ushort slot,uint first,byte to,ushort target,uint second=0,uint count=1)=>[from,..BitConverter.GetBytes(slot),..BitConverter.GetBytes(first),..BitConverter.GetBytes(count),to,..BitConverter.GetBytes(target),..BitConverter.GetBytes(second),..new byte[10]];
        await Step("select",4,Select());
        await Step("town",1715,[]);
        if(!evolutionPrior){
            await Step("existing-egg-hatch",44,Use(0,serial,eggItem));
            if(Owned().Item!=adultItem||Owned() is not{Slot:0,Level:1,Exp:0,Serial:serial})throw new InvalidOperationException("Source legal hatch did not preserve the original serial");
        }else if(Owned()!=initialHeld||session.Selected is not{} selected||selected.Id!=role.Id||selected.AccountId!=owner)
            throw new InvalidOperationException("Original selected controlled bag pet mismatch");
        await Step("existing-pet-wear",19,Move(7,0,adultItem,3,26));
        if(evolutionPrior){
            if(Owned()!=(initialHeld with{Slot=1000})||session.Selected?.Id!=role.Id||CharStore.GetFatigue(Physical())<1||
               PetArtifacts.Active(Physical(),PetInventory.Read(Physical())).Any())
                throw new InvalidOperationException("Original controlled primary pet wear or paid entry precondition mismatch");
        }else if(Owned().Item!=adultItem||Owned() is not{Slot:1000,Level:1,Exp:0,Serial:serial})throw new InvalidOperationException("Source legal primary pet wear failed");
        // Reuse #86's real ordinary town movement, without setting phase or position.
        await Step("street-1",36,[38,0,0,0,1,194,1,234,0,5]);
        await Step("gate",35,[194,1,74,1,2,0,0]);
        await Step("street-2",36,[38,0,0,0,2,44,1,250,0,5]);
        if(session.Phase!="Town"||session.Town!=38||session.Area!=2)throw new InvalidOperationException("Source ordinary entry location not reached");
        if(zeroArtifact){
            var current=Physical();
            if(current.AccountId!=owner||current.Id!=role.Id||Owned() is not{Slot:1000,Level:1,Exp:0,Serial:serial}||
               PetProgress.Definition(Owned().Item) is not{Egg:false,Start:1,Max:>0,Kind:not(178 or 377)}||
               !PetArtifacts.Items[artifactTemplate].Allows(current,Owned())||Artifact()!=artifactBeforeWear)
                throw new InvalidOperationException("Existing current owned adult and source artifact eligibility");
            // Same explicit Blue ordinary artifact movement as #211, via real dispatcher.
            await Step("existing-zero-artifact-wear",19,Move(7,162,artifactTemplate,3,27));
            current=Physical();
            var originalActive=PetArtifacts.Active(current,PetInventory.Read(current)).ToArray();
            if(originalActive.Length!=1||originalActive[0]!=PetArtifacts.Items[artifactTemplate]||
               originalActive.Sum(v=>v.ExperienceRate)!=0||Artifact()!=artifactAfterWear||
               PetInventory.Read(current)[0].Serial!=serial)
                throw new InvalidOperationException("Actual zero-rate artifact not active or main pet save guard changed");
        }
        const string fault="ordinary_pet_growth_write_fault";
        if(!evolutionPrior)Sql("CREATE TABLE ordinary_pet_growth_attempts(marker INT NOT NULL) ENGINE=MyISAM");
        int killed=0,paid=0;
        void EnableFault(){
            // Only fail the actual pet update, never the later character EXP save.
            Sql($"CREATE TRIGGER {fault} BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={role.Id} AND JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(NEW.snapshot_json,'$.StateJson')),'$.pet_inventory[0].Exp') <> JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(OLD.snapshot_json,'$.StateJson')),'$.pet_inventory[0].Exp') THEN INSERT INTO ordinary_pet_growth_attempts VALUES(1); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated pet growth save failure'; END IF; END");
        }
        try{
            for(int visit=1;visit<=(evolutionPrior?1:3);visit++){
                var old=Owned();
                if(evolutionPrior&&old!=(initialHeld with{Slot=1000}))throw new InvalidOperationException("Original controlled pre-entry pet mismatch");
                int fatigue=CharStore.GetFatigue(Physical());
                await Step($"entry-{visit}",16,[3,0,0,0,0]);
                if(session.Phase!="DungeonSelect"||session.EntryPetSerial!=serial||session.PetFatiguePaid!=1||CharStore.GetFatigue(Physical())!=fatigue-1)
                    throw new InvalidOperationException("Source ordinary real paid entry ledger mismatch");
                paid++;
                await Step("load",37,[]);
                // Existing #100 source ordinary real room/actor sequence:
                // actual handler guards choose valid loaded adjacent rooms and live actors.
                foreach(int index in new[]{0,1,3,4,2,4,5}){
                    uint map=Packets.DungeonRooms(3)[index];
                    if(session.MapId!=map){
                        Packets.TryOrdinaryRoomCoordinates(3,index,map,out var x,out var y);
                        await Step("move",45,[x,y]);await Step("load",37,[]);
                        if(session.MapId!=map||session.Phase!="Dungeon")throw new InvalidOperationException("Source ordinary room path rejected");
                    }
                    foreach(var actor in Packets.BaseRoomMonsters(map)){
                        if(session.KilledByMap.TryGetValue(map,out var dead)&&dead.Contains(actor.Item1))continue;
                        await Step("kill",39,BitConverter.GetBytes((uint)actor.Item1));killed++;
                    }
                }
                if(!session.SettlementStarted||session.SettlementPublished||Owned()!=old||session.EntryPetSerial!=serial||session.PetFatiguePaid!=1)
                    throw new InvalidOperationException("Source natural boss completion/unchanged pre-clear pet required");
                if(!evolutionPrior&&visit==1)EnableFault();
                byte[][] frames;
                try{frames=await Step($"settle-{visit}",46,[]);}finally{if(!evolutionPrior&&visit==1)Sql($"DROP TRIGGER {fault}");}
                uint xp=evolutionPrior?crossedExp:visit==1?0u:(uint)visit-1;
                byte level=evolutionPrior?crossedLevel:visit==3?(byte)2:(byte)1;
                var expected=old with{Item=evolutionPrior?nextItem:old.Item,Exp=xp,Level=level};
                if(Owned()!=expected||!session.SettlementPublished||
                   frames.Count(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==102)!=(!evolutionPrior&&visit==1?0:1))
                    throw new InvalidOperationException("Source earned growth, failure or original fields mismatch");
                if(evolutionPrior){
                    phase="evolution-refresh";
                    // Source SendPetGrowthAsync -> SendPetsAsync -> current
                    // dungeon scene/actor -> available quest; the original
                    // PublishClearProgressAsync then sends active quest state.
                    // Observe only the fixed consecutive notification kinds.
                    ushort[] sequence=[102,105,13,13,14,2,2,21,561];
                    int first=Array.FindIndex(frames,f=>f.Length>=3&&f[0]==0&&BitConverter.ToUInt16(f,1)==102);
                    if(first<0||first+sequence.Length>frames.Length||
                       !sequence.Select((op,index)=>frames[first+index].Length>=3&&
                           frames[first+index][0]==0&&BitConverter.ToUInt16(frames[first+index],1)==op).All(v=>v))
                        throw new InvalidOperationException("Original automatic evolution refresh order mismatch");
                }
                var repeatedBefore=evolutionPrior?JsonSerializer.SerializeToNode(Snapshot()):null;
                var repeatedFrames=await Step("settle-repeat",46,[]);
                if(Owned()!=expected||(evolutionPrior&&!JsonNode.DeepEquals(repeatedBefore,JsonSerializer.SerializeToNode(Snapshot()))))
                    throw new InvalidOperationException("Source repeated settlement grew pet or changed physical state");
                if(evolutionPrior){
                    phase="evolution-repeat-refresh";
                    if(repeatedFrames.Any(f=>f.Length>=3&&f[0]==0&&BitConverter.ToUInt16(f,1)==102))
                        throw new InvalidOperationException("Repeated settlement re-published original pet growth");
                }
                var exitFrames=await Step("exit",42,[]);
                if(session.Phase!="Town"||Owned()!=expected)throw new InvalidOperationException("Source ordinary natural exit rejected");
                if(avatarFallback){
                    phase="avatar-fallback-precondition";
                    if(!session.NeedTownAvatarResend||!session.TownAvatarRefreshPending||
                       session.Selected==null||session.Selected.Id!=role.Id||session.Selected.AccountId!=owner||
                       session.AcceptedQuests.Contains(29999)||CharStore.GetAcceptedQuests(Physical()).Contains(29999)||
                       CharStore.GetCompletedQuests(Physical()).Contains(29999))
                        throw new InvalidOperationException("Original ordinary fallback precondition");
                    bool Notice(byte[] f,byte mode)=>f.Length>16&&f[0]==0&&BitConverter.ToUInt16(f,1)==2&&f[16]==mode;
                    bool Reply(byte[] f)=>f.Length>=16&&f[0]==1&&BitConverter.ToUInt16(f,1)==31&&f.AsSpan(16).SequenceEqual(Packets.Fail(20));
                    var priorDetail=exitFrames.Single(f=>Notice(f,1));
                    var physicalBefore=JsonSerializer.SerializeToNode(Snapshot());
                    var first=await Step("avatar-fallback-first",31,NativeQuestAcceptProofOracle.KnownAbsentRequest());
                    phase="avatar-fallback-first-verify";
                    if(first.Length!=2||!Notice(first[0],1)||!Reply(first[1])||
                       !first[0].AsSpan(16).SequenceEqual(priorDetail.AsSpan(16))||
                       session.NeedTownAvatarResend||!session.TownAvatarRefreshPending||
                       !JsonNode.DeepEquals(physicalBefore,JsonSerializer.SerializeToNode(Snapshot())))
                        throw new InvalidOperationException("Original ordinary one-shot detail or physical state mismatch");
                    var repeat=await Step("avatar-fallback-repeat",31,NativeQuestAcceptProofOracle.KnownAbsentRequest());
                    phase="avatar-fallback-repeat-verify";
                    if(repeat.Length!=1||!Reply(repeat[0])||session.NeedTownAvatarResend||!session.TownAvatarRefreshPending||
                       !JsonNode.DeepEquals(physicalBefore,JsonSerializer.SerializeToNode(Snapshot())))
                        throw new InvalidOperationException("Original ordinary repeat changed physical state");
                    avatarReadyPending=true;
                    var ready=await Step("town-ready",1715,[]);
                    avatarReadyPending=false;
                    phase="avatar-fallback-ready-verify";
                    if(ready.Count(f=>Notice(f,0))!=1||ready.Count(f=>Notice(f,1))!=1||
                       session.NeedTownAvatarResend||session.TownAvatarRefreshPending||
                       !JsonNode.DeepEquals(physicalBefore,JsonSerializer.SerializeToNode(Snapshot())))
                        throw new InvalidOperationException("Original ordinary independent readiness mismatch");
                    Console.WriteLine("CSHARP_C31_AVATAR_FALLBACK_PASS exit=1 first-detail=1 repeat-detail=0 rejected=2 zero-write=2 later-ready=1 no-task-change=true");
                }else await Step("town-ready",1715,[]);
            }
            if(!evolutionPrior&&long.Parse(Scalar("SELECT COUNT(*) FROM ordinary_pet_growth_attempts"))!=1)throw new InvalidOperationException("Source actual pet-only rollback not attempted exactly once");
            await Step("roster",7,[]);await Step("reselect",4,Select());await Step("town-ready",1715,[]);
            if(evolutionPrior){
                RequireExactEvolutionPet();
                if(Owned()!=(initialHeld with{Slot=1000,Item=nextItem,Level=crossedLevel,Exp=crossedExp})||paid!=1||killed!=32)
                    throw new InvalidOperationException("Source actual controlled-prior evolution proof incomplete");
            }else if(Owned().Item!=adultItem||Owned() is not{Slot:1000,Serial:serial,Exp:2,Level:2}||paid!=3||killed!=96)
                throw new InvalidOperationException("Source actual natural re-entry/reload growth proof incomplete");
        }finally{
            if(!evolutionPrior){
                Sql($"DROP TRIGGER IF EXISTS {fault}");
                Sql("DROP TABLE IF EXISTS ordinary_pet_growth_attempts");
            }
        }
        if(evolutionPrior){
            if(evolutionNativeReceipt){
                phase="evolution-private-receipt";
                RequireOtherUnchanged();
                // Same private runner-only fixture format as the previously
                // verified native ordinary growth test. Never upload it.
                using var finalEvolution=JsonDocument.Parse(JsonSerializer.Serialize(Snapshot()));
                if(evolutionBatchNative)
                    File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{
                        SourceCommit=source,RustCommit=rust,Initial=initial,Steps=steps,Final=finalEvolution.RootElement,
                        Serial=serial,Paid=paid,Kills=killed,Metadata=Metadata(),Adult=adultItem,Egg=eggItem,
                        ControlledEvolutionPrior=true,ControlledEvolutionBatch=eggItem,OtherOwner=otherOwner,OtherRole=otherRole!.Id}));
                else if(avatarFallback)
                    File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{
                        SourceCommit=source,RustCommit=rust,Initial=initial,Steps=steps,Final=finalEvolution.RootElement,
                        Serial=serial,Paid=paid,Kills=killed,Metadata=Metadata(),Adult=adultItem,Egg=eggItem,
                        ControlledEvolutionPrior=true,AvatarFallback=true,OtherOwner=otherOwner,OtherRole=otherRole!.Id}));
                else if(evolution63006Native)
                    File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{
                        SourceCommit=source,RustCommit=rust,Initial=initial,Steps=steps,Final=finalEvolution.RootElement,
                        Serial=serial,Paid=paid,Kills=killed,Metadata=Metadata(),Adult=adultItem,Egg=eggItem,
                        ControlledEvolutionPrior=true,ControlledEvolution63006=true,OtherOwner=otherOwner,OtherRole=otherRole!.Id}));
                else
                File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{
                    SourceCommit=source,RustCommit=rust,Initial=initial,Steps=steps,Final=finalEvolution.RootElement,
                    Serial=serial,Paid=paid,Kills=killed,Metadata=Metadata(),Adult=adultItem,Egg=eggItem,
                    ControlledEvolutionPrior=true,OtherOwner=otherOwner,OtherRole=otherRole!.Id}));
                Console.WriteLine("CSHARP_ORDINARY_PET_EVOLUTION_NATIVE_RECEIPT_PASS controlled_prior=1 other_unchanged=1");
            }
            if(batch)
                Console.WriteLine($"CSHARP_ORDINARY_PET_EVOLUTION_BATCH_PASS egg={eggItem} adult={adultItem} target={nextItem} synthetic_prior=1 paid=1 kills=32 evolved=1 level={crossedLevel} exp={crossedExp} repeat_zero_write=1 reselect=1 same_serial=1");
            else if(evolution63006)
                Console.WriteLine("CSHARP_ORDINARY_PET_EVOLUTION_63006_PASS synthetic_prior=1 paid=1 kills=32 evolved=1 level=20 exp=315 repeat_zero_write=1 reselect=1 same_serial=1");
            else Console.WriteLine("CSHARP_ORDINARY_PET_EVOLUTION_CONTROLLED_PASS synthetic_prior=1 paid=1 kills=32 evolved=1 repeat_zero_write=1 reselect=1 same_serial=1");
            Console.WriteLine("CSHARP_ORDINARY_PET_EVOLUTION_REFRESH_PASS ordered=1 growth=1 details=1 bag_worn=2 weapon=1 scene_actor=2 quests=2 repeat_growth=0");
            return;
        }
        using var final=JsonDocument.Parse(JsonSerializer.Serialize(Snapshot()));
        if(zeroArtifact){
            if(Artifact()!=artifactAfterWear||PetArtifacts.Active(Physical(),PetInventory.Read(Physical())).Sum(v=>v.ExperienceRate)!=0)
                throw new InvalidOperationException("Original zero-rate artifact and fields not retained on reselect");
            File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Steps=steps,Final=final.RootElement,Serial=serial,Paid=paid,Kills=killed,Metadata=Metadata(),Adult=adultItem,Egg=eggItem,ZeroArtifact=artifactTemplate}));
            Console.WriteLine("CSHARP_ORDINARY_ZERO_ARTIFACT_PASS worn=1 rate=0 paid=3 kills=96 pet-exp=2 rollback=1");
        }else File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Steps=steps,Final=final.RootElement,Serial=serial,Paid=paid,Kills=killed,Metadata=Metadata(),Adult=adultItem,Egg=eggItem}));
        Console.WriteLine($"CSHARP_ORDINARY_PET_GROWTH_PASS paid={paid} kills={killed} pet-exp=2 pet-level=2 rollback=1");
        Console.WriteLine($"CSHARP_ORDINARY_PET_GROWTH_FORM_PASS adult={adultItem} egg={eggItem}");
        }catch(Exception error){
            if(evolutionPrior){
                string fixedPhase=Regex.IsMatch(phase,"^(metadata|environment|source-database-initialize|source-existing-owner-and-egg|evolution-prior|evolution-initial|evolution-refresh|evolution-repeat-refresh|evolution-other-owner|evolution-private-receipt|evolution-worn-physical|evolution-weapon-physical|avatar-fallback-precondition|avatar-fallback-ready-verify|(avatar-fallback-first|avatar-fallback-repeat|select|town|existing-pet-wear|street-[12]|gate|entry-1|load|move|kill|settle-1|settle-repeat|exit|town-ready|roster|reselect)-(before|dispatch|verify))$")?phase:"unknown";
                Console.WriteLine($"CSHARP_ORDINARY_PET_EVOLUTION_CONTROLLED_FAIL phase={fixedPhase}");
                Environment.ExitCode=1;
                return;
            }
            string category=error switch{MySqlException=>"mysql",TargetInvocationException=>"reflection",InvalidOperationException=>"invalid-operation",ArgumentException=>"argument",IOException=>"io",JsonException=>"json",_=>"other"};
            var frame=new System.Diagnostics.StackTrace(error,true).GetFrames().FirstOrDefault(f=>Path.GetFileName(f.GetFileName())=="PetGrowthOrdinaryOracle.cs"&&f.GetFileLineNumber()>0);
            if(!Regex.IsMatch(phase,"^[a-z0-9-]{1,80}$"))phase="unknown";
            Console.WriteLine($"CSHARP_ORDINARY_PET_GROWTH_DIAGNOSTIC phase={phase} category={category} line={frame?.GetFileLineNumber()??0}");
            Environment.ExitCode=1;
        }
    }
}
