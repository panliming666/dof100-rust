using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class NativeForestTitleSourceOracle
{
    private const BindingFlags Private = BindingFlags.Instance | BindingFlags.NonPublic;
    private const string SourceCommit = "c1a8d2be81b08db83ca07f8595bc9188253f1f09";
    private sealed record Spec(string Name, long Item = 490710745, byte List = 0, ushort Target = 9, uint Gear = 400330435,
        int Count = 2, ushort Source = 65, int Context = 0, bool Fault = false, string Ready = "none", bool Repeat = false,
        ushort Opcode = 272, string Shape = "normal", int SendAt = 0);
    private sealed class ForestSendStream(int failure) : MemoryStream
    {
        internal Action<byte[]>? BeforeWrite;
        internal int Attempts;
        private void Record(ReadOnlySpan<byte> bytes)
        {
            Attempts++; BeforeWrite?.Invoke(bytes.ToArray());
            if (Attempts == failure) throw new IOException("fixture title publication failure");
            base.Write(bytes);
        }
        public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer, CancellationToken token = default)
        {
            try { Record(buffer.Span); return ValueTask.CompletedTask; }
            catch (IOException error) { return ValueTask.FromException(error); }
        }
        public override Task WriteAsync(byte[] buffer, int offset, int count, CancellationToken token)
        {
            try { Record(buffer.AsSpan(offset, count)); return Task.CompletedTask; }
            catch (IOException error) { return Task.FromException(error); }
        }
    }
    private static byte[] Body(Spec spec)
    {
        if (spec.Opcode == 44)
        {
            uint code = spec.Shape == "zero-code" ? 0 : spec.Shape == "mismatch" ? (uint)spec.Item + 1 : (uint)spec.Item;
            var body = BitConverter.GetBytes(spec.Source).Concat(new byte[] { spec.List }).Concat(BitConverter.GetBytes(777u))
                .Concat(BitConverter.GetBytes(code)).Concat(new byte[4]).ToArray();
            return spec.Shape == "compact" ? [..body.AsSpan(0, 2), ..body.AsSpan(3, 8)] : body;
        }
        var result = new byte[10]; result[0] = spec.Shape == "wrong-first" ? (byte)1 : (byte)0;
        BitConverter.GetBytes(spec.Source).CopyTo(result, 1); result[3] = spec.List; BitConverter.GetBytes(spec.Target).CopyTo(result, 4);
        if (spec.Shape == "nonzero-context") result[6] = 1;
        return spec.Shape == "short" ? result[..9] : result;
    }
    private static JsonElement Read(MySqlConnection db, string sql)
    {
        using var command = new MySqlCommand(sql, db); return JsonSerializer.Deserialize<JsonElement>((string)command.ExecuteScalar()!);
    }
    private static long Revision(MySqlConnection db)
    {
        using var command = new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1", db); return Convert.ToInt64(command.ExecuteScalar());
    }
    private static void Sql(MySqlConnection db, string sql) { using var command = new MySqlCommand(sql, db); command.ExecuteNonQuery(); }
    private static JsonElement[] Rows(MySqlConnection db)
    {
        using var command = new MySqlCommand("SELECT snapshot_json FROM cn100_characters ORDER BY slot_value,character_id", db);
        using var reader = command.ExecuteReader(); var rows = new List<JsonElement>();
        while (reader.Read()) rows.Add(JsonSerializer.Deserialize<JsonElement>(reader.GetString(0))); return rows.ToArray();
    }
    internal static async Task Run(string outputPath)
    {
        Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
        if (Environment.GetEnvironmentVariable("SOURCE_COMMIT") != SourceCommit) throw new InvalidDataException("Source commitment");
        string rustCommit = Environment.GetEnvironmentVariable("RUST_COMMIT") ?? "";
        if (!Regex.IsMatch(rustCommit, "^[a-f0-9]{40}$")) throw new InvalidDataException("Rust commitment");
        var options = new MySqlConnectionStringBuilder(Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION"));
        string fixtureUser = Environment.GetEnvironmentVariable("RUST_FOREST_TITLE_SQL_USER") ?? "cn100_audit";
        if (fixtureUser != "cn100_audit" && !Regex.IsMatch(fixtureUser, "^cn100_forest_[0-9a-f]{12}$")) throw new InvalidDataException("Title fixture user");
        if (options.Server != "127.0.0.1" || options.Port != 33360 || options.UserID != fixtureUser ||
            !Regex.IsMatch(options.Database, "^dnf100_forest_source_[0-9]+$") || string.IsNullOrEmpty(options.Password))
            throw new InvalidOperationException("Isolated title-bead source fixture required");
        string output = Path.GetFullPath(outputPath); Directory.CreateDirectory(Path.GetDirectoryName(output)!);
        var log = new FileLog(Path.Combine(Path.GetDirectoryName(output)!, "forest-source-log"));
        var config = new AppConfig(); CharStore.InitializeMySql(config);
        var store = new CharStore(config, log, Path.Combine(Path.GetDirectoryName(output)!, "forest-source-world"));
        if (store.Counts() != (0, 0) || !store.CreateAccount("forest_account", FixtureCredentials.LoginSecret)) throw new InvalidDataException("Title seed");
        var primary = store.CreateCharacter("forest_account", "ForestA", 0, 0, 0)!;
        var sibling = store.CreateCharacter("forest_account", "ForestB", 0, 1, 0)!;
        using var db = new MySqlConnection(options.ConnectionString); db.Open();
        var account = Read(db, "SELECT snapshot_json FROM cn100_accounts");
        var commit = typeof(CharStore).GetMethod("CommitCharacterState", Private, null, [typeof(CharRow), typeof(string)], null)!;
        var core = typeof(GameServer).GetMethod("DispatchCoreAsync", Private)!;
        var register = typeof(GameServer).GetMethod("RegisterOnline", Private)!;
        var unregister = typeof(GameServer).GetMethod("UnregisterOnline", Private)!;
        var items = Enumerable.Range(0,63).Select(index=>490710745L+index).Concat(new[]{490710840L,490710841L}).ToArray();
        var specs = items.Select((item,index)=>new Spec("bag-"+index,Item:item)).ToList();
        specs.AddRange(items.Select((item,index)=>new Spec("worn-"+index,Item:item,List:3,Target:13,Gear:index%2==0?400330435u:400330436u)));
        specs.AddRange(new Spec[] {
            new("second-title", Gear:400330436), new("source-before-target", Shape:"source-first"), new("worn-first", List:3, Target:13),
            new("worn-last", Item:490710841, List:3, Target:13, Gear:400330436),
            new("last-copy", Count:1), new("worn-last-copy", List:3, Target:13, Count:1),
            new("repeat-same-card", Item:490710841, Repeat:true),
            new("locked-source", Context:1), new("locked-target", Context:2), new("soul-type", Context:3),
            new("future-growth", Context:4), new("expired-growth", Context:5), new("replace-old-card", Context:6),
            new("replace-old-title", Context:7), new("wrong-title", Gear:400330434), new("stacked-target", Context:8),
            new("duplicate-source", Context:9), new("wrong-source-tab", Source:121), new("wrong-target-slot", Target:8),
            new("reserved-context", Shape:"nonzero-context"), new("unselected", Context:10), new("retired", Context:11),
            new("dungeon", Context:12), new("wrong-list", List:7), new("future-cooldown", Ready:"future"),
            new("equal-cooldown", Ready:"equal"), new("past-cooldown", Ready:"past"), new("empty-source", Count:0),
            new("short", Shape:"short"), new("wrong-first", Shape:"wrong-first"), new("save-failure", Fault:true),
            new("stale-raw", Context:13), new("positive-fixed", Context:14), new("stale-fixed-same-count", Context:15),
            new("pet-fallback", Item:10006118, List:7, Target:0, Context:16),
            new("open-long", Opcode:44), new("open-last-copy", Opcode:44, Count:1), new("open-zero-code", Opcode:44, Shape:"zero-code"),
            new("open-compact", Opcode:44, Shape:"compact"), new("open-locked-long", Opcode:44, Context:1),
            new("open-locked-compact", Opcode:44, Context:1, Shape:"compact"), new("open-dungeon", Opcode:44, Context:12),
            new("open-unselected", Opcode:44, Context:10), new("open-mismatch", Opcode:44, Shape:"mismatch"),
            new("open-wrong-list", Opcode:44, List:7),
            new("same-card-with-old-title", Context:17), new("different-card", Context:18),
            new("missing-craft", Context:19), new("instance-metadata", Context:20)
        });
        foreach (int context in new[] { 0, 14 })
        {
            specs.AddRange(Enumerable.Range(1, 3).Select(failure => new Spec("publish-bag", Context:context, SendAt:failure)));
            specs.AddRange(Enumerable.Range(1, 4).Select(failure => new Spec("publish-worn", List:3, Target:13, Context:context, SendAt:failure)));
            specs.AddRange(Enumerable.Range(1, 2).Select(failure => new Spec("publish-open", Context:context, Opcode:44, SendAt:failure)));
        }
        var cases = new List<object>(); var publications = new List<object>();
        foreach (var spec in specs)
        {
            var actual = store.FindCharacter(primary.Id)!; var state = JsonNode.Parse(actual.StateJson)!.AsObject();
            state["inventory"] = new JsonArray(); var bag = state["inventory"]!.AsArray();
            if (spec.List != 3 && spec.Context != 16) bag.Add(new JsonArray(spec.Target, spec.Gear, spec.Context == 8 ? 2 : 1));
            if (spec.Count > 0) bag.Add(new JsonArray(spec.Source, spec.Item, spec.Count));
            if (spec.Shape == "source-first") { var source = bag[1]!.DeepClone(); bag.RemoveAt(1); bag.Insert(0, source); }
            if (spec.Context == 9) bag.Add(new JsonArray(spec.Source, spec.Item, 1));
            state["equipment"] = spec.List == 3 ? new JsonArray(new JsonArray(17, spec.Gear)) : new JsonArray();
            state["pet_inventory"] = spec.Context == 16 ? JsonSerializer.SerializeToNode(new PetItem[] { new(0, 63001, 1001, "pet") }) : new JsonArray();
            state["accepted_quests"] = new JsonArray(); state["tutorial_finished"] = true; state["inventory_expansion_stage"] = 0;
            foreach (string field in new[] { "equipment_lock", "inventory_locks", "sort_lock", "unsealed", "durability", "equipment_craft", "adventure_item_expiry" }) state.Remove(field);
            int key = spec.List == 3 ? 65553 : spec.Target;
            state["equipment_craft"] = new JsonObject { [key.ToString()] = new JsonObject { ["Item"] = spec.Gear, ["Type"] = spec.Context == 3 ? 128 : 0,
                ["UnknownForestField"] = 123, ["EnchantCard"] = spec.Context is 6 or 18 ? 490706081 : 0,
                ["EnchantStage"] = 3, ["TitleTable"] = 10001, ["TitleOption"] = 17 } };
            if (spec.Context == 17) state["equipment_craft"]![key.ToString()]!["EnchantCard"] = DirectBeads.Find(spec.Item)!.Card;
            if (spec.Context == 19) state.Remove("equipment_craft");
            if (spec.Context == 20)
            {
                state["equipment_craft"]![key.ToString()]!["Type"] = 2;
                state["equipment_craft"]![key.ToString()]!["Value"] = 99;
                state["equipment_craft"]![key.ToString()]!["Upgrade"] = 11;
                state["equipment_craft"]![key.ToString()]!["Quality"] = 123;
                state["equipment_craft"]![key.ToString()]!["Gems"] = "0011223344556677";
                state["equipment_craft"]![key.ToString()]!["Myth"] = "0011223344";
                state["durability"] = new JsonObject { [key.ToString()]=31 };
                state["unsealed"] = new JsonObject { [key.ToString()]=new JsonObject { ["count"]=1,["ids"]=new JsonArray(1),["w1"]=new JsonArray(2),["w2"]=new JsonArray(3) } };
                state["change_ability"] = new JsonObject { [key.ToString()]=new JsonArray(spec.Gear,123456) };
            }
            if (spec.Context is 4 or 5) state["equipment_craft"]![key.ToString()]!["GrowthUntil"] = DateTimeOffset.UtcNow.ToUnixTimeSeconds() + (spec.Context == 4 ? 60000 : -60000);
            if (spec.Context == 7) { state["equipment_craft"]![key.ToString()]!["TitleTable"] = 65535; state["equipment_craft"]![key.ToString()]!["TitleOption"] = 65535; }
            if (spec.Context is 1 or 2) state["sort_lock"] = new JsonObject { [(spec.Context == 1 ? (int)spec.Source : key).ToString()] = false };
            if (spec.Context is 14 or 15) bag.Add(new JsonArray(363, 3033, 23));
            var selected = (CharRow)(commit.Invoke(store, [actual, state.ToJsonString()]) ?? throw new InvalidDataException("Title fixture seed"));
            var game = new GameServer(config, store, log, new AuthPending()); using var stream = new ForestSendStream(spec.SendAt);
            var session = new GameSession { Authed = true, Account = selected.AccountId, Selected = spec.Context == 10 ? null : selected,
                Roster = store.ListCharacters(selected.AccountId), Phase = spec.Context == 12 ? "Dungeon" : "Town", Town = 38, Area = 1,
                Stream = stream, Perks = SoloPerks.Legacy, GamePort = 10019, IsLoopback = true };
            if (spec.Context is not (10 or 11)) register.Invoke(game, [session]);
            if (spec.Context == 13)
            {
                var root = JsonNode.Parse(selected.StateJson)!.AsObject(); root["gold"] = CharStore.GetGold(selected) + 1;
                if (commit.Invoke(store, [selected, root.ToJsonString()]) == null) throw new InvalidDataException("Title stale raw seed");
            }
            if (spec.Context == 15)
            {
                foreach (long count in new[] { 24L, 23L })
                {
                    var peer = store.FindCharacter(sibling.Id)!; var root = JsonNode.Parse(peer.StateJson)!.AsObject();
                    root["inventory"] = new JsonArray(new JsonArray(363, 3033, count));
                    if (commit.Invoke(store, [peer, root.ToJsonString()]) == null) throw new InvalidDataException("Title same-count authority seed");
                }
                if (store.FindCharacter(primary.Id)!.StateJson != selected.StateJson || store.FindCharacter(primary.Id)!.FixedMaterialRevision == selected.FixedMaterialRevision)
                    throw new InvalidDataException("Title stale hidden authority not established");
            }
            async Task Call(int attempt)
            {
                Console.WriteLine($"FIXTURE_CHECKPOINT forest_title_source index={cases.Count + publications.Count}");
                var beforeRows = Rows(db); var beforeGlobals = Read(db, "SELECT globals_json FROM cn100_world"); long revision = Revision(db);
                var selectedBefore = session.Selected; var rosterBefore = session.Roster.ToArray(); byte[] body = Body(spec);
                stream.SetLength(0); stream.Position = 0; int timer = checked(-(int)spec.Item);
                long tick = Environment.TickCount64; long now = DateTimeOffset.UtcNow.ToUnixTimeSeconds();
                if (attempt == 0 && spec.Ready != "none") session.PotionReadyAt[timer] = spec.Ready == "future" ? long.MaxValue : spec.Ready == "past" ? long.MinValue : tick;
                var readyBefore = session.PotionReadyAt.ToDictionary(pair => pair.Key, pair => pair.Value);
                var attempts = new List<object>();
                if (spec.SendAt > 0) stream.BeforeWrite = frame => attempts.Add(new { Frame = frame, Rows = Rows(db),
                    Globals = Read(db, "SELECT globals_json FROM cn100_world"), Revision = Revision(db), Selected = session.Selected,
                    Roster = session.Roster.ToArray(), Accepted = session.AcceptedQuests.ToArray(),
                    Ready = session.PotionReadyAt.ToDictionary(pair => pair.Key, pair => pair.Value) });
                if (spec.Fault) Sql(db, "CREATE TRIGGER title_bead_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic title bead failure'");
                bool publicationFailed = false;
                try
                {
                    var arguments = new object?[core.GetParameters().Length]; arguments[0] = stream; arguments[1] = session;
                    arguments[2] = "title-bead-fixture"; arguments[3] = spec.Opcode; arguments[4] = body;
                    await (Task)core.Invoke(game, arguments)!;
                }
                catch (IOException) when (spec.SendAt > 0) { publicationFailed = true; }
                finally { if (spec.Fault) Sql(db, "DROP TRIGGER title_bead_fault"); }
                long afterTick = Environment.TickCount64;
                using var copy = new MemoryStream(stream.ToArray()); var frames = new List<byte[]>();
                while (copy.Position < copy.Length) frames.Add(await Wire.ReadServerFrameAsync(copy, CancellationToken.None));
                bool changed = Revision(db) != revision;
                if (changed && Revision(db) != revision + 1) throw new InvalidDataException("Original title bead storage boundary");
                if (spec.Opcode == 44 && changed) throw new InvalidDataException("Original title opener spent material");
                if (spec.Context == 15 && changed) throw new InvalidDataException("Original title stale authority accepted");
                if (spec.SendAt > 0)
                {
                    if (!publicationFailed || !session.TransportFailed || stream.Attempts != spec.SendAt || frames.Count != spec.SendAt - 1 || changed != (spec.Opcode == 272))
                        throw new InvalidDataException("Original title publication boundary");
                }
                else if (spec.Opcode == 272)
                {
                    bool positive = Regex.IsMatch(spec.Name,"^(bag|worn)-[0-9]+$") ||
                        spec.Name is "second-title" or "source-before-target" or "worn-first" or "worn-last" or "last-copy" or "worn-last-copy" or "replace-old-card" or "replace-old-title" or
                        "equal-cooldown" or "past-cooldown" or "positive-fixed" or "pet-fallback" or "different-card" or "missing-craft" or "instance-metadata" ||
                        spec.Repeat && attempt == 0;
                    if (changed != positive) throw new InvalidDataException("Original title bead outcome not exercised: " + spec.Name);
                }
                else
                {
                    bool positive = spec.Name is "open-long" or "open-last-copy" or "open-zero-code" or "open-compact" or "open-locked-long" or "open-dungeon";
                    if (frames.Count == 0 || frames[0][0] != 1 || BitConverter.ToUInt16(frames[0], 1) != 44 || (frames[0][16] == 1) != positive ||
                        positive && frames.Count != 2) throw new InvalidDataException("Original title selection window not exercised");
                }
                var result = new { Name = spec.Name + "-" + attempt, spec.Opcode, Body = body, spec.Item, spec.Fault, spec.Context, spec.SendAt,
                    CurrentOwner = spec.Context is not (10 or 11), Phase = session.Phase, SupplyAvailable = true,
                    Tick = tick, AfterTick = afterTick, Now = now, ReadyBefore = readyBefore, ReadyAfter = session.PotionReadyAt.ToDictionary(pair => pair.Key, pair => pair.Value),
                    SelectedBefore = selectedBefore, FixedRevision = selectedBefore?.FixedMaterialRevision, RosterBefore = rosterBefore,
                    BeforeRows = beforeRows, BeforeGlobals = beforeGlobals, BeforeRevision = revision,
                    SelectedAfter = session.Selected, RosterAfter = session.Roster.ToArray(), AcceptedAfter = session.AcceptedQuests.ToArray(),
                    AfterRows = Rows(db), AfterGlobals = Read(db, "SELECT globals_json FROM cn100_world"), AfterRevision = Revision(db), Changed = changed,
                    Attempts = attempts, Frames = frames, session.TransportFailed };
                if (spec.SendAt > 0) publications.Add(result); else cases.Add(result);
            }
            await Call(0); if (spec.Repeat) { await Call(1); await Call(2); }
            session.Stream = null; unregister.Invoke(game, [session]);
        }
        if (cases.Count != 181 || publications.Count != 18) throw new InvalidDataException("Forest source case coverage");
        File.WriteAllBytes(output, JsonSerializer.SerializeToUtf8Bytes(new { Schema = 1, SourceCommit, RustCommit = rustCommit, Account = account, Cases = cases, PublicationCases = publications }));
        Console.WriteLine($"CSHARP_FOREST_TITLE_SOURCE_PASS cases={cases.Count} publications={publications.Count} source=c1a8d2 opcodes=44,272");
    }
}
