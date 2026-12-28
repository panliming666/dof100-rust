// Read-only placement metadata from the fixed C# source for the exact
// previously exported ordinary 3146 ground catalog. No player, database,
// network, random loot generation or account data is used.
using System.Reflection;
using System.Security.Cryptography;
using System.Text.Json;
using FreshRoot;

internal static class StoryPickupCatalog
{
    private const string Pin = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
    private const string CombatPin = "97edc299ce7551ad778cb1262684b3f9e99745e0c58a50b80cd97c2156e0d4ab";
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
                root.GetProperty("Dungeon").GetInt32() == 3 &&
                root.GetProperty("Quest").GetInt32() == 3146 &&
                root.GetProperty("StoryDropsAllowed").GetBoolean() &&
                root.GetProperty("Levels").GetArrayLength() == 1);
            var level = root.GetProperty("Levels")[0];
            Need(level.GetProperty("Level").GetInt32() == 5);
            var observed = level.GetProperty("Items").EnumerateArray()
                .Select(item => new {
                    Item = item.GetProperty("Item").GetInt64(),
                    Durability = item.GetProperty("Durability").GetInt32()
                }).ToArray();
            Need(observed.Length == 202 && observed.All(item => item.Item > 0) &&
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

            phase = "private-output";
            using var target = new FileStream(Path.GetFullPath(args[1]), FileMode.CreateNew, FileAccess.Write, FileShare.None);
            JsonSerializer.Serialize(target, new {
                Schema = 1, SourceCommit = Pin, Dungeon = 3, Quest = 3146, Level = 5,
                CombatCatalogSha256 = CombatPin, Items = items
            });
            Console.WriteLine("CSHARP_STORY3146_PICKUP_CATALOG_PASS items=202");
            return 0;
        }
        catch
        {
            Console.Error.WriteLine("CSHARP_STORY3146_PICKUP_CATALOG_FAIL phase=" + phase);
            return 1;
        }
    }
}
