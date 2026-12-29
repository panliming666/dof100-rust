using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class NativeSkillSortOracle
{
    private const BindingFlags Private = BindingFlags.Instance | BindingFlags.NonPublic;
    private const string SourceCommit = "c1a8d2be81b08db83ca07f8595bc9188253f1f09";
    private sealed record Spec(string Name, string Order = "swap", int Variant = 0,
        string Phase = "Town", int Context = 0, bool Fault = false);

    private static JsonElement Read(string connection, string query)
    {
        using var db = new MySqlConnection(connection); db.Open();
        using var command = new MySqlCommand(query, db);
        return JsonSerializer.Deserialize<JsonElement>((string)command.ExecuteScalar()!);
    }
    private static long Revision(string connection)
    {
        using var db = new MySqlConnection(connection); db.Open();
        using var command = new MySqlCommand("SELECT revision FROM cn100_world", db);
        return Convert.ToInt64(command.ExecuteScalar());
    }
    private static void Sql(string connection, string statement)
    {
        using var db = new MySqlConnection(connection); db.Open();
        using var command = new MySqlCommand(statement, db); command.ExecuteNonQuery();
    }
    private static void Replace(CharStore store, CharRow row)
    {
        var file = typeof(CharStore).GetField("_file", Private)!.GetValue(store)!;
        var next = file.GetType().GetMethod("StageRoster")!.Invoke(file, null)!;
        var rows = (List<CharRow>)next.GetType().GetProperty("Characters")!.GetValue(next)!;
        rows[rows.FindIndex(value => value.Id == row.Id)] = row;
        typeof(CharStore).GetMethod("SaveFile", Private)!.Invoke(store, [next]);
    }
    private static byte[] Body(CharRow row, string order)
    {
        var current = CharStore.GetSkills(row);
        var keys = current.Where(pair => pair.Value.Slot is >= 0 and < 14).Select(pair => pair.Key).ToArray();
        var slots = Enumerable.Repeat(ushort.MaxValue, 14).ToArray();
        foreach (var pair in current.Where(pair => pair.Value.Slot is >= 0 and < 14))
            slots[pair.Value.Slot] = unchecked((ushort)pair.Key);
        switch (order)
        {
            case "swap": (slots[0], slots[1]) = (slots[1], slots[0]); break;
            case "reverse": Array.Reverse(slots); break;
            case "compact":
                slots = Enumerable.Repeat(ushort.MaxValue, 14).ToArray();
                for (int i = 0; i < keys.Length && i < 14; i++) slots[i] = unchecked((ushort)keys[i]);
                break;
            case "missing": slots[Array.FindIndex(slots, value => value != ushort.MaxValue)] = ushort.MaxValue; break;
            case "empty": slots = Enumerable.Repeat(ushort.MaxValue, 14).ToArray(); break;
            case "duplicate": slots[1] = slots[0]; break;
            case "unknown": slots[0] = 65534; break;
            case "passive": slots[0] = 174; break;
        }
        var result = slots.SelectMany(BitConverter.GetBytes).ToArray();
        return order == "short" ? result[..27] : order == "long" ? [..result, 0] : result;
    }
    private static async Task<byte[][]> Frames(MemoryStream stream)
    {
        using var reader = new MemoryStream(stream.ToArray()); var frames = new List<byte[]>();
        while (reader.Position < reader.Length) frames.Add(await Wire.ReadServerFrameAsync(reader, CancellationToken.None));
        return frames.ToArray();
    }

    internal static async Task Run(string outputFile)
    {
        var options = new MySqlConnectionStringBuilder(Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION"));
        if (options.Server != "127.0.0.1" || options.Port != 33360 || options.UserID != "cn100_audit" ||
            !Regex.IsMatch(options.Database, "^dnf100_game_source_[0-9]+$") || string.IsNullOrEmpty(options.Password))
            throw new InvalidOperationException("Isolated skill sort source fixture required");
        if (Environment.GetEnvironmentVariable("SOURCE_COMMIT") != SourceCommit)
            throw new InvalidOperationException("Skill sort requires the new source commit");
        string rustCommit = Environment.GetEnvironmentVariable("RUST_COMMIT") ?? "";
        if (!Regex.IsMatch(rustCommit, "^[0-9a-f]{40}$")) throw new InvalidOperationException("Missing Rust commit");
        string output = Path.GetFullPath(outputFile); Directory.CreateDirectory(Path.GetDirectoryName(output)!);
        var log = new FileLog(Path.Combine(Path.GetDirectoryName(output)!, "skill-sort-source-log"));
        var config = new AppConfig(); CharStore.InitializeMySql(config);
        var initial = new CharStore(config, log, Path.Combine(Path.GetDirectoryName(output)!, "skill-sort-source"));
        if (initial.Counts() != (0, 0) || !initial.CreateAccount("sort_account", FixtureCredentials.LoginSecret))
            throw new InvalidOperationException("Skill sort source seed rejected");
        var seed = initial.CreateCharacter("sort_account", "SkillSort", 0, 0, 0)!;
        var account = Read(options.ConnectionString, "SELECT snapshot_json FROM cn100_accounts");
        var specs = new Spec[] {
            new("swap"), new("reverse", "reverse"), new("unchanged", "same"),
            new("missing-hotkey", "missing"), new("all-empty", "empty"),
            new("duplicate-request", "duplicate"), new("unknown-skill", "unknown"),
            new("passive-is-not-hotkey", "passive"), new("short", "short"), new("long", "long"),
            new("no-hotkeys", "same", 1), new("legacy-overlap", "compact", 2),
            new("duplicate-stored-id", "reverse", 3), new("zero-rank-is-retained", "swap", 4),
            new("slot-fourteen-is-retained", "swap", 5), new("ffff-skill-cannot-be-requested", "same", 6),
            new("large-skill-cannot-be-truncated", "same", 7),
            new("unselected", Context: 1), new("dungeon", Phase: "Dungeon"),
            new("foreign-account", Context: 2), new("retired-owner", Context: 3),
            new("unauthenticated", Context: 4), new("save-failure", Fault: true),
            new("stale-selected-change", Context: 5), new("stale-selected-noop", "same", Context: 5),
            new("header-name-same-raw", Context: 6), new("header-level-same-raw", Context: 7),
            new("header-job-same-raw", Context: 8), new("negative-sp-on-change", "swap", 8),
            new("negative-sp-on-noop", "same", 8), new("roster-phase", Phase: "CharacterList")
        };
        var core = typeof(GameServer).GetMethod("DispatchCoreAsync", Private)!;
        var register = typeof(GameServer).GetMethod("RegisterOnline", Private)!;
        var unregister = typeof(GameServer).GetMethod("UnregisterOnline", Private)!;
        var commit = typeof(CharStore).GetMethod("CommitCharacterState", Private, null, [typeof(CharRow), typeof(string)], null)!;
        var cases = new List<object>();
        foreach (var spec in specs)
        {
            var fixture = NativeGameOracle.PreviewStore(options.ConnectionString, log, Path.Combine(Path.GetDirectoryName(output)!, "skill-sort-preview"));
            string sql = Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var row = fixture.Store.FindCharacter(seed.Id)!;
            if (spec.Variant != 0)
            {
                var state = JsonNode.Parse(row.StateJson)!.AsObject();
                state["skills"] = spec.Variant switch {
                    1 => new JsonArray(new JsonArray(5, 1, 102), new JsonArray(46, 1, 103)),
                    2 => new JsonArray(new JsonArray(5, 1, 0), new JsonArray(46, 2, 0), new JsonArray(169, 1, 1), new JsonArray(174, 1, 102)),
                    3 => new JsonArray(new JsonArray(5, 1, 0), new JsonArray(46, 1, 1), new JsonArray(5, 3, 3)),
                    4 => new JsonArray(new JsonArray(5, 0, 0), new JsonArray(46, 1, 1), new JsonArray(174, 1, 102)),
                    5 => new JsonArray(new JsonArray(5, 1, 0), new JsonArray(46, 1, 1), new JsonArray(169, 9, 14), new JsonArray(174, 1, 102)),
                    6 => new JsonArray(new JsonArray(65535, 1, 0), new JsonArray(46, 1, 1)),
                    7 => new JsonArray(new JsonArray(70000, 1, 0), new JsonArray(46, 1, 1)),
                    _ => state["skills"]!.DeepClone()
                };
                state["sp_spent"] = spec.Variant == 8 ? -17 : 23;
                row = (CharRow)commit.Invoke(fixture.Store, [row, state.ToJsonString()])!;
            }
            byte[] body = Body(row, spec.Order);
            var game = new GameServer(fixture.Config, fixture.Store, log, new AuthPending());
            using var stream = new MemoryStream();
            var session = new GameSession { Authed = spec.Context != 4, Account = spec.Context == 2 ? "foreign-sort-owner" : row.AccountId,
                Selected = spec.Context == 1 ? null : row, Roster = fixture.Store.ListCharacters(row.AccountId), Phase = spec.Phase,
                Perks = SoloPerks.Legacy, GamePort = 10019, Stream = stream };
            if (session.Selected != null && spec.Context is not (2 or 3 or 4)) register.Invoke(game, [session]);
            if (spec.Context == 5)
            {
                var changed = JsonNode.Parse(row.StateJson)!.AsObject(); changed["gold"] = CharStore.GetGold(row) + 1;
                if (commit.Invoke(fixture.Store, [row, changed.ToJsonString()]) == null) throw new InvalidDataException("Stale source setup failed");
            }
            if (spec.Context is 6 or 7 or 8)
                Replace(fixture.Store, spec.Context == 6 ? row with { Name = "ChangedHeader" } :
                    spec.Context == 7 ? row with { Level = 2 } : row with { Job = 1 });
            var before = Read(sql, "SELECT snapshot_json FROM cn100_characters");
            var globals = Read(sql, "SELECT globals_json FROM cn100_world"); long revision = Revision(sql);
            var rosterBefore = session.Roster.ToArray();
            if (spec.Fault) Sql(sql, "CREATE TRIGGER skill_sort_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic skill sort save rejected'");
            async Task Dispatch()
            {
                var arguments = new object?[core.GetParameters().Length];
                arguments[0] = stream; arguments[1] = session; arguments[2] = "skill-sort-fixture";
                arguments[3] = (ushort)778; arguments[4] = body;
                await (Task)core.Invoke(game, arguments)!;
            }
            try { await Dispatch(); } finally { if (spec.Fault) Sql(sql, "DROP TRIGGER skill_sort_fault"); }
            var frames = await Frames(stream);
            bool valid = spec.Context is not (1 or 2 or 3 or 4) && spec.Phase == "Town";
            if (frames.Length != (valid ? 2 : 1) || frames[0][0] != 1 || BitConverter.ToUInt16(frames[0], 1) != 778 ||
                valid && (frames[1][0] != 0 || BitConverter.ToUInt16(frames[1], 1) != 19))
                throw new InvalidDataException("Unexpected original sort response shape: " + spec.Name);
            var after = Read(sql, "SELECT snapshot_json FROM cn100_characters");
            long afterRevision = Revision(sql); var selectedAfter = session.Selected; var rosterAfter = session.Roster.ToArray();
            var afterGlobals = Read(sql, "SELECT globals_json FROM cn100_world");
            object? repeated = null;
            object? followup = null;
            if (spec.Name == "swap")
            {
                stream.SetLength(0); stream.Position = 0; await Dispatch();
                repeated = new { Frames = await Frames(stream), PhysicalAfter = Read(sql, "SELECT snapshot_json FROM cn100_characters"),
                    AfterRevision = Revision(sql), SelectedAfter = session.Selected, RosterAfter = session.Roster.ToArray() };
                if (Revision(sql) != afterRevision) throw new InvalidDataException("Original repeated sorting wrote again");
                stream.SetLength(0); stream.Position = 0;
                var resetBody = new byte[] { 0, 0 };
                var arguments = new object?[core.GetParameters().Length]; arguments[0] = stream; arguments[1] = session;
                arguments[2] = "skill-sort-followup-reset"; arguments[3] = (ushort)483; arguments[4] = resetBody;
                await (Task)core.Invoke(game, arguments)!;
                var resetFrames = await Frames(stream);
                if (resetFrames.Length != 2 || resetFrames[0][0] != 0 || BitConverter.ToUInt16(resetFrames[0], 1) != 19 ||
                    resetFrames[1][0] != 1 || BitConverter.ToUInt16(resetFrames[1], 1) != 483 || resetFrames[1][16] != 1)
                    throw new InvalidDataException("Original sorting did not permit its subsequent reset");
                if (Revision(sql) != afterRevision + 1) throw new InvalidDataException("Original reset must retain its independent commit");
                followup = new { Opcode = 483, Body = resetBody, Frames = resetFrames, BeforeRevision = afterRevision,
                    AfterRevision = Revision(sql), PhysicalAfter = Read(sql, "SELECT snapshot_json FROM cn100_characters"),
                    SelectedAfter = session.Selected, RosterAfter = session.Roster.ToArray(),
                    AfterGlobals = Read(sql, "SELECT globals_json FROM cn100_world") };
            }
            cases.Add(new { spec.Name, Body = body, spec.Phase, spec.Fault, CurrentOwner = valid, SelectedBefore = spec.Context == 1 ? null : row,
                Owner = session.Account, SelectedAfter = selectedAfter, PhysicalBefore = before, PhysicalAfter = after,
                RosterBefore = rosterBefore, RosterAfter = rosterAfter,
                BeforeGlobals = globals, AfterGlobals = afterGlobals,
                BeforeRevision = revision, AfterRevision = afterRevision, Frames = frames, Repeated = repeated, Followup = followup,
                Now = DateTimeOffset.UtcNow.ToUnixTimeSeconds() });
            session.Stream = null; unregister.Invoke(game, [session]);
        }
        System.IO.File.WriteAllBytes(output, JsonSerializer.SerializeToUtf8Bytes(new { Schema = 1, SourceCommit, RustCommit = rustCommit, Account = account, Cases = cases }));
        Console.WriteLine($"CSHARP_SKILL_SORT_SOURCE_PASS cases={cases.Count} opcode=778 handler=actual-dispatch-core noop=zero-write header-cas=raw-state followup=repeat-reset483");
    }
}
