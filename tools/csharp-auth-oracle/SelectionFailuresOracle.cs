using FreshRoot;

internal static class NativeSelectionFailuresOracle
{
    private static string State(string side,string path)=>$"JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT({side}.snapshot_json,'$.StateJson')),'$.{path}')";
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype)
    {
        string oldEquipment=State("OLD","equipment"),newEquipment=State("NEW","equipment");
        string oldSkills=State("OLD","skills"),newSkills=State("NEW","skills");
        string oldAccepted=State("OLD","accepted_quests"),newAccepted=State("NEW","accepted_quests");
        string oldCompleted=State("OLD","completed_quests"),newCompleted=State("NEW","completed_quests");
        var targets=new (string Stage,int Variant,string Predicate)[]{
            ("Starter",2,$"{oldEquipment} IS NULL AND {newEquipment} IS NOT NULL"),
            ("Level",3,"JSON_EXTRACT(NEW.snapshot_json,'$.Level')<>JSON_EXTRACT(OLD.snapshot_json,'$.Level')"),
            ("Growth",13,$"{newSkills}<>{oldSkills}"),
            ("Guide",4,$"JSON_UNQUOTE({State("NEW","quest_reward_receipts.\"6404\"")})='true' AND COALESCE(JSON_UNQUOTE({State("OLD","quest_reward_receipts.\"6404\"")})='true',false)=false"),
            ("AcceptedAppend",5,$"JSON_LENGTH({newAccepted})>JSON_LENGTH({oldAccepted})"),
            ("AcceptedRetain",5,$"JSON_LENGTH({newAccepted})<JSON_LENGTH({oldAccepted})"),
            ("Hunt:3458",6,$"JSON_CONTAINS({newCompleted},'3472')=1 AND JSON_CONTAINS({oldCompleted},'3472')=0"),
            ("Avatar",7,$"{State("NEW","avatar_inventory")}<>{State("OLD","avatar_inventory")}"),
            ("DailyFatigue",1,$"{State("NEW","fatigue_day")}<>{State("OLD","fatigue_day")}"),
            ("Mail",0,$"JSON_UNQUOTE({State("NEW","level100_highest_mail_sent")})='true' AND COALESCE(JSON_UNQUOTE({State("OLD","level100_highest_mail_sent")})='true',false)=false"),
        };
        var cases=new List<object>();
        foreach(var target in targets)cases.Add(new{target.Stage,target.Variant,SqlTriggerPredicate=target.Predicate,Case=await NativeSelectionPacketsOracle.ReadCase(connection,log,output,prototype,target.Variant,target.Predicate,freshHighest:target.Stage=="Mail")});
        cases.Add(new{Stage="MailDocument",Variant=0,SqlTriggerPredicate="auction-mailbox document UPDATE rejected",Case=await NativeSelectionPacketsOracle.ReadCase(connection,log,output,prototype,0,freshHighest:true,rejectHighestDocument:true)});
        var tcpCases=new List<object>();
        foreach(var target in targets)tcpCases.Add(await NativeSelectionFaultTcpOracle.Read(connection,log,output,prototype,target.Stage,target.Variant,target.Predicate,freshHighest:target.Stage=="Mail"));
        tcpCases.Add(await NativeSelectionFaultTcpOracle.Read(connection,log,output,prototype,"MailDocument",0,"auction-mailbox document UPDATE rejected",freshHighest:true,rejectDocument:true));
        Console.WriteLine($"CSHARP_SELECTION_FAILURES_SOURCE_PASS cases={cases.Count} failure=SQL-trigger path=actual-full-C4 attempts=field-specific");
        return new{SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Cases=cases,TcpCases=tcpCases};
    }
}
