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
        uint book=System.Text.Json.JsonSerializer.SerializeToElement(NativeSelectionMetadata.Read()).GetProperty("StoryQuests")[0].GetUInt32();
        var extraTargets=new (string Stage,int Variant,string Predicate,bool WorldFault)[]{
            ("DenseOre",8,$"JSON_CONTAINS({State("OLD","inventory")},'[[3,490023247,2]]')=1 AND JSON_CONTAINS({State("NEW","inventory")},'[[121,490023247,2]]')=1",false),
            ("Medals",9,$"{State("OLD","medal_inventory")} IS NULL AND {State("NEW","medal_inventory")} IS NOT NULL",false),
            ("SharedQuestCompleted",14,$"JSON_CONTAINS({State("NEW","completed_quests")},'3100')=1 AND COALESCE(JSON_CONTAINS({State("OLD","completed_quests")},'3100'),0)=0",false),
            ("SharedQuestBooks",15,$"JSON_CONTAINS({State("NEW","story_books")},'{book}')=1 AND COALESCE(JSON_CONTAINS({State("OLD","story_books")},'{book}'),0)=0",false),
            ("AdventureLogin",0,"JSON_EXTRACT(NEW.globals_json,'$.AdventureAccounts.tcp_account.LoginDay')<>JSON_EXTRACT(OLD.globals_json,'$.AdventureAccounts.tcp_account.LoginDay')",true),
            ("ChallengeRoster",0,"JSON_UNQUOTE(JSON_EXTRACT(OLD.globals_json,'$.AdventureAccounts.tcp_account.ChallengeState'))='' AND CHAR_LENGTH(JSON_UNQUOTE(JSON_EXTRACT(NEW.globals_json,'$.AdventureAccounts.tcp_account.ChallengeState')))>0",true),
            ("GuildSave",0,"NOT (JSON_EXTRACT(NEW.globals_json,'$.Guilds') <=> JSON_EXTRACT(OLD.globals_json,'$.Guilds'))",true)
        };
        var extraTcpCases=new List<object>();
        foreach(var target in extraTargets)extraTcpCases.Add(await NativeSelectionFaultTcpOracle.Read(connection,log,output,prototype,target.Stage,target.Variant,target.Predicate,worldFault:target.WorldFault));
        var remainingTcpCases=new List<object>();
        remainingTcpCases.Add(await NativeSelectionFaultTcpOracle.Read(connection,log,output,prototype,"Perks",0,$"{State("OLD","gm_room_fatigue")} IS NULL AND {State("NEW","gm_room_fatigue")} IS NOT NULL"));
        remainingTcpCases.Add(await NativeSelectionFaultTcpOracle.Read(connection,log,output,prototype,"LegacyFragments",0,$"JSON_CONTAINS({State("OLD","inventory")},'[[121,490017334,2]]')=1 AND COALESCE(JSON_CONTAINS({State("NEW","inventory")},'[[121,490017334,2]]'),0)=0"));
        remainingTcpCases.Add(await NativeSelectionFaultTcpOracle.Read(connection,log,output,prototype,"GraveDocument",0,"grave account due removed from auction-mailbox",rejectDocument:true));
        Console.WriteLine($"CSHARP_SELECTION_FAILURES_SOURCE_PASS cases={cases.Count} failure=SQL-trigger path=actual-full-C4 attempts=field-specific");
        return new{SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Cases=cases,TcpCases=tcpCases,ExtraTcpCases=extraTcpCases,RemainingTcpCases=remainingTcpCases};
    }
}
