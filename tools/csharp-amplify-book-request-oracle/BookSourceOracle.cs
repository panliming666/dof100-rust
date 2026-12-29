using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class NativeAmplifyBookRequestOracle
{
    private const string SourceCommit = "c1a8d2be81b08db83ca07f8595bc9188253f1f09";
    private const BindingFlags Private = BindingFlags.Instance | BindingFlags.NonPublic;
    private sealed record Spec(string Name, byte Action = 0, uint Book = 1286, string Shape = "long", int Type = 0,
        int Upgrade = 0, byte Choice = 2, int Count = 2, int Context = 0, bool Fault = false, bool Event = false, bool Success = true);
    private static byte[] Body(Spec spec)
    {
        var header = new List<byte> { spec.Action };
        header.AddRange(BitConverter.GetBytes((ushort)9)); header.AddRange(BitConverter.GetBytes(10135u));
        header.AddRange(BitConverter.GetBytes((ushort)65)); header.AddRange(BitConverter.GetBytes(spec.Book)); header.Add(spec.Choice);
        if (spec.Shape == "legacy") return header.ToArray();
        if (spec.Shape is "short-zero" or "short-bad") return [..header, 0, (byte)(spec.Shape == "short-bad" ? 1 : 0)];
        byte[] name = spec.Shape switch {
            "empty" or "declared-negative" or "declared-big" => [], "nul" => [65, 0, 66],
            "bad936" => [129, 48, 129, 48], "truncated936" => [129], "controls" => [1, 9, 10, 13, 31],
            _ => Encoding.GetEncoding(936).GetBytes("角色")
        };
        header.AddRange(BitConverter.GetBytes(name.Length)); header.AddRange(name);
        if (spec.Shape is "aligned" or "bad-tail")
        {
            int tail = (16 - header.Count % 16) % 16;
            header.AddRange(new byte[tail]); if (spec.Shape == "bad-tail") header[^1] = 1;
        }
        var result = header.ToArray();
        if (spec.Shape == "declared-negative") BitConverter.GetBytes(-1).CopyTo(result, 14);
        if (spec.Shape == "declared-big") BitConverter.GetBytes(513).CopyTo(result, 14);
        return result;
    }
    private static JsonElement Read(MySqlConnection db, string sql)
    {
        using var command = new MySqlCommand(sql, db); return JsonSerializer.Deserialize<JsonElement>((string)command.ExecuteScalar()!);
    }
    private static JsonElement[] Rows(MySqlConnection db)
    {
        using var command = new MySqlCommand("SELECT snapshot_json FROM cn100_characters ORDER BY slot_value,character_id", db);
        using var reader = command.ExecuteReader(); var rows = new List<JsonElement>();
        while (reader.Read()) rows.Add(JsonSerializer.Deserialize<JsonElement>(reader.GetString(0))); return rows.ToArray();
    }
    private static long Revision(MySqlConnection db)
    {
        using var command = new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1", db); return Convert.ToInt64(command.ExecuteScalar());
    }
    private static void Sql(MySqlConnection db, string sql) { using var command = new MySqlCommand(sql, db); command.ExecuteNonQuery(); }
    internal static async Task Run(string outputPath)
    {
        if (Environment.GetEnvironmentVariable("SOURCE_COMMIT") != SourceCommit) throw new InvalidDataException("Source commitment");
        string rustCommit = Environment.GetEnvironmentVariable("RUST_COMMIT") ?? "";
        if (!Regex.IsMatch(rustCommit, "^[a-f0-9]{40}$")) throw new InvalidDataException("Rust commitment");
        var options = new MySqlConnectionStringBuilder(Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION"));
        if (options.Server != "127.0.0.1" || options.Port != 33360 || options.UserID != "cn100_audit" ||
            !Regex.IsMatch(options.Database, "^dnf100_game_source_[0-9]+$") || string.IsNullOrEmpty(options.Password))
            throw new InvalidOperationException("Isolated amplification source fixture required");
        Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
        string output = Path.GetFullPath(outputPath); Directory.CreateDirectory(Path.GetDirectoryName(output)!);
        var log = new FileLog(Path.Combine(Path.GetDirectoryName(output)!, "book-source-log"));
        var config = new AppConfig(); CharStore.InitializeMySql(config);
        var store = new CharStore(config, log, Path.Combine(Path.GetDirectoryName(output)!, "book-source-world"));
        if (store.Counts() != (0, 0) || !store.CreateAccount("book_account", FixtureCredentials.LoginSecret)) throw new InvalidDataException("Book seed");
        var primary = store.CreateCharacter("book_account", "BookPrimary", 0, 0, 0)!;
        _ = store.CreateCharacter("book_account", "BookSibling", 0, 1, 0) ?? throw new InvalidDataException("Book sibling seed");
        using var db = new MySqlConnection(options.ConnectionString); db.Open();
        var account = Read(db, "SELECT snapshot_json FROM cn100_accounts");
        var commit = typeof(CharStore).GetMethod("CommitCharacterState", Private, null, [typeof(CharRow), typeof(string)], null)!;
        var core = typeof(GameServer).GetMethod("DispatchCoreAsync", Private)!;
        var register = typeof(GameServer).GetMethod("RegisterOnline", Private)!;
        var unregister = typeof(GameServer).GetMethod("UnregisterOnline", Private)!;
        var specs = new Spec[] {
            new("legacy-fixed", Shape:"legacy"), new("short-zero-fixed", Shape:"short-zero"), new("long-fixed"),
            new("aligned-fixed", Shape:"aligned"), new("empty-name", Shape:"empty"), new("controls-name", Shape:"controls"),
            new("short-nonzero", Shape:"short-bad", Success:false), new("bad-tail", Shape:"bad-tail", Success:false),
            new("nul-name", Shape:"nul", Success:false), new("bad-cp936", Shape:"bad936", Success:false),
            new("truncated-cp936", Shape:"truncated936", Success:false), new("negative-length", Shape:"declared-negative", Success:false),
            new("oversize-length", Shape:"declared-big", Success:false),
            new("legacy-conversion", Action:1, Book:1284, Type:1, Upgrade:4, Shape:"legacy"),
            new("long-conversion", Action:1, Book:1284, Type:1, Upgrade:4),
            new("conversion-same-refused", Action:1, Book:1284, Type:2, Upgrade:4, Success:false),
            new("action2-nongold", Action:2, Type:2, Success:false),
            new("action2-short14", Action:2, Book:490025095, Shape:"legacy", Type:2, Success:false),
            new("action2-short16", Action:2, Book:490025095, Shape:"short-zero", Type:2, Success:false),
            new("action2-same-type", Action:2, Book:490025095, Type:2, Upgrade:12),
            new("action2-plain", Action:2, Book:490025095),
            new("action2-type4", Action:2, Book:490025095, Type:4, Upgrade:99),
            new("action2-type5-refused", Action:2, Book:490025095, Type:5, Success:false),
            new("action2-negative-upgrade", Action:2, Book:490025095, Type:2, Upgrade:-1, Success:false),
            new("action2-wrong-choice", Action:2, Book:490025095, Choice:0, Success:false),
            new("action2-special-refused", Action:2, Book:490025095, Type:2, Context:4, Success:false),
            new("other-gold-closed", Action:2, Book:490710306, Type:2, Success:false),
            new("other-gold-open", Action:2, Book:490710306, Type:2, Event:true),
            new("wrong-phase", Context:1, Success:false), new("unselected", Context:2, Success:false),
            new("retired-owner", Context:3, Success:false), new("locked-target", Context:5, Success:false),
            new("locked-book", Context:6, Success:false), new("stale-state", Context:7, Success:false),
            new("empty-book", Count:0, Success:false), new("save-failure", Fault:true, Success:false),
            new("gold-save-failure", Action:2, Book:490025095, Type:2, Fault:true, Success:false)
        };
        var cases = new List<object>();
        foreach (var spec in specs)
        {
            var switches = store.ActivitySwitches.Read(); ushort eventId = FestivalSupplies.EventOf(spec.Book);
            store.ActivitySwitches.Update(switches.Revision, spec.Event, switches.Events.Select(value => value with { Enabled = spec.Event && value.Id == eventId }).ToArray());
            var actual = store.FindCharacter(primary.Id)!; var state = JsonNode.Parse(actual.StateJson)!.AsObject();
            state["inventory"] = spec.Count == 0 ? new JsonArray(new JsonArray(9, 10135, 1)) :
                new JsonArray(new JsonArray(9, 10135, 1), new JsonArray(65, spec.Book, spec.Count));
            state["tutorial_finished"] = true; state["accepted_quests"] = new JsonArray();
            foreach (string key in new[] { "sort_lock", "inventory_locks", "equipment_lock", "equipment_craft", "unsealed", "durability" }) state.Remove(key);
            state["equipment_craft"] = new JsonObject { ["9"] = new JsonObject { ["Item"] = 10135, ["Type"] = spec.Type,
                ["Value"] = 33, ["Upgrade"] = spec.Upgrade, ["UnknownBookBoundary"] = 123 } };
            if (spec.Context is 5 or 6) state["sort_lock"] = new JsonObject { [spec.Context == 5 ? "9" : "65"] = false };
            var selected = (CharRow)(commit.Invoke(store, [actual, state.ToJsonString()]) ?? throw new InvalidDataException("Book fixture seed"));
            var game = new GameServer(config, store, log, new AuthPending()); using var stream = new MemoryStream();
            var session = new GameSession { Authed = true, Account = selected.AccountId, Selected = spec.Context == 2 ? null : selected,
                Roster = store.ListCharacters(selected.AccountId), Phase = spec.Context == 1 ? "Dungeon" : "Town",
                Stream = stream, Perks = SoloPerks.Legacy, GamePort = 10019, SpecialRunKind = (byte)(spec.Context == 4 ? 1 : 0) };
            if (spec.Context is not (2 or 3)) register.Invoke(game, [session]);
            if (spec.Context == 7)
            {
                var changed = JsonNode.Parse(selected.StateJson)!.AsObject(); changed["gold"] = CharStore.GetGold(selected) + 1;
                if (commit.Invoke(store, [selected, changed.ToJsonString()]) == null) throw new InvalidDataException("Book stale seed");
            }
            async Task Call(int attempt)
            {
                Console.WriteLine($"FIXTURE_CHECKPOINT amplify_request_source index={cases.Count}");
                var beforeRows = Rows(db); var beforeGlobals = Read(db, "SELECT globals_json FROM cn100_world"); long revision = Revision(db);
                var rosterBefore = session.Roster.ToArray(); var selectedBefore = session.Selected; byte[] body = Body(spec);
                stream.SetLength(0); stream.Position = 0;
                if (spec.Fault) Sql(db, "CREATE TRIGGER amplify_request_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic amplify request failure'");
                try
                {
                    var arguments = new object?[core.GetParameters().Length]; arguments[0] = stream; arguments[1] = session;
                    arguments[2] = "amplify-request-fixture"; arguments[3] = (ushort)205; arguments[4] = body;
                    await (Task)core.Invoke(game, arguments)!;
                }
                finally { if (spec.Fault) Sql(db, "DROP TRIGGER amplify_request_fault"); }
                using var copy = new MemoryStream(stream.ToArray()); var frames = new List<byte[]>();
                while (copy.Position < copy.Length) frames.Add(await Wire.ReadServerFrameAsync(copy, CancellationToken.None));
                bool success = spec.Success && attempt < 2;
                if (frames.Count == 0 || frames[0][0] != 1 || BitConverter.ToUInt16(frames[0], 1) != 205 ||
                    (frames[0][16] == 1) != success || Revision(db) != revision + (success ? 1 : 0))
                    throw new InvalidDataException("Original book request outcome mismatch: " + spec.Name);
                cases.Add(new { Name = spec.Name + "-" + attempt, Body = body, ValidShape = GameServer.ValidBookRequest(body), spec.Action, spec.Book, Success = success, spec.Fault,
                    Phase = session.Phase, CurrentOwner = spec.Context is not (2 or 3), OrdinaryChannel = spec.Context != 4,
                    VisibleEvents = store.ActivitySwitches.VisibleEventIds().ToArray(), FixedRevision = selectedBefore?.FixedMaterialRevision,
                    SelectedBefore = selectedBefore, RosterBefore = rosterBefore, BeforeRows = beforeRows, BeforeGlobals = beforeGlobals, BeforeRevision = revision,
                    SelectedAfter = session.Selected, RosterAfter = session.Roster.ToArray(), AfterRows = Rows(db), AfterGlobals = Read(db, "SELECT globals_json FROM cn100_world"),
                    AfterRevision = Revision(db), Frames = frames, Now = DateTimeOffset.UtcNow.ToUnixTimeSeconds() });
            }
            await Call(0);
            if (spec.Name == "action2-same-type") { await Call(1); await Call(2); }
            session.Stream = null; unregister.Invoke(game, [session]);
        }
        File.WriteAllBytes(output, JsonSerializer.SerializeToUtf8Bytes(new { Schema = 1, SourceCommit, RustCommit = rustCommit, Account = account,
            Cases = cases, Rules = EquipmentCraftCatalog.Data.Value.Books }));
        Console.WriteLine($"CSHARP_AMPLIFY_BOOK_REQUEST_SOURCE_PASS cases={cases.Count} source=c1a8d2 opcode=205");
    }
}
