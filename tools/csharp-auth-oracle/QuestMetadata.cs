using System.Reflection;
using FreshRoot;

// Original merged quest rows and immutable dependency indexes.
internal static class NativeQuestMetadata
{
    private const BindingFlags Fields=BindingFlags.Static|BindingFlags.NonPublic;
    private static object Field(Type type,string name)=>type.GetField(name,Fields)!.GetValue(null)!;
    private static object Lazy(Type type,string name){var value=Field(type,name);return value.GetType().GetProperty("Value")!.GetValue(value)!;}
    internal static object Read()
    {
        var data=Lazy(typeof(EpicQuests),"Data");
        var clears=data.GetType().GetProperty("QuestClears")!.GetValue(data)!;
        return new{Schema=1,Source="panliming666/dof100",Branch="dev",Commit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",
            Rows=Lazy(typeof(QuestCatalog),"Quests"),Clears=clears,Daily=Lazy(typeof(EpicQuests),"DailyByQuest"),TitleHistory=Field(typeof(TitleBook),"History")};
    }
}
