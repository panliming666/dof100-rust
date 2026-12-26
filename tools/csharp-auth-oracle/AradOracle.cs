using System.Text.Json;
using FreshRoot;

// Exercise original packet producers on the same actual saved account state.
// Variations are disposable input fixtures, never runtime response tables.
internal static class NativeAradOracle
{
    internal static object[] Materials()
    {
        var cases=new List<object>();
        for(int index=0;index<4;index++){
            var value=JsonSerializer.SerializeToNode(default(AradMaterials))!.AsObject();
            foreach(var property in value.ToArray())if(property.Key!="Festival")value[property.Key]=index==0?0:index==2?int.MaxValue:index==3?-1:17;
            var festival=value["Festival"]!.AsObject();
            foreach(var property in festival.ToArray())festival[property.Key]=index==0?0:index==2?int.MaxValue:index==3?-1:property.Key=="DestinyOwned"?0x800001:23;
            var wallet=value.Deserialize<AradMaterials>();
            cases.Add(new{Index=index,Materials=wallet,Body=Packets.AradInventory(wallet)});
        }
        Console.WriteLine($"CSHARP_ARAD_MATERIALS_SOURCE_PASS cases={cases.Count} slots=original");
        return cases.ToArray();
    }
    internal static object[] Synchronize(CharRow player,string saved)
    {
        var cases=new List<object>();
        for(int index=0;index<6;index++)
        {
            var state=JsonSerializer.Deserialize<AradAccount>(saved)!;
            var hero=state.Roster.Heroes[0];hero.Exp=123456;hero.RewardLevel=10;
            state.Roster.Heroes.Add(new AradUnit{Id=hero.Id,Job=0,Grow=1,Grade=5,Exp=999999,RewardLevel=30});
            state.Roster.Heroes.Add(new AradUnit{Id=65500,Job=0,Grow=1,Grade=5,Exp=99});
            state.Roster.Mercenaries.Add(new AradUnit{Id=1,Job=0,Grow=1,Grade=1});
            AradSeat[] seats=[new((uint)player.Id,0,7),new(65500,0,8),new(0,1,9),new((uint)player.Id,1,10)];
            state.Roster.Presets=[new(1,"保留队名",seats)];
            state.Current=new(0,"",seats.ToArray());
            var json=System.Text.Json.Nodes.JsonNode.Parse(player.StateJson)!.AsObject();
            long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            if(index==1){
                json["worn_avatars"]=JsonSerializer.SerializeToNode(new long[][]{[0,100,3,0,0],[0,101,3,0,0],[1,102,1,now-8*86400,0],[2,103,2,now,0],[3,104,0,0,0]});
                json["jade_inventory"]=JsonSerializer.SerializeToNode(new[]{new JadeItem(200,490016000,new byte[153])});
            }
            if(index==2){
                var equipment=CharStore.GetEquipment(player).Select(e=>new long[]{e.EquipSlot,e.ItemId}).ToList();
                equipment.AddRange(equipment.Select(e=>e.ToArray()).ToArray());
                json["equipment"]=JsonSerializer.SerializeToNode(equipment);
                var first=equipment[0];json["equipment_craft"]=JsonSerializer.SerializeToNode(new Dictionary<string,object>{{(65536+first[0]).ToString(),new{Item=first[1],GrowthUntil=now-1}}});
            }
            if(index==3)json["equipment"]=new System.Text.Json.Nodes.JsonArray();
            if(index==5)json["grow_type"]=0x31;
            var row=player with{StateJson=json.ToJsonString()};
            CharRow[] rows=index==4?[]:[row];
            var before=JsonSerializer.SerializeToElement(state);
            AradRoster.Sync(state.Roster,rows);
            for(int j=0;j<state.Current.Seats.Length;j++)if(AradRoster.Resolve(state.Roster,state.Current.Seats[j])==null)state.Current.Seats[j]=default;
            cases.Add(new{Index=index,Before=before,After=state,Characters=rows,Now=now});
        }
        Console.WriteLine($"CSHARP_ARAD_SYNC_SOURCE_PASS cases={cases.Count} progress-preserved=true avatars-and-jade=true");
        return cases.ToArray();
    }
    internal static object[] Advance(string saved)
    {
        const long now=1798300200;
        int day=(int)((now+7200)/86400),today=day+719162;
        var cases=new List<object>();
        for(int index=0;index<10;index++)
        {
            var state=JsonSerializer.Deserialize<AradAccount>(saved)!;
            var campaign=state.Campaign;campaign.Day=day;campaign.Week=day/7;
            var raid=AradCampaignData.Raids.First(r=>AradCampaign.CanShowSoryun(r));
            campaign.Runs.Clear();campaign.Cleared.Add(raid.Id);campaign.Cleared.Add(-123);
            campaign.Claims[raid.RewardGroup]=2;campaign.ConquerArea=raid.Area;
            campaign.RestUntil[999]=now;campaign.RestUntil[-999]=now+1;
            var run=new AradRun{Dungeon=raid.Id,Power=raid.Power+1000,Matches=2,Monster=AradCampaign.Soryun,
                StartedAt=now-200,LastAt=now-100,EndsAt=now+500,OnlineSeconds=60,
                Seats=[new(1,0,7),new(0,1,0)],Attributes=[1,15,20]};
            if(index==2)run.EndsAt=now-50;
            if(index==3)run.EndsAt=run.LastAt+1;
            if(index==4)run.LastAt=now+100;
            if(index==5)run.Ready=true;
            if(index==6)run.Dungeon=1;
            if(index==7){campaign.Day=day+1;campaign.Week=day/7+1;}
            if(index==8){campaign.Day=day-1;}
            if(index==9){campaign.Day=day-7;campaign.Week=day/7-1;}
            campaign.Runs.Add(run);campaign.RestCount[1]=2;
            state.Gabriel.Day=today-(index%3==0?7:1);state.Gabriel.Item=index==7?123u:10316619u;
            state.Gabriel.Opens=4;state.Gabriel.Sold=true;
            var before=JsonSerializer.SerializeToElement(state);
            bool online=index!=1;
            AradGabriel.RollOver(state.Gabriel,today);
            AradCampaign.Advance(campaign,DateTimeOffset.FromUnixTimeSeconds(now),online);
            cases.Add(new{Index=index,Before=before,After=state,Now=now,Today=today,Online=online,Randomized=index>=8});
        }
        Console.WriteLine($"CSHARP_ARAD_PROGRESS_SOURCE_PASS cases={cases.Count} rollover=day,week online-and-offline=true");
        return cases.ToArray();
    }
    internal static object[] Read(CharRow player, string saved)
    {
        int today=CharStore.AdventureServiceDay();
        var cases=new List<object>();
        for(int index=0;index<9;index++)
        {
            var state=JsonSerializer.Deserialize<AradAccount>(saved)!;
            int coins=0,level=1;byte region=0;
            if(index>0)
            {
                level=40;region=7;coins=index==2?10000:9999;
                state.Skills=[2,3,4,5];state.FirstAdventure=1;state.Recruited=true;
                state.Roster.Capsules=42;state.Roster.LastGoldDay=today;
                state.Roster.Heroes[0].Exp=100000;state.Roster.Heroes[0].RewardLevel=5;
                for(int grade=1;grade<=4;grade++)state.Roster.Mercenaries.Add(new AradUnit{Id=grade,Job=0,Grow=1,Grade=grade,Exp=grade*250000,RewardLevel=grade,BasePower=-1});
                AradSeat[] seats=[new((uint)player.Id,0,region),new(0,1,255),new(uint.MaxValue,uint.MaxValue,9),new((uint)player.Id,2,5)];
                state.Current=new(0,"上次队伍😀",seats);
                state.Roster.Presets=[new(1,"中文队伍😀一二三四五六七八九十",seats),new(10,"末位",[default,default,default,default])];
                state.Campaign.RestUntil[player.Id]=long.MaxValue;
                state.Campaign.RestUntil[-1]=-1;state.Campaign.RestUntil[-2]=123456789;
                var area=AradCampaignData.Areas.First(a=>a.Mode==0);
                state.Campaign.Best[area.Region]=50;state.Campaign.Best[area.Region+10000]=49;
                state.Campaign.LimitClears=2;
                state.Gabriel.Day=index==2?today-1:today;state.Gabriel.Opens=3;
                state.Gabriel.Item=10319286;state.Gabriel.Sold=index==2;
            }
            if(index==3){state.Roster.LoginPartialDay=today;state.Roster.LoginPaid=40;}
            if(index==4)state.ConnectDay=today;
            if(index==5)state.Roster.LoginPartialDay=today+1;
            if(index>=6)
            {
                var raid=AradCampaignData.Raids.First(r=>AradCampaign.CanShowSoryun(r));
                state.Campaign.ConquerArea=raid.Area;state.Campaign.Claims[raid.RewardGroup]=2;
                state.Campaign.Cleared.Add(raid.Id);
                var seats=Enumerable.Range(1,raid.PartySize).Select(id=>new AradSeat(0,(uint)id,0)).ToArray();
                if(index==8)seats[^1]=seats[0];
                state.Campaign.Runs.Add(new AradRun{Dungeon=raid.Id,Power=raid.Power,Monster=AradCampaign.Soryun,
                    StartedAt=1798300000,LastAt=1798300100,EndsAt=1798310000,OnlineSeconds=100,Score=150,
                    Ready=index>=7,Seats=seats,Attributes=[1,15,20,2,3]});
            }
            var team=new AdventureProgress(level,0,0,0,0,0,Coins:coins);
            var view=new AradView(player,[player],state,team,today);
            var packets=new[]{new{Opcode=1878,Body=Packets.AradSkills(view)},new{Opcode=1879,Body=Packets.AradPresets(view)},
                new{Opcode=1880,Body=Packets.AradMembers(view,region,true,false)},new{Opcode=1882,Body=Packets.AradMembers(view,0,false,false)},
                new{Opcode=1881,Body=AradBattleWire.Progress(state.Campaign)},new{Opcode=1883,Body=Packets.AradStatus(view)},
                new{Opcode=1884,Body=Packets.AradGabrielShop(state.Gabriel)},new{Opcode=1970,Body=Packets.AradConquestCounts(view)},
                new{Opcode=1969,Body=Packets.AradConquest(view,region)}};
            cases.Add(new{Index=index,State=state,Characters=new[]{player},TeamLevel=level,TeamCoins=coins,Today=today,Region=region,Packets=packets,
                HeroUpdate=Packets.AradMembers(view,region,true,true),MercenaryUpdate=Packets.AradMembers(view,0,false,true)});
        }
        Console.WriteLine($"CSHARP_ARAD_PACKETS_SOURCE_PASS cases={cases.Count} notifications=9 active-and-ready-raid=true");
        return cases.ToArray();
    }
}
