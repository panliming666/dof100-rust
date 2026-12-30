using FreshRoot;
using MySqlConnector;
using System.Text.Json;
using System.Text.Json.Nodes;

// Original store API only, after the actual same-owner Wisdom C46 and C42.
// The fixed source already accepts explicit DateTimeOffset; no wall clock
// modification, earned-state injection, or new permission is used.
internal static class GuildWeekShopEvidence
{
    internal static object Read(CharStore store,MySqlConnection sql,GameSession actor,int id,string owner,Func<object> capture,bool repeatPaid=false)
    {
        const int Coin=490011648,Product=490001533,Price=60;
        void Need(bool valid,string label){if(!valid)throw new InvalidDataException("Guild week source: "+label);}
        void Sql(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
        JsonNode Snapshot()=>JsonSerializer.SerializeToNode(capture())!;
        CharRow Row()=>store.FindCharacter(id)??throw new InvalidDataException("Missing actual guild owner");
        GuildView View(DateTimeOffset at)=>store.GuildFor(Row(),at)??throw new InvalidDataException("Missing actual guild view");
        long Held(CharRow row,int item)=>CharStore.GetInventory(row).Where(v=>v.ItemId==item).Sum(v=>v.Count);
        long Revision(JsonNode snapshot)=>snapshot["Revision"]!.GetValue<long>();
        JsonNode Member(JsonNode snapshot)=>snapshot["Globals"]!["Guilds"]!["People"]![id.ToString()]!;
        var original=Row();var now=DateTimeOffset.UtcNow;
        Need(actor.Phase=="Town"&&actor.Account==owner&&actor.Selected?.Id==id&&original.AccountId==owner,"same owner returned");
        var initial=Snapshot();var initialMember=Member(initial);
        var initialView=View(now);var period=GuildCN.Period(now);
        Need(initialView.Character==id&&initialView.Group.Leader==id&&initialView.Members.Length==1&&initialView.Leader.AccountId==owner,"sole own guild");
        Need(initialMember["Week"]!.GetValue<int>()==period.Week&&initialView.Self.Week==period.Week&&initialView.Self.LastClear>0&&initialView.Self.Points is >0 and <=1000&&initialView.Group.Wins==1,"actual contribution ledger");
        Need(initialView.Self.Due==0&&initialView.Self.Monthly<GuildCN.MonthlyGoal&&initialView.Self.ElixirUntil==0&&initialView.Self.Timed==null&&Held(original,Coin)==0&&Held(original,Product)==0,"no starting coins or grants");
        Need(GuildCN.Offer(Product) is {Currency:Coin,Cost:Price,Limit:0,Output:0,Amount:0}&&!GuildCN.Timed(Product),"fixed source ordinary exchange");
        Need(JsonNode.DeepEquals(initial,Snapshot()),"original guild view is read only");
        var nextWeek=Enumerable.Range(1,7).Select(days=>now.AddDays(days)).First(at=>GuildCN.Period(at).Week>period.Week);
        var nextPeriod=GuildCN.Period(nextWeek);
        Need(nextPeriod.Week==period.Week+1&&GuildCN.Weekly(initialView.Self.Points)==300,"source calendar and weekly bracket");
        var cases=new List<object>();
        void Same(JsonNode before,JsonNode after,string label)=>Need(JsonNode.DeepEquals(before,after),label+" no persistence");
        void Saved(JsonNode before,JsonNode after,string label)
        {
            Need(Revision(after)==Revision(before)+1&&JsonNode.DeepEquals(before["Accounts"],after["Accounts"])&&JsonNode.DeepEquals(before["Documents"],after["Documents"]),label+" one world revision and unrelated tables");
            var b=before["Globals"]!.DeepClone().AsObject();var a=after["Globals"]!.DeepClone().AsObject();b.Remove("Guilds");a.Remove("Guilds");Need(JsonNode.DeepEquals(b,a),label+" unrelated globals");
            b=before["Characters"]!.AsArray()[0]!.AsObject();a=after["Characters"]!.AsArray()[0]!.AsObject();
            Need(before["Characters"]!.AsArray().Count==1&&after["Characters"]!.AsArray().Count==1&&b["Id"]!.GetValue<int>()==id&&a["Id"]!.GetValue<int>()==id&&a["AccountId"]!.GetValue<string>()==owner,label+" current physical row only");
        }
        GuildReply Action(string label,GuildAction action,DateTimeOffset at,bool success,int item=0,int quantity=1,bool fault=false,CharRow? stale=null)
        {
            WisdomFlow.Stage="guild-week-"+label;
            var prior=Snapshot();var expected=stale??Row();
            if(fault)Sql("CREATE TRIGGER guild_week_fault AFTER UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated guild week transaction'");
            GuildReply result;
            try{result=store.GuildDo(expected,action,at,value:item,quantity:quantity);}
            finally{if(fault)Sql("DROP TRIGGER guild_week_fault");}
            var after=Snapshot();Need(result.Ok==success,label+" exact outcome");
            if(success){Saved(prior,after,label);Need(result.Row==Row()&&result.Row.AccountId==owner&&result.Row.Id==id,label+" current returned row");}
            else{Same(prior,after,label);if(fault)Need(result.Message=="存档写入失败，未扣费或发放奖励，请稍后重试。",label+" original rollback response");}
            var current=Row();var view=View(at);Same(after,Snapshot(),label+" view");
            cases.Add(new{Label=label,Action=action.ToString(),Now=at.ToUnixTimeSeconds(),Item=item,Quantity=quantity,Success=success,Fault=fault,Stale=stale!=null,Before=prior,After=after,Row=current,Coins=Held(current,Coin),Product=Held(current,Product),Due=view.Self.Due,Week=view.Self.Week,Points=view.Self.Points,Result=result});
            return result;
        }
        Action("same-week-claim",GuildAction.Claim,now,false);
        Action("same-week-buy",GuildAction.Buy,now,false,Product);
        var beforeRoll=Snapshot();var accrued=View(nextWeek);
        Need(accrued.Self.Due==300&&accrued.Self.Points==0&&accrued.Self.Week==nextPeriod.Week&&accrued.Self.LastClear==initialView.Self.LastClear&&accrued.Self.Total==initialView.Self.Total&&accrued.Coins==0,"original read-only next-week accrual");
        Same(beforeRoll,Snapshot(),"weekly preview");
        Action("claim-rollback",GuildAction.Claim,nextWeek,false,fault:true);
        Need(Held(Row(),Coin)==0&&View(nextWeek).Self.Due==300,"claim rollback remains claimable");
        Action("claim",GuildAction.Claim,nextWeek,true);
        var claimed=Row();var claim=View(nextWeek);
        Need(Held(claimed,Coin)==300&&Held(claimed,Product)==0&&claim.Self.Due==0&&claim.Self.Points==0&&claim.Self.Week==nextPeriod.Week&&claim.Self.LastClear==initialView.Self.LastClear&&claim.Self.Total==initialView.Self.Total,"actual weekly coin claim");
        Need(Member(Snapshot())["Due"]!.GetValue<int>()==0&&Member(Snapshot())["Week"]!.GetValue<int>()==nextPeriod.Week,"durable claim receipt");
        Action("claim-repeat",GuildAction.Claim,nextWeek,false);
        Action("old-role-buy",GuildAction.Buy,nextWeek,false,Product,stale:original);
        Action("invalid-quantity",GuildAction.Buy,nextWeek,false,Product,0);
        Action("insufficient-coins",GuildAction.Buy,nextWeek,false,Product,6);
        Action("buy-rollback",GuildAction.Buy,nextWeek,false,Product,fault:true);
        Need(Held(Row(),Coin)==300&&Held(Row(),Product)==0,"buy rollback retained earned balance");
        var bought=Action("buy",GuildAction.Buy,nextWeek,true,Product);
        var final=Row();var finalView=View(nextWeek);
        Need(Held(final,Coin)==240&&Held(final,Product)==1&&bought.Slot>=0&&bought.Count==1&&CharStore.GetInventory(final).Any(v=>v.Slot==bought.Slot&&v.ItemId==Product&&v.Count==1),"actual paid single item placement");
        Need(finalView.Self.Due==0&&finalView.Self.LastClear==initialView.Self.LastClear&&finalView.Self.Total==initialView.Self.Total&&finalView.Group.Funds==initialView.Group.Funds&&finalView.Group.Crystals==initialView.Group.Crystals&&finalView.Group.Xp==initialView.Group.Xp&&finalView.Group.Wins==1&&CharStore.GetGold(final)==CharStore.GetGold(original),"no extra award or funds/gold movement");
        var beforeBag=CharStore.GetInventory(original).Where(v=>v.ItemId!=Coin&&v.ItemId!=Product).OrderBy(v=>v.Slot);
        var afterBag=CharStore.GetInventory(final).Where(v=>v.ItemId!=Coin&&v.ItemId!=Product).OrderBy(v=>v.Slot);
        Need(beforeBag.SequenceEqual(afterBag),"unrelated actual inventory unchanged");
        if(repeatPaid)
        {
            // The same original untimed unlimited product is a new paid
            // transaction each time. No asset or authorization is injected.
            for(int count=2;count<=5;count++)
            {
                var next=Action("buy-"+count,GuildAction.Buy,nextWeek,true,Product);
                Need(Held(Row(),Coin)==300-Price*count&&Held(Row(),Product)==count&&next.Slot==bought.Slot&&next.Count==count,"repeat commits another original cost");
                Need(JsonSerializer.Serialize(finalView.Self)==JsonSerializer.Serialize(View(nextWeek).Self)&&CharStore.GetGold(Row())==CharStore.GetGold(original),"repeat no extra award");
            }
            Action("depleted-buy",GuildAction.Buy,nextWeek,false,Product);
            Need(Revision(Snapshot())==Revision(initial)+6&&cases.Count==15,"claim and five paid saves");
        }
        else Need(cases.Count==10&&Revision(Snapshot())==Revision(initial)+2,"two successful atomic writes only");
        return new{StoreOnly=true,Before=initial,NextWeek=nextWeek.ToUnixTimeSeconds(),AccruedDue=accrued.Self.Due,OldWeek=period.Week,NewWeek=nextPeriod.Week,Cases=cases,After=Snapshot()};
    }
}
