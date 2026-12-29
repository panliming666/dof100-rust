using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeMythLightFd72Repairs
{
    internal static async Task<object[]> Read(Func<Task> setup, Func<CharStore> currentStore,
        Func<JsonObject> checkpoint, MethodInfo commit, int character, MySqlConnection sql)
    {
        const long item = 490023249;
        long[] materials = [3019,3020,3021,3022,3023,3027,3028,3030,3050,3051,3052,3053,3134,3135,3136,3137,3138,3139,3140,3141,3142,3143,3144,3145,3146,3147,3148,3149,3150,3151,3152,3153];
        if(materials.Length != 32 || materials.Any(value => CharStore.CategoryRange(value).Start != 121))
            throw new InvalidOperationException("Original legal material tab holdings required");
        string[] names = ["already-material","no-myth-light","old-consumable","old-quickbar","multiple-old-copies","merge-existing","source-lock-false","source-sort-lock","whole-count-no-partial","full-stack-new-slot","full-material-tab","full-material-tab-merge","all-material-slots-locked","expanded-material-tab","target-lock-false","clear-empty-target-attributes","role-save-failure","world-save-failure"];
        var planner = typeof(CharStore).GetMethod("PlanMythLight", BindingFlags.Static | BindingFlags.NonPublic)!;
        var cases = new List<object>();
        for(int variant = 0; variant < names.Length; variant++)
        {
            Console.WriteLine("MYTH_LIGHT_REPAIR_FD72_CASE " + names[variant]);
            await setup();
            var store = currentStore();
            var current = store.FindCharacter(character)!;
            var root = JsonNode.Parse(current.StateJson)!.AsObject();
            var bag = new List<(int Slot,long ItemId,long Count)> { (variant == 3 ? 3 : 65,item,3) };
            if(variant == 0) { bag.Clear(); bag.Add((121,item,3)); }
            if(variant == 1) { bag.Clear(); bag.Add((65,6002,7)); }
            if(variant == 4) bag.Add((66,item,5));
            if(variant == 5) bag.Add((121,item,5));
            if(variant == 6) root["inventory_locks"] = new JsonObject { ["65"] = false };
            if(variant == 7) root["sort_lock"] = new JsonObject { ["65"] = item };
            if(variant is 8 or 9) bag.Add((121,item,variant == 8 ? int.MaxValue - 1L : int.MaxValue));
            if(variant is 10 or 11 or 13)
            {
                foreach(long material in materials)
                    if(!CharStore.PlaceInBag(current,bag,material,1,out _))
                        throw new InvalidOperationException("Original full material placement rejected");
                if(variant == 11) bag[bag.FindIndex(value => value.Slot == 121)] = (121,item,1);
                if(variant == 13) root["inventory_expansion_stage"] = 1;
            }
            if(variant == 12)
            {
                var locks = new JsonObject();
                for(int slot = 121; slot <= 152; slot++) locks[slot.ToString()] = false;
                root["inventory_locks"] = locks;
            }
            if(variant == 14) root["inventory_locks"] = new JsonObject { ["121"] = false };
            if(variant == 15)
            {
                root["unsealed"] = new JsonObject { ["121"] = item };
                root["durability"] = new JsonObject { ["121"] = 7 };
                root["equipment_craft"] = new JsonObject { ["121"] = new JsonObject { ["Item"] = 14000, ["Upgrade"] = 3 } };
                root["change_ability"] = new JsonObject { ["121"] = new JsonArray(14000,1,2) };
            }
            bag.Add((363,3033,23));
            root["inventory"] = new JsonArray(bag.OrderBy(value => value.Slot)
                .Select(value => (JsonNode)new JsonArray(value.Slot,value.ItemId,value.Count)).ToArray());
            if(commit.Invoke(store,[current,root.ToJsonString(),60]) is not CharRow)
                throw new InvalidOperationException("Original legacy repair input save rejected");
            var input = store.FindCharacter(character)!;
            var before = checkpoint();
            long now = DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            string? plan = (string?)planner.Invoke(null,[input]);
            string? table = variant == 16 ? "cn100_characters" : variant == 17 ? "cn100_world" : null;
            if(table != null) new MySqlCommand("CREATE TRIGGER myth_repair_guard BEFORE UPDATE ON " + table + " FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='fixture'",sql).ExecuteNonQuery();
            CharRow? saved;
            try { saved = store.RepairMythLight(input); }
            finally { if(table != null) new MySqlCommand("DROP TRIGGER myth_repair_guard",sql).ExecuteNonQuery(); }
            var after = checkpoint();
            if(after["Revision"]!.GetValue<long>() != before["Revision"]!.GetValue<long>() + (saved != null ? 1 : 0) || saved == null && !JsonNode.DeepEquals(before,after))
                throw new InvalidOperationException("Original repair save boundary changed");
            cases.Add(new { Name = names[variant], Now = now, Input = JsonSerializer.SerializeToElement(input), Plan = plan,
                Before = before, After = after, Saved = saved != null, FaultTable = table, Returned = JsonSerializer.SerializeToElement(saved) });
        }
        Console.WriteLine("CSHARP_MYTH_LIGHT_REPAIR_FD72_PASS cases=18");
        return cases.ToArray();
    }
}
