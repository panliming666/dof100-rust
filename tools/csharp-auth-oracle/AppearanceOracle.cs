using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

internal static class NativeAppearanceOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private static Dictionary<long,AvatarOptionRules.Rule> Rules=>((Lazy<Dictionary<long,AvatarOptionRules.Rule>>)typeof(AvatarOptionRules).GetField("Rules",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!).Value;
    internal static object Metadata()=>new{Schema=1,SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Repairs=Rules.Where(p=>p.Value.Options.Length>0&&!p.Value.Options.Contains(0)).ToDictionary(p=>p.Key,p=>p.Value.Options.Min())};
    // Original catalogue mathematics only: no specimen, socket state, role,
    // material, upgrade ticket, eligibility, transaction or result placement.
    internal static void OrdinaryBrightEmblemClassificationPure()
    {
        static void Need(bool condition,string phase)
        {
            if(!condition)throw new InvalidOperationException("Original ordinary bright emblem observation: "+phase);
        }
        Need(Environment.GetEnvironmentVariable("SOURCE_COMMIT")=="68d38fbd5e2a26e6cbef6a500325a27299ddac1f","source");
        // Fixed original switch rows, restricted to the pre-existing ordinary
        // 2.5m catalogue. Do not include any high-ID or activity alias.
        (uint Output,long[] Inputs)[] groups=[
            (490706338,[2500031,2500032,2500033]),
            (490706339,[2500034,2500035,2500036]),
            (490706340,[2500037,2500038,2500039]),
            (490706341,[2500040,2500041,2500042]),
            (490706342,[2500043]),
            (490706343,[2510035,2510036,2510037]),
            (490706344,[2510038,2510039,2510040]),
            (490706345,[2510041,2510042,2510043]),
            (490706346,[2510044,2510045,2510046]),
            (490706347,[2510047,2510048,2510049]),
            (490706348,[2520035,2520036,2520037]),
            (490706349,[2520038,2520039,2520040]),
            (490706350,[2520041,2520042,2520043]),
            (490706351,[2520044,2520045,2520046]),
            (490706352,[2520047,2520048,2520049]),
            (490706353,[2530035,2530036,2530037]),
            (490706354,[2530038,2530039,2530040]),
            (490706355,[2530041,2530042,2530043]),
            (490706356,[2530044,2530045,2530046]),
            (490706357,[2530047,2530048,2530049]),
            (490706361,[2550013]),
            (490706362,[2550014,2550015,2550016]),
            (490706363,[2550017]),
            (490706364,[2550074,2550075,2550076]),
            (490706365,[2550077,2550078,2550079]),
            (490706366,[2550080,2550081,2550082]),
            (490706367,[2550083,2550084,2550085]),
            (490706368,[2550086,2550087,2550088]),
            (490706369,[2550089,2550090,2550091]),
            (490706370,[2550092,2550093,2550094]),
            (490706371,[2550095,2550096,2550097]),
            (490706372,[2550098,2550100]),
            (490706373,[2550101,2550103]),
            (490706374,[2550104,2550106]),
            (490706375,[2550107,2550109]),
            (490706376,[2550110,2550111,2550112]),
            (490706377,[2550113,2550114,2550115])
        ];
        var source=MedalDaphne.Data.Value;
        var expected=groups.SelectMany(g=>g.Inputs.Select(i=>(Input:i,g.Output)))
            .ToDictionary(g=>g.Input,g=>g.Output);
        var old=source.Emblems.Keys.Where(i=>i>=2500000&&i<2560000).OrderBy(i=>i).ToArray();
        Need(old.Length==542&&expected.Count==101&&groups.Length==37&&expected.Keys.All(source.Emblems.ContainsKey),"catalogue");
        string[] sockets=["[A socket]","[B socket]","[C socket]","[D socket]","[S socket]"];
        Need(source.Sockets.Values.SelectMany(v=>v).Distinct().OrderBy(v=>v,StringComparer.Ordinal).SequenceEqual(sockets),"sockets");
        ulong digest=14695981039346656037UL;
        void Hash(uint value)
        {
            for(int shift=0;shift<32;shift+=8)digest=unchecked((digest^(byte)(value>>shift))*1099511628211UL);
        }
        int mapped=0,unmapped=0,colorMatches=0;
        foreach(long input in old)
        {
            uint output=BrightEmblemCN.Upgrade(input);
            Need(output==expected.GetValueOrDefault(input)&&FestivalSupplies.EventOf(input)==0,"input");
            Hash((uint)input);Hash(output);
            if(output==0){unmapped++;continue;}
            mapped++;
            Need(source.Emblems.TryGetValue(output,out var colors)&&FestivalSupplies.EventOf(output)==0,"output");
            Need(source.Emblems[input].ToHashSet().SetEquals(colors!),"color-set");
            foreach(string socket in sockets)
            {
                bool matches=colors!.Contains(socket)||colors.Contains("[M socket]");
                Need(matches==source.Emblems[input].Contains(socket),"color-match");
                if(matches)colorMatches++;
                Hash(matches?1u:0u);
            }
        }
        int unknown=0;
        for(long item=2500000;item<2560000;item++)
        {
            if(source.Emblems.ContainsKey(item))continue;
            Need(BrightEmblemCN.Upgrade(item)==0,"unknown-old");
            unknown++;
        }
        Need(BrightEmblemCN.Upgrade(long.MinValue)==0&&BrightEmblemCN.Upgrade(-1)==0&&
            BrightEmblemCN.Upgrade(0)==0&&BrightEmblemCN.Upgrade(long.MaxValue)==0,"unknown-boundary");
        int pairs=0,equivalent=0;
        foreach(long input in old)
        foreach(long material in old)
        {
            uint target=BrightEmblemCN.Upgrade(input);
            bool same=target!=0&&BrightEmblemCN.Upgrade(material)==target;
            uint want=expected.GetValueOrDefault(input);
            Need(same==(want!=0&&expected.GetValueOrDefault(material)==want),"equivalence");
            pairs++;if(same)equivalent++;
            Hash(same?1u:0u);
        }
        Need(mapped==101&&unmapped==441&&colorMatches==154&&unknown==59458&&
            pairs==293764&&equivalent==289,"counts");
        Console.WriteLine($"CSHARP_ORDINARY_BRIGHT_EMBLEM_CLASSIFICATION_PURE_PASS known={old.Length} mapped={mapped} unmapped={unmapped} groups={groups.Length} unknown={unknown} boundary=4 pair_cases={pairs} equivalent={equivalent} color_cases={mapped*sockets.Length} color_matches={colorMatches} detached=1 read_only=1 digest={digest:x16}");
    }

    // Fixed ordinary catalog observation only. No role, selected account,
    // balance, shopping/cart transaction, placement or entitlement.
    internal static void OrdinaryAvatarPricePeriodPure()
    {
        static void Need(bool condition)
        {
            if(!condition)throw new InvalidOperationException("Original ordinary avatar price observation mismatch");
        }
        Need(Environment.GetEnvironmentVariable("SOURCE_COMMIT")=="68d38fbd5e2a26e6cbef6a500325a27299ddac1f");
        (long Item,int Grade,uint FirstCommodity,long[] Prices)[] ordinary=[
            (39000,1,120036,[200,440,1320]),
            (39032,2,120000,[300,660,4500])
        ];
        int offers=0,periodMatches=0,periodMismatches=0;
        foreach(var (item,grade,first,prices) in ordinary)
        {
            // Source-known ordinary materials, not inferred from a price.
            Need(AvatarCraftCatalog.Find(0,item) is {} form&&form.Grade==grade&&form.Part==0&&
                GiftCatalog.AvatarSlot(item)==0&&!ModCatalog.Data.Avatars.ContainsKey((int)item)&&
                FestivalSupplies.EventOf(item)==0);
            var matching=CashShopCatalog.AvatarOffers.Where(p=>p.Value.Item==item).OrderBy(p=>p.Key).ToArray();
            Need(matching.Length==3);
            for(byte period=1;period<=3;period++)
            {
                uint commodity=first+(uint)(period-1);
                Need(matching[period-1].Key==commodity&&
                    CashShopCatalog.TryGetAvatar(commodity,out var offer)&&offer!=null&&
                    offer.Item==item&&offer.Period==period&&offer.Cera==prices[period-1]&&offer.Cera>0&&
                    !CashShopCatalog.Offers.ContainsKey(commodity));
                // Only compare the returned original period, not purchase
                // admission or the actual C64 request/response.
                var actual=matching[period-1].Value;
                for(int requestPeriod=0;requestPeriod<=4;requestPeriod++)
                {
                    if(requestPeriod==actual.Period)periodMatches++;
                    else periodMismatches++;
                }
                offers++;
            }
        }
        Need(!CashShopCatalog.TryGetAvatar(0,out _)&&!CashShopCatalog.TryGetAvatar(uint.MaxValue,out _));
        Need(offers==6&&periodMatches==6&&periodMismatches==24);
        Console.WriteLine("CSHARP_ORDINARY_AVATAR_PRICE_PERIOD_PASS parents=2 offers=6 periods=3 matches=6 mismatches=24 unknown=2 read_only=1");
    }
    // Independently exercise all original color/no-change boundaries for
    // the five already observed ordinary dye-test templates. No held item,
    // role, inventory, consumption, tint write or transaction is constructed.
    internal static void OrdinaryAvatarDyeColorPure()
    {
        int templateIndex=-1,materialIndex=-1,jobIndex=-1,oldIndex=-1;
        void Need(bool condition,string check)
        {
            if(!condition){
                Console.WriteLine($"CSHARP_ORDINARY_AVATAR_DYE_COLOR_FAIL check={check} template={templateIndex} material={materialIndex} job={jobIndex} old={oldIndex}");
                throw new InvalidOperationException("Original detached avatar dye color mismatch");
            }
        }
        Need(Environment.GetEnvironmentVariable("SOURCE_COMMIT")=="68d38fbd5e2a26e6cbef6a500325a27299ddac1f","source-pin");
        long[] avatars=[39000,39020,39032,401500091];
        Need(MayRewardsCN.PandaOutfit(401500284),"excluded-panda");
        ulong hash=14695981039346656037UL;
        int cases=0,changed=0,rejected=0,erased=0;
        foreach(long avatar in avatars)
        {
            templateIndex++;
            materialIndex=jobIndex=oldIndex=-1;
            Need(GiftCatalog.AvatarSlot(avatar) is >=0 and <=7,"slot");
            Need(!MayRewardsCN.PandaOutfit(avatar),"panda");
            Need(!ModCatalog.Data.Avatars.ContainsKey((int)avatar),"mod");
            for(long material=490704667;material<=490704738;material++)
            for(int job=0;job<16;job++)
            {
                materialIndex=(int)(material-490704667);
                jobIndex=job;
                oldIndex=-1;
                int fresh=AvatarDyes.Color(material,avatar,0,job);
                for(ushort old=0;old<=47;old++)
                {
                    oldIndex=old;
                    int color=AvatarDyes.Color(material,avatar,old,job);
                    Need(color is >=-1 and <=47,"result-range");
                    if(material==490704668){
                        Need(color==(old==0?-1:0),"erase");
                    }else{
                        Need(color==(fresh<=0||fresh==old?-1:fresh),"same-color");
                    }
                    if(color<0)rejected++;
                    else if(color==0)erased++;
                    else changed++;
                    // Encode only the discrete observed result; no player
                    // data, item instance or serialized state is captured.
                    hash=unchecked((hash^(byte)(color+1))*1099511628211UL);
                    cases++;
                }
            }
        }
        Need(cases==221184&&changed>0&&rejected>0&&erased==3008&&
            cases==changed+rejected+erased,"counts");
        Console.WriteLine($"CSHARP_ORDINARY_AVATAR_DYE_COLOR_PURE_PASS templates=4 materials=72 jobs=16 old_colors=48 cases={cases} changed={changed} rejected={rejected} erased={erased} digest={hash:x16} excluded_panda=1");
    }
    // Original detached tint metadata relocation only. The sentinel row
    // is an unregistered pure argument required by ExchangeTints; no actual
    // role, worn item, bag item, ownership, move or persistence exists.
    internal static void OrdinaryAvatarTintExchangePure()
    {
        static void Need(bool condition)
        {
            if(!condition)throw new InvalidOperationException("Original detached tint exchange mismatch");
        }
        Need(Environment.GetEnvironmentVariable("SOURCE_COMMIT")=="68d38fbd5e2a26e6cbef6a500325a27299ddac1f");
        var exchange=typeof(CharStore).GetMethod("ExchangeTints",BindingFlags.Static|BindingFlags.NonPublic)!;
        Need(GiftCatalog.AvatarSlot(39000)==0&&GiftCatalog.AvatarSlot(39032)==0&&
             !ModCatalog.Data.Avatars.ContainsKey(39000)&&!ModCatalog.Data.Avatars.ContainsKey(39032));
        int[][] orders=[[],[0],[1],[2],[0,1],[0,2],[1,0],[1,2],[2,0],[2,1],
            [0,1,2],[0,2,1],[1,0,2],[1,2,0],[2,0,1],[2,1,0]];
        (int Incoming,int Outgoing,int Returned)[] shapes=[(1,2,1),(1,65536,1),(1,65536,3)];
        CharStore.AvatarTint[] tints=[
            new(39000,3,0,24),new(39032,3,0,16),new(39000,3,0,1)
        ];
        ulong hash=14695981039346656037UL;
        void Word(ulong word){
            for(int i=0;i<8;i++){hash=unchecked((hash^(byte)word)*1099511628211UL);word>>=8;}
        }
        int cases=0,unchanged=0;
        foreach(var (incoming,outgoing,returned) in shapes)
        {
            int[] keys=[incoming,outgoing,7];
            void Observe(int[] order,int missingMode)
            {
                // Detached valid tint metadata, not a physical item or an
                // actual current player. Return position is a free logical
                // index when it differs from incoming.
                var root=new JsonObject{["detached_observation"]=1};
                var data=new JsonObject();
                var expected=new Dictionary<int,CharStore.AvatarTint>();
                foreach(int index in order){
                    data[keys[index].ToString()]=JsonSerializer.SerializeToNode(tints[index]);
                    int dest=index switch{0=>outgoing,1=>returned,_=>keys[index]};
                    Need(expected.TryAdd(dest,tints[index]));
                }
                if(missingMode==0)root["avatar_dyes"]=data;
                else if(missingMode==1)root["avatar_dyes"]=null;
                string before=root.ToJsonString();
                var row=new CharRow(0,"",0,"",1,0,before);
                string after=(string)exchange.Invoke(null,[before,row,incoming,outgoing,returned])!;
                Need(row.StateJson==before);
                var actual=CharStore.AvatarTints(row with{StateJson=after});
                Need(actual.Count==expected.Count&&expected.All(p=>actual.TryGetValue(p.Key,out var found)&&found==p.Value));
                var result=JsonNode.Parse(after)!.AsObject();
                Word(!result.ContainsKey("avatar_dyes")?0UL:result["avatar_dyes"]==null?1UL:2UL);
                foreach(var (key,tint) in actual){
                    Word((ulong)key);Word((ulong)tint.Item);Word((ulong)tint.Period);
                    Word((ulong)tint.Started);Word(tint.Color);
                }
                Word((ulong)actual.Count);
                result.Remove("avatar_dyes");
                Need(JsonNode.DeepEquals(result,new JsonObject{["detached_observation"]=1}));
                if(order.Length==0){Need(after==before);unchanged++;}
                cases++;
            }
            foreach(var order in orders)Observe(order,0);
            Observe([],1);
            Observe([],2);
        }
        Need(cases==54&&unchanged==9);
        Console.WriteLine($"CSHARP_ORDINARY_AVATAR_TINT_EXCHANGE_PASS shapes=3 cases={cases} empty_unchanged={unchanged} detached=1 read_only=1 digest={hash:x16}");
    }
    private static long[] Parts(CharRow row)=>Enumerable.Range(0,11).Select(part=>Rules.Keys.Where(id=>CharStore.AvatarWornSlot(id)==part&&AvatarOptionRules.CanWear(row,id,AvatarOptionRules.Default(id))).Order().First()).ToArray();
    internal static CharRow Row(CharRow prototype,int variant){
        var state=JsonNode.Parse(prototype.StateJson)!.AsObject();
        foreach(string key in new[]{"worn_avatars","avatar_dyes","avatar_expansion_stage","pet_inventory","unsealed","durability","equipment_lock","inventory_locks","sort_lock","equipment_craft","change_ability","medal_inventory","talisman_inventory","worn_talisman","personal_cargo_items","adventure_item_expiry","spirit_stone_cargo_week","raid_ticket_cargo_week","pc_room_cargo_day","special_item_cargo_week","monday_shop_cargo_week","cash_item_cargo_month","spirit_stone_inventory_week","raid_ticket_inventory_week","pc_room_inventory_day","special_item_inventory_week","monday_shop_inventory_week","cash_item_inventory_month"})state.Remove(key);
        var equipment=CharStore.StarterEquipmentForJob(prototype.Job).Select(e=>new long[]{e.EquipSlot,e.ItemId}).ToList();
        state["equipment"]=JsonSerializer.SerializeToNode(equipment);state["avatar_inventory"]=new JsonArray();state["ex_equip_slot_stat"]=0;state["personal_cargo_expansion_stage"]=0;
        if(variant==0)return prototype with{StateJson=state.ToJsonString()};
        long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var parts=Parts(prototype);
        var bag=new List<long[]>();var worn=new List<long[]>();
        if(variant is <=7 or >=11){
            for(int part=0;part<parts.Length;part++){
                int period=variant is 3 or 4?part%2+1:variant==5?1:3;
                long purchased=variant==5?now-8*86400:now-400;
                int ability=AvatarOptionRules.Default(parts[part]);
                bag.Add([part,parts[part],period,purchased,part==0?2:1,ability]);
                if(variant is 2 or 4 or 5 or 7 or 11 or 17 or 18 or 19){equipment.Add([part,parts[part]]);worn.Add([part,parts[part],period,purchased,ability]);}
            }
        }
        if(variant==6){
            long id=Rules.Keys.Where(id=>CharStore.AvatarWornSlot(id) is >=0 and <=10&&AvatarOptionRules.Repair(id,0)!=0&&AvatarOptionRules.CanWear(prototype,id,AvatarOptionRules.Repair(id,0))).Order().First();
            int part=CharStore.AvatarWornSlot(id);bag.Clear();bag.Add([7,id,3,now-400,1,0]);equipment.Add([part,id]);worn.Add([part,id,3,now-400,0]);
        }
        if(variant is 7 or 11 or 17){
            var dyes=new JsonObject();
            for(int part=0;part<8;part++){int color=variant==17?(part==0?0:48):part+1;dyes[part.ToString()]=JsonSerializer.SerializeToNode(new{Item=parts[part],Period=3,Started=now-400,Color=color});dyes[(65536+part).ToString()]=dyes[part.ToString()]!.DeepClone();}
            dyes["8"]=JsonSerializer.SerializeToNode(new{Item=1,Period=3,Started=now-400,Color=2});state["avatar_dyes"]=dyes;
        }
        if(variant==12){bag.Clear();bag.Add([201,parts[0],3,now-400,1,AvatarOptionRules.Default(parts[0])]);state["avatar_expansion_stage"]=0;}
        if(variant==13){bag.Clear();bag.Add([479,parts[0],3,now-400,1,AvatarOptionRules.Default(parts[0])]);state["avatar_expansion_stage"]=45;}
        if(variant==14){equipment.Add([0,parts[0]]);worn.Clear();}
        if(variant==15){bag.Clear();bag.Add([0,parts[0],3,now-400,1,0]);state["avatar_expansion_stage"]=46;}
        if(variant==16){bag.Clear();bag.Add([0,parts[0],3,now-400,1,65537]);equipment.Add([0,parts[0]]);worn.Add([0,parts[0],3,now-400,65537]);}
        if(variant==18){equipment.Add([24,parts[9]]);worn.Add([24,parts[9],3,now-400,AvatarOptionRules.Default(parts[9])]);state["ex_equip_slot_stat"]=8;}
        if(variant is >=8 and <=11 or 19){
            var pets=new List<PetItem>();
            if(variant!=9)pets.Add(new(1000,400990651,101,variant==10?"名字很长超过三十字节的宠物ABCDEFG😀":"宠物😀",10,12345,75,2749454,2){ExpHundredths=99});
            pets.AddRange([new(1001,400990652,102,"外观",5,0,90),new(0,400990651,103,"背包宠物"),new(159,400990651,104,"末格宠物"),new(160,111,105),new(215,222,106),new(216,333,30),new(271,444,50),new(1027,555,107),new(1029,666,108)]);
            state["pet_inventory"]=JsonSerializer.SerializeToNode(pets);state["ex_equip_slot_stat"]=(variant==9?0:32);
        }
        if(variant==19){state["unsealed"]=JsonSerializer.SerializeToNode(new Dictionary<string,object>{{"65547",new{count=3,ids=new[]{1,2,3},w1=new[]{10,20,30},w2=new[]{40,50,60}}}});state["durability"]=new JsonObject{["65547"]=0};}
        state["equipment"]=JsonSerializer.SerializeToNode(equipment);state["avatar_inventory"]=JsonSerializer.SerializeToNode(bag);if(worn.Count>0)state["worn_avatars"]=JsonSerializer.SerializeToNode(worn);
        return prototype with{StateJson=state.ToJsonString()};
    }
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype){
        var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"appearance-preview"));
        NativeGuildOracle.Seed(fixture.Store,prototype,0);var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());var cases=new List<object>();
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
        for(int variant=0;variant<20;variant++){
            var row=Row(prototype,variant);var current=fixture.Store.ListCharacters(row.AccountId).Single();
            current=(CharRow)commit.Invoke(fixture.Store,[current,row.StateJson])!;var normalized=fixture.Store.NormalizeAvatarOptions(current)!;
            using var stream=new MemoryStream();var session=new GameSession{Authed=true,Account=row.AccountId,Selected=normalized,Roster=fixture.Store.ListCharacters(row.AccountId),Perks=SoloPerks.Legacy,Phase="Town",GamePort=10019,Stream=stream};
            byte[] Invoke(string name,params object[] extra)=>(byte[])typeof(GameServer).GetMethod(name,Private)!.Invoke(game,new object[]{session}.Concat(extra).ToArray())!;
            long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            var scene=Invoke("UserInfo637For",(byte)1,false);var selected=Invoke("SelectedUserInfo549For");var town=Invoke("TownUserInfo549For");
            await (Task)typeof(GameServer).GetMethod("SendAvatarInventoryAsync",Private)!.Invoke(game,[stream,session])!;stream.Position=0;var frame=await Wire.ReadServerFrameAsync(stream,CancellationToken.None);
            cases.Add(new{Name=$"appearance-{variant}",Variant=variant,Now=now,Input=current,Row=normalized,AdventureLevel=fixture.Store.AdventureFor(row.AccountId).Level,Scene=scene,Selected=selected,Town=town,AvatarBag=frame.AsSpan(16).ToArray(),Worn=Packets.WornSnapshot13(normalized),PetBag=PetInventory.Bag(PetInventory.Read(normalized)),PetDetails=PetInventory.Details(PetInventory.Read(normalized)),Roster=Packets.Roster([normalized],50)});
        }
        var expiries=new List<object>();
        foreach(int period in new[]{0,1,2,3,4})foreach(long remaining in new[]{-1L,0L,1L,86400L,2147483648L}){
            const long now=1798300000;long start=now-(period==1?7:30)*86400L+remaining;var expiry=Packets.AvatarExpiry(period,start,now);
            expiries.Add(new{Period=period,Started=start,Now=now,expiry.AvatarValue,expiry.ExpiresAt,Bag=Packets.AvatarRow168(3,101500001,period,start,65537,now),Actor=Packets.AvatarRow123(3,101500001,expiry.AvatarValue,65537,expiry.ExpiresAt)});
        }
        Console.WriteLine($"CSHARP_APPEARANCE_SOURCE_PASS profiles={cases.Count} expiry={expiries.Count} repair=actual avatars=bag,worn,aura,dye pets=scene,actor,inventory");
        return new{Metadata=Metadata(),Cases=cases,ExpiryCases=expiries};
    }
}
