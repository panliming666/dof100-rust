// Read-only placement metadata from the fixed C# source for the exact
// previously exported ordinary 3147 ground catalog. No player, database,
// network, random loot generation or account data is used.
using System.Reflection;
using System.Security.Cryptography;
using System.Text.Json;
using FreshRoot;

internal static class StoryPickupCatalog
{
    private const string Pin = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
    private const string CombatPin = "cb82a2138d8ba1885fc6952329947cb4b7a81daf97ef7549ddb6d553816f1ee7";
    private const BindingFlags StaticPrivate = BindingFlags.Static | BindingFlags.NonPublic;

    private static void Need(bool value)
    {
        if (!value) throw new InvalidDataException();
    }

    public static int Main(string[] args)
    {
        string phase = "source-pin";
        try
        {
            Need(args.Length == 2 && Environment.GetEnvironmentVariable("SOURCE_COMMIT") == Pin);
            phase = "combat-catalog-pin";
            byte[] raw = File.ReadAllBytes(Path.GetFullPath(args[0]));
            Need(Convert.ToHexString(SHA256.HashData(raw)).ToLowerInvariant() == CombatPin);
            using var document = JsonDocument.Parse(raw);
            var root = document.RootElement;
            Need(root.GetProperty("Schema").GetInt32() == 1 &&
                root.GetProperty("SourceCommit").GetString() == Pin &&
                root.GetProperty("Dungeon").GetInt32() == 6 &&
                root.GetProperty("Quest").GetInt32() == 3147 &&
                root.GetProperty("StoryDropsAllowed").GetBoolean() &&
                root.GetProperty("Levels").GetArrayLength() == 1);
            var level = root.GetProperty("Levels")[0];
            Need(level.GetProperty("Level").GetInt32() == 8);
            var observed = level.GetProperty("Items").EnumerateArray()
                .Select(item => new {
                    Item = item.GetProperty("Item").GetInt64(),
                    Durability = item.GetProperty("Durability").GetInt32()
                }).ToArray();
            Need(observed.Length == 279 && observed.All(item => item.Item > 0) &&
                observed.Select(item => item.Item).Distinct().Count() == observed.Length);

            phase = "source-placement-rules";
            var capacity = typeof(CharStore).GetMethod("StackCapacity", StaticPrivate)!;
            var voucher = typeof(CharStore).GetMethod("VoucherDays", StaticPrivate)!;
            var shared = typeof(CharStore).GetMethod("SharedStone", StaticPrivate)!;
            var items = observed.OrderBy(item => item.Item).Select(observation => {
                long item = observation.Item;
                var category = CharStore.CategoryRange(item);
                var result = new {
                    Item = item, Equipment = DungeonRewards.IsEquipment(item),
                    Start = category.Start, End = category.End,
                    Rarity = EquipmentMetadata.Rarity(item), WornSlot = EquipmentMetadata.WornSlot(item),
                    Durability = RepairCatalog.MaxDurability(checked((int)item)),
                    StackCapacity = (long)capacity.Invoke(null, [item])!,
                    SeparateCopies = CharStore.SeparateCopies(item),
                    VoucherDays = (int)voucher.Invoke(null, [item])!,
                    SharedStone = (bool)shared.Invoke(null, [item])!
                };
                Need(result.Durability == observation.Durability);
                return result;
            }).ToArray();

            // The original StoryVolume source rule uses elapsed days,
            // not a service-day boundary. Do not invent a duration.
            phase = "source-period-rules";
            Need(items.Count(item => item.VoucherDays == 14) == 8 &&
                items.All(item => item.VoucherDays is 0 or 14 &&
                    !item.SharedStone && item.Rarity != 7 &&
                    (item.VoucherDays == 0 || item.SeparateCopies)));
            phase = "private-output";
            using var target = new FileStream(Path.GetFullPath(args[1]), FileMode.CreateNew, FileAccess.Write, FileShare.None);
            JsonSerializer.Serialize(target, new {
                Schema = 1, SourceCommit = Pin, Dungeon = 6, Quest = 3147, Level = 8,
                CombatCatalogSha256 = CombatPin, Items = items
            });
            Console.WriteLine("CSHARP_STORY3147_PICKUP_CATALOG_PASS items=279 timed14=8");
            return 0;
        }
        catch
        {
            Console.Error.WriteLine("CSHARP_STORY3147_PICKUP_CATALOG_FAIL phase=" + phase);
            return 1;
        }
    }
}
