using FreshRoot;
using System.Collections;
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;

try
{
    Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
    if(args.Length!=2||args[0] is not ("--source" or "--store" or "--network"))throw new ArgumentException("Explicit component/store/network output required");
    string output=Path.GetFullPath(args[1]);Directory.CreateDirectory(Path.GetDirectoryName(output)!);
    if(args[0]=="--store"){await NativeCloneVisualStore.Read(output);return;}
    if(args[0]=="--network"){await NativeCloneVisualNetwork.Read(output);return;}
    var evidence=NativeCloneVisualOracle.Read(Path.GetDirectoryName(output)!);
    File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(evidence));
    Console.WriteLine($"CSHARP_CLONE_VISUAL_FD72_PASS getters={NativeCloneVisualOracle.Getters} exchanges={NativeCloneVisualOracle.Exchanges} scenes={NativeCloneVisualOracle.Scenes} mysql=false tcp=false");
}
catch(Exception error)
{
    Console.Error.WriteLine("CSHARP_CLONE_VISUAL_FD72_FAILURE type="+(error is TargetInvocationException invocation?invocation.InnerException?.GetType().Name:error.GetType().Name));
    Console.Error.WriteLine(error);Environment.ExitCode=1;
}

internal static class NativeCloneVisualOracle
{
    internal const string Source="fd72e69992bcdf9cf46257469944832420df8a28";
    internal static int Getters,Exchanges,Scenes;
    const BindingFlags Static=BindingFlags.Static|BindingFlags.NonPublic|BindingFlags.Public;
    static CharRow Row(int job,string state)=>new(1,"clone_component",0,"Clone",60,job,state);
    static string State(int part,long clone,long donor)=>$"{{\"unknown\":{{\"keep+\":\"外观<&\"}},\"worn_clone_visuals\":{{\"{part}\":[{clone},{donor}]}}}}";
    static string? Error(Exception error)=>(error is TargetInvocationException invocation?invocation.InnerException:error)?.GetType().Name;
    internal static object Read(string directory)
    {
        if(Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=Source)throw new InvalidDataException("Pinned clone source required");
        string client=Path.Combine(directory,"isolated-factory-client");Directory.CreateDirectory(client);
        SoloLogin.ConfigureRemoteClientDirectory(client);
        if(ModCatalog.Data.Kinds.Count!=0||ModCatalog.Data.Binding.Count!=0)throw new InvalidDataException("Original factory profile required");
        var data=typeof(AvatarCraftCatalog).GetField("Data",Static)!.GetValue(null)!;
        var catalog=data.GetType().GetProperty("Value")!.GetValue(data)!;
        var entries=(IDictionary)catalog.GetType().GetProperty("Entries")!.GetValue(catalog)!;
        var clones=new List<Clone>();
        foreach(DictionaryEntry pair in entries)
        {
            long item=Convert.ToInt64(pair.Key);var entry=(AvatarCraftCatalog.Entry)pair.Value!;
            if(entry.Part is <0 or >7||!entry.Name.Contains("克隆",StringComparison.Ordinal))continue;
            int jobs=0;for(int job=0;job<16;job++)if(AvatarCraftCatalog.Find(job,item)!=null)jobs|=1<<job;
            if(jobs!=0)clones.Add(new(item,entry.Part,jobs));
        }
        clones=clones.OrderBy(value=>value.Item).ToList();
        var lazy=typeof(GiftCatalog).GetField("Kinds",Static)!.GetValue(null)!;
        var kinds=(Dictionary<long,string>)lazy.GetType().GetProperty("Value")!.GetValue(lazy)!;
        var worn=kinds.Keys.Append(101600022L).Distinct().Select(item=>(Item:item,Part:CharStore.AvatarWornSlot(item)))
            .Where(value=>value.Part is >=0 and <8).OrderBy(value=>value.Item).ToArray();
        var ranges=new List<long[]>();
        foreach(var value in worn)
            if(ranges.Count>0&&ranges[^1][1]+1==value.Item&&ranges[^1][2]==value.Part)ranges[^1][1]=value.Item;
            else ranges.Add([value.Item,value.Item,value.Part]);
        var catalogEvidence=new{Schema=1,SourceCommit=Source,Profile="isolated-original-factory-no-mod-overrides",Clones=clones,WornRanges=ranges};
        var getters=new List<object>();var exchanges=new List<object>();var scenes=new List<object>();
        void Getter(string name,int job,int part,long item,string state)
        {
            uint? result=null;string? failure=null;try{result=CharStore.CloneVisual(Row(job,state),part,item);}catch(Exception error){failure=Error(error);}
            getters.Add(new{Name=name,Row=Row(job,state),Part=part,Worn=item,Result=result,Error=failure});
        }
        void Exchange(string name,int job,int part,long incoming,long outgoing,string before,string after)
        {
            string? result=null,failure=null;try{result=CharStore.ExchangeCloneVisual(Row(job,before),after,part,incoming,outgoing);}catch(Exception error){failure=Error(error);}
            exchanges.Add(new{Name=name,Before=Row(job,before),After=after,Part=part,Incoming=incoming,Outgoing=outgoing,Result=result,Error=failure});
        }
        long CloneFor(int job,int part,int index=0)=>clones.Where(value=>value.Part==part&&(value.Jobs&(1<<job))!=0).Select(value=>value.Item).Skip(index).First();
        long DonorFor(int job,int part)=>worn.First(value=>value.Part==part&&AvatarCraftCatalog.Find(job,value.Item) is {} entry&&!entry.Name.Contains("克隆",StringComparison.Ordinal)).Item;
        for(int job=0;job<16;job++)for(int part=0;part<8;part++)
        {
            long incoming=CloneFor(job,part),outgoing=DonorFor(job,part),second=CloneFor(job,part,1);
            string state=State(part,incoming,outgoing);
            Getter($"valid-{job}-{part}",job,part,incoming,state);
            Exchange($"ordinary-to-clone-{job}-{part}",job,part,incoming,outgoing,"{}","{\"unknown\":{\"keep+\":\"外观<&\"}}");
            Exchange($"clone-chain-{job}-{part}",job,part,second,incoming,state,state);
            Exchange($"clone-to-ordinary-{job}-{part}",job,part,outgoing,incoming,state,state);
        }
        for(int part=0;part<8;part++)
        {
            long clone=CloneFor(0,part),donor=DonorFor(0,part),other=CloneFor(1,part);
            string state=State(part,clone,donor);
            Getter($"mismatch-clone-{part}",0,part,clone,State(part,clone+1,donor));
            Getter($"wrong-donor-part-{part}",0,part,clone,State(part,clone,DonorFor(0,(part+1)%8)));
            Getter($"clone-as-donor-{part}",0,part,clone,State(part,clone,clone));
            Getter($"foreign-clone-as-donor-{part}",0,part,clone,State(part,clone,other));
            Exchange($"empty-target-{part}",0,part,clone,0,state,state);
            Exchange($"unequip-{part}",0,part,0,clone,state,state);
            Exchange($"preserve-other-part-{part}",0,part,0,clone,state,
                $"{{\"unknown\":7,\"worn_clone_visuals\":{{\"{part}\":[{clone},{donor}],\"other\":{{\"keep\":9}}}}}}");
        }
        long c=CloneFor(0,0),d=DonorFor(0,0);
        foreach(var shape in new Dictionary<string,string>{
            ["missing"]="{}",["null-root"]="null",["array-root"]="[\"worn_clone_visuals\"]",["bad-json"]="worn_clone_visuals",
            ["null-map"]="{\"worn_clone_visuals\":null}",["array-map"]="{\"worn_clone_visuals\":[]}",
            ["pair-empty"]="{\"worn_clone_visuals\":{\"0\":[]}}",["pair-extra"]=$"{{\"worn_clone_visuals\":{{\"0\":[{c},{d},1]}}}}",
            ["source-string"]=$"{{\"worn_clone_visuals\":{{\"0\":[\"{c}\",{d}]}}}}",["source-float"]=$"{{\"worn_clone_visuals\":{{\"0\":[{c}.0,{d}]}}}}",
            ["source-bool"]=$"{{\"worn_clone_visuals\":{{\"0\":[true,{d}]}}}}",["source-null"]=$"{{\"worn_clone_visuals\":{{\"0\":[null,{d}]}}}}",
            ["donor-string"]=$"{{\"worn_clone_visuals\":{{\"0\":[{c},\"{d}\"]}}}}",["donor-float"]=$"{{\"worn_clone_visuals\":{{\"0\":[{c},{d}.0]}}}}",
            ["donor-zero"]=State(0,c,0),["donor-negative"]=State(0,c,-1),["donor-max"]=State(0,c,uint.MaxValue),
            ["donor-overflow"]=State(0,c,(long)uint.MaxValue+1),["donor-unknown"]=State(0,c,123),
            ["escaped-key"]=State(0,c,d).Replace("worn_clone_visuals","worn_clone_visu\\u0061ls"),
            ["literal-in-value"]=$"{{\"unknown\":\"worn_clone_visuals\",\"worn_clone_visu\\u0061ls\":{{\"0\":[{c},{d}]}}}}"
        })Getter(shape.Key,0,0,c,shape.Value);
        foreach(int job in new[]{16,255})Getter($"unsupported-job-{job}",job,0,c,State(0,c,d));
        foreach(int part in new[]{-1,8,int.MaxValue})
        {
            Getter($"invalid-part-{part}",0,part,c,"worn_clone_visuals");
            Exchange($"invalid-part-{part}",0,part,c,d,"worn_clone_visuals","not-json");
        }
        Getter("non-clone-before-parse",0,0,d,"worn_clone_visuals");
        Getter("no-literal-before-parse",0,0,c,"bad-json");
        Exchange("no-donor-no-literal-exact",0,0,c,0,"bad-json"," { \"keep\": 1 } ");
        Exchange("no-donor-escaped-field-exact",0,0,c,0,"{}",State(0,c,d).Replace("worn_clone_visuals","worn_clone_visu\\u0061ls"));
        Exchange("overwrite-wrong-map",0,0,c,d,"{}","{\"worn_clone_visuals\":42,\"unknown\":8}");
        Exchange("clear-wrong-map",0,0,0,c,"{}","{\"worn_clone_visuals\":42,\"unknown\":8}");
        Exchange("parse-before-outgoing-clone",0,0,c,c,"worn_clone_visuals","{}");
        Exchange("parse-after-positive-donor",0,0,c,d,"{}","null");
        Exchange("parse-after-clear",0,0,0,c,"{}","[\"worn_clone_visuals\"]");
        var fill=typeof(GameServer).GetMethod("FillTownAvatarSummary",Static)!;
        for(int variant=0;variant<12;variant++)
        {
            var root=new JsonObject();var all=new JsonObject();var equipment=new JsonArray();var wornAvatars=new JsonArray();var tints=new JsonObject();
            for(int part=0;part<8;part++)if(variant>=8||variant==part)
            {
                long item=CloneFor(0,part);equipment.Add(new JsonArray(part,item));wornAvatars.Add(new JsonArray(part,item,0,0,0));
                all[part.ToString()]=new JsonArray(item,DonorFor(0,part));
                if(variant==9||variant==11)tints[(CharStore.WornTint+part).ToString()]=new JsonObject{["Item"]=item,["Period"]=0,["PurchasedAt"]=0,["Color"]=part+1};
            }
            root["equipment"]=equipment;root["worn_avatars"]=wornAvatars;root["worn_clone_visuals"]=all;root["avatar_dyes"]=tints;
            if(variant==10)all["0"]=new JsonArray(CloneFor(0,0),DonorFor(0,1));
            if(variant==11)equipment.Add(new JsonArray(9,GiftCatalog.PureBloodAura));
            var row=Row(0,root.ToJsonString());var beforeRoot=root.DeepClone().AsObject();beforeRoot.Remove("worn_clone_visuals");
            var template=S100LogBytes.TownUserInfo637.ToArray();
            byte[] before=(byte[])fill.Invoke(null,[template.ToArray(),new GameSession{Selected=row with{StateJson=beforeRoot.ToJsonString()}}])!;
            byte[] after=(byte[])fill.Invoke(null,[template.ToArray(),new GameSession{Selected=row}])!;
            byte[] colored=AvatarTintRows.Scene(after.ToArray(),row);
            var avatars=CharStore.GetEquipment(row).Where(value=>value.EquipSlot is >=0 and <=11)
                .ToDictionary(value=>value.EquipSlot,value=>value.ItemId);
            foreach(var value in CharStore.GetWornAvatars(row))avatars[value.Slot]=(uint)value.ItemId;
            scenes.Add(new{Name=$"scene-{variant}",Row=row,Avatars=avatars,Before=before,After=after,Colored=colored});
        }
        Getters=getters.Count;Exchanges=exchanges.Count;Scenes=scenes.Count;
        return new{Schema=1,SourceCommit=Source,Catalog=catalogEvidence,Getters=getters,Exchanges=exchanges,Scenes=scenes};
    }
    internal sealed record Clone(long Item,int Part,int Jobs);
}
