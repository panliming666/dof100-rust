using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

internal static class NativeSelectedProfilesFd72
{
    internal static object[] Read(CharRow prototype)
    {
        if(CharStore.StarterEquipmentForJob(prototype.Job).Any(row => row.ItemId == 10000))
            throw new InvalidOperationException("A genuine nonstarter projection input required");
        var output = new List<object>();
        foreach(string variant in new[] { "original-equipment", "empty-equipment", "nonstarter-equipment" })
        {
            var state = JsonNode.Parse(prototype.StateJson)!.AsObject();
            state["skills"] = new JsonArray();
            if(variant == "empty-equipment") state["equipment"] = new JsonArray();
            if(variant == "nonstarter-equipment") state["equipment"] = new JsonArray(new JsonArray(11,10000));
            var row = prototype with { StateJson = state.ToJsonString() };
            var body = GameServer.SelectedActorProfile(row,Array.Empty<(int,int)>(),7);
            // These are the exact two wrapper writes after SelectedActorProfile.
            body[3] = 99; body[4] = 14;
            BitConverter.GetBytes(checked((ushort)row.Id)).CopyTo(body,26);
            output.Add(new { Name = variant, Row = JsonSerializer.SerializeToElement(row), AdventureLevel = 7, Body = body });
        }
        Console.WriteLine("CSHARP_SELECTED_EQUIPMENT_FD72_PASS cases=3");
        return output.ToArray();
    }
}
