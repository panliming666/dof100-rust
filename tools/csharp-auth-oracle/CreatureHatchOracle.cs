using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class NativeCreatureHatchOracle
{
    private const BindingFlags Private = BindingFlags.Instance | BindingFlags.NonPublic;
    private const string SourceCommit = "c1a8d2be81b08db83ca07f8595bc9188253f1f09";
    private sealed record Spec(string Name, byte[] Body, int Variant = 0, int Context = 0, int Target = 0, bool Fault = false);
    private sealed class HatchSendStream(int failure) : MemoryStream
    {
        internal Action<byte[]>? BeforeWrite;
        internal int Attempts;
        private void Record(ReadOnlySpan<byte> bytes)
        {
            Attempts++; BeforeWrite!(bytes.ToArray());
            if (Attempts == failure) throw new IOException("fixture hatch publication failure");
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
    private static JsonElement Read(string connection, string query)
    {
        using var db = new MySqlConnection(connection); db.Open(); using var command = new MySqlCommand(query, db);
        return JsonSerializer.Deserialize<JsonElement>((string)command.ExecuteScalar()!);
    }
    private static JsonElement[] Rows(string connection)
    {
        using var db = new MySqlConnection(connection); db.Open();
        using var command = new MySqlCommand("SELECT snapshot_json FROM cn100_characters ORDER BY slot_value,character_id", db);
        using var reader = command.ExecuteReader(); var result = new List<JsonElement>();
        while (reader.Read()) result.Add(JsonSerializer.Deserialize<JsonElement>(reader.GetString(0)));
        return result.ToArray();
    }
    private static long Revision(string connection)
    {
        using var db = new MySqlConnection(connection); db.Open(); using var command = new MySqlCommand("SELECT revision FROM cn100_world", db);
        return Convert.ToInt64(command.ExecuteScalar());
    }
    private static void Sql(string connection, string statement)
    {
        using var db = new MySqlConnection(connection); db.Open(); using var command = new MySqlCommand(statement, db); command.ExecuteNonQuery();
    }
    private static void Replace(CharStore store, CharRow row)
    {
        var file = typeof(CharStore).GetField("_file", Private)!.GetValue(store)!;
        var next = file.GetType().GetMethod("StageRoster")!.Invoke(file, null)!;
        var rows = (List<CharRow>)next.GetType().GetProperty("Characters")!.GetValue(next)!;
        rows[rows.FindIndex(value => value.Id == row.Id)] = row;
        typeof(CharStore).GetMethod("SaveFile", Private)!.Invoke(store, [next]);
    }
    private static async Task<byte[][]> Frames(MemoryStream stream)
    {
        using var reader = new MemoryStream(stream.ToArray()); var result = new List<byte[]>();
        while (reader.Position < reader.Length) result.Add(await Wire.ReadServerFrameAsync(reader, CancellationToken.None));
        return result.ToArray();
    }
    internal static async Task Run(string outputFile)
    {
        Console.WriteLine("FIXTURE_CHECKPOINT creature_hatch_source index=0");
        try { await RunCore(outputFile); }
        catch (Exception error)
        {
            while (error is TargetInvocationException { InnerException: { } inner }) error = inner;
            string category = error switch {
                ArgumentNullException => "argument_null", ArgumentException => "argument",
                NotSupportedException => "not_supported", InvalidDataException => "invalid_data",
                InvalidOperationException => "invalid_operation", JsonException => "json",
                MySqlException => "mysql", NullReferenceException => "null_reference", IOException => "io", _ => "other"
            };
            Console.WriteLine("SOURCE_EXCEPTION creature_hatch category=" + category);
            throw new InvalidOperationException("Original creature hatch source failed; category=" + category);
        }
    }
    private static async Task RunCore(string outputFile)
    {
        // --creature-hatch returns before the shared Program initialization.
        // Original N105 and scene text require the framework code-page provider.
        Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
        Console.WriteLine("FIXTURE_CHECKPOINT creature_hatch_source index=1");
        var options = new MySqlConnectionStringBuilder(Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION"));
        if (options.Server != "127.0.0.1" || options.Port != 33360 || options.UserID != "cn100_audit" ||
            !Regex.IsMatch(options.Database, "^dnf100_game_source_[0-9]+$") || string.IsNullOrEmpty(options.Password))
            throw new InvalidOperationException("Dedicated creature hatch source fixture required");
        if (Environment.GetEnvironmentVariable("SOURCE_COMMIT") != SourceCommit) throw new InvalidOperationException("Creature hatch source mismatch");
        string rustCommit = Environment.GetEnvironmentVariable("RUST_COMMIT") ?? "";
        if (!Regex.IsMatch(rustCommit, "^[0-9a-f]{40}$")) throw new InvalidOperationException("Missing Rust revision");
        string output = Path.GetFullPath(outputFile); Directory.CreateDirectory(Path.GetDirectoryName(output)!);
        var log = new FileLog(Path.Combine(Path.GetDirectoryName(output)!, "creature-hatch-log"));
        var config = new AppConfig(); CharStore.InitializeMySql(config);
        var initial = new CharStore(config, log, Path.Combine(Path.GetDirectoryName(output)!, "creature-hatch-source"));
        if (initial.Counts() != (0, 0) || !initial.CreateAccount("creature_account", FixtureCredentials.LoginSecret))
            throw new InvalidOperationException("Creature source seed failed");
        Console.WriteLine("FIXTURE_CHECKPOINT creature_hatch_source index=2");
        var commit = typeof(CharStore).GetMethod("CommitCharacterState", Private, null, [typeof(CharRow), typeof(string)], null)!;
        for (int slot = 0; slot < 2; slot++)
        {
            Console.WriteLine($"FIXTURE_CHECKPOINT creature_hatch_seed index={slot}");
            var row = initial.CreateCharacter("creature_account", "Creature" + slot, 0, slot, 0)!;
            var state = JsonNode.Parse(row.StateJson)!.AsObject(); state["tutorial_finished"] = true;
            state["accepted_quests"] = new JsonArray();
            List<PetItem> pets = slot == 0 ? [
                new(0, 63006, 101, "名字😀", 5, 100, 75) { ExpHundredths = 37 },
                new(1, 63057, 102, "初始", 1, 4, 88), new(159, 63007, 103, "末格", 8, 900, 20),
                new(2, 63157, 104, "未解析"), new(3, 63003, 105, "已孵化"),
                new(1000, 63001, 106, "佩戴", 32, 993, 95), new(216, 24, 5)
            ] : [new(0, 63006, 201, "兄弟角色")];
            state["pet_inventory"] = JsonSerializer.SerializeToNode(pets);
            if (commit.Invoke(initial, [row, state.ToJsonString()]) == null) throw new InvalidDataException("Creature seed rejected");
        }
        var account = Read(options.ConnectionString, "SELECT snapshot_json FROM cn100_accounts");
        var specs = new Spec[] {
            new("plain", [7, 0, 0]), new("starting-level", [7, 1, 0]), new("last-cell", [7, 159, 0]),
            new("duplicate-serial", [7, 0, 0], 1), new("duplicate-slot", [7, 0, 0], 2), new("zero-serial", [7, 0, 0], 3),
            new("unknown-pet-fields-follow-source-writer", [7, 0, 0], 4), new("missing-default-fields", [7, 0, 0], 5),
            new("null-name-after-ack-bag", [7, 0, 0], 6), new("stale-state", [7, 0, 0], Context: 1),
            new("header-name-same-raw", [7, 0, 0], Context: 2), new("sibling-role", [7, 0, 0], Target: 1),
            new("no-selection", [7, 0, 0], Context: 3), new("retired-owner", [7, 0, 0], Context: 4),
            new("dungeon", [7, 0, 0], Context: 5), new("foreign-owner", [7, 0, 0], Context: 6), new("unauthenticated", [7, 0, 0], Context: 7),
            new("short", [7, 0]), new("wrong-list", [0, 0, 0]), new("outside-bag", [7, 160, 0]),
            new("worn-position", [7, 232, 3]), new("empty-cell", [7, 158, 0]), new("unresolved-egg", [7, 2, 0]),
            new("already-creature", [7, 3, 0]), new("save-failure", [7, 0, 0], Fault: true),
            new("null-pet-list", [7, 0, 0], 7), new("absent-pet-list", [7, 0, 0], 8),
            new("trailing-byte", [7, 0, 0, 0]), new("food-count-is-not-instance-serial", [7, 0, 0], 9),
            new("positive-fixed-pool", [7, 0, 0], 10)
        };
        var core = typeof(GameServer).GetMethod("DispatchCoreAsync", Private)!;
        var register = typeof(GameServer).GetMethod("RegisterOnline", Private)!;
        var unregister = typeof(GameServer).GetMethod("UnregisterOnline", Private)!;
        var cases = new List<object>();
        foreach (var spec in specs)
        {
            Console.WriteLine($"FIXTURE_CHECKPOINT creature_hatch_sourcecase index={cases.Count}");
            var fixture = NativeGameOracle.PreviewStore(options.ConnectionString, log, Path.Combine(Path.GetDirectoryName(output)!, "creature-hatch-preview"));
            string sql = Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var row = fixture.Store.ListCharacters("creature_account").Single(value => value.Slot == spec.Target);
            if (spec.Variant != 0)
            {
                var state = JsonNode.Parse(row.StateJson)!.AsObject(); var pets = state["pet_inventory"]!.AsArray();
                switch (spec.Variant)
                {
                    case 1: pets[1]!["Serial"] = 101; break;
                    case 2: pets[1]!["Slot"] = 0; break;
                    case 3: pets[0]!["Serial"] = 0; break;
                    case 4: pets[0]!["UnknownHistoricalField"] = "preserve-until-original-writer"; break;
                    case 5: pets[0] = new JsonObject { ["Slot"] = 0, ["Item"] = 63006, ["Serial"] = 101 }; break;
                    case 6: pets[0]!["Name"] = null; break;
                    case 7: state["pet_inventory"] = null; break;
                    case 8: state.Remove("pet_inventory"); break;
                    case 9: pets.Add(JsonSerializer.SerializeToNode(new PetItem(217, 25, 5))); break;
                    case 10: state["inventory"] = new JsonArray(new JsonArray(363, 3033, 23)); break;
                }
                row = (CharRow)commit.Invoke(fixture.Store, [row, state.ToJsonString()])!;
                if (spec.Variant == 10 && (row.FixedMaterialRevision == null ||
                    CharStore.GetInventory(row).Where(value => value.ItemId == 3033).Sum(value => value.Count) != 23))
                    throw new InvalidDataException("Original positive fixed-material view was not established");
            }
            using var stream = new MemoryStream();
            var session = new GameSession { Authed = spec.Context != 7, Account = spec.Context == 6 ? "foreign-creature-owner" : row.AccountId,
                Selected = spec.Context == 3 ? null : row, Roster = fixture.Store.ListCharacters(row.AccountId),
                Phase = spec.Context == 5 ? "Dungeon" : "Town", Perks = SoloPerks.Legacy, Stream = stream, GamePort = 10019 };
            var game = new GameServer(fixture.Config, fixture.Store, log, new AuthPending());
            bool current = spec.Context is not (3 or 4 or 6 or 7);
            if (current) register.Invoke(game, [session]);
            if (spec.Context == 1)
            {
                var state = JsonNode.Parse(row.StateJson)!.AsObject(); state["gold"] = CharStore.GetGold(row) + 1;
                if (commit.Invoke(fixture.Store, [row, state.ToJsonString()]) == null) throw new InvalidDataException("Stale creature preparation failed");
            }
            if (spec.Context == 2) Replace(fixture.Store, row with { Name = "ChangedCreatureHeader" });
            var before = Rows(sql); var globals = Read(sql, "SELECT globals_json FROM cn100_world");
            if (spec.Variant == 10 && before.Any(value => CharStore.GetInventory(JsonSerializer.Deserialize<CharRow>(value.GetRawText())!)
                .Any(item => item.ItemId == 3033))) throw new InvalidDataException("Fixed materials leaked into physical source rows");
            long revision = Revision(sql); var rosterBefore = session.Roster.ToArray();
            async Task<string?> Dispatch()
            {
                var arguments = new object?[core.GetParameters().Length]; arguments[0] = stream; arguments[1] = session;
                arguments[2] = "creature-hatch-fixture"; arguments[3] = (ushort)102; arguments[4] = spec.Body;
                try { await (Task)core.Invoke(game, arguments)!; return null; }
                catch (TargetInvocationException error) when (error.InnerException != null) { return error.InnerException.GetType().Name; }
                catch (Exception error) { return error.GetType().Name; }
            }
            if (spec.Fault) Sql(sql, "CREATE TRIGGER creature_hatch_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic creature hatch rejected'");
            string? error;
            try { error = await Dispatch(); } finally { if (spec.Fault) Sql(sql, "DROP TRIGGER creature_hatch_fault"); }
            var frames = await Frames(stream); var after = Rows(sql); long afterRevision = Revision(sql);
            var selectedAfter = session.Selected; var rosterAfter = session.Roster.ToArray(); var acceptedAfter = session.AcceptedQuests.ToArray();
            var afterGlobals = Read(sql, "SELECT globals_json FROM cn100_world");
            if (spec.Variant == 6)
            {
                if (error != "ArgumentNullException" || frames.Length != 2 || afterRevision != revision + 1)
                    throw new InvalidDataException("Original null-name prefix changed");
            }
            else if (error != null) throw new InvalidDataException("Unexpected source creature exception: " + spec.Name);
            object? repeated = null;
            object? followup = null;
            if (spec.Name is "plain" or "positive-fixed-pool")
            {
                if (frames.Length != 3 || frames[0][16] != 1) throw new InvalidDataException("Original C102 hatch not reached");
                stream.SetLength(0); stream.Position = 0; if (await Dispatch() != null) throw new InvalidDataException("Original repeated hatch threw");
                repeated = new { Frames = await Frames(stream), AfterRows = Rows(sql), AfterRevision = Revision(sql), SelectedAfter = session.Selected };
                if (Revision(sql) != afterRevision) throw new InvalidDataException("Original C102 repeated hatch wrote again");
                stream.SetLength(0); stream.Position = 0;
                byte[] resetBody = [0, 0];
                var arguments = new object?[core.GetParameters().Length]; arguments[0] = stream; arguments[1] = session;
                arguments[2] = "creature-hatch-followup-reset"; arguments[3] = (ushort)483; arguments[4] = resetBody;
                await (Task)core.Invoke(game, arguments)!;
                var resetFrames = await Frames(stream);
                if (resetFrames.Length != 2 || resetFrames[0][0] != 0 || BitConverter.ToUInt16(resetFrames[0], 1) != 19 ||
                    resetFrames[1][0] != 1 || BitConverter.ToUInt16(resetFrames[1], 1) != 483 || resetFrames[1][16] != 1 ||
                    Revision(sql) != afterRevision + 1)
                    throw new InvalidDataException("Original C102 followup reset did not save and publish");
                followup = new { Opcode = 483, Body = resetBody, Frames = resetFrames, BeforeRevision = afterRevision,
                    AfterRevision = Revision(sql), AfterRows = Rows(sql), AfterGlobals = Read(sql, "SELECT globals_json FROM cn100_world"),
                    SelectedAfter = session.Selected, RosterAfter = session.Roster.ToArray(), AcceptedAfter = session.AcceptedQuests.ToArray() };
            }
            cases.Add(new { spec.Name, Body = spec.Body, spec.Fault, Phase = session.Phase, CurrentOwner = current, Owner = session.Account,
                SelectedBefore = spec.Context == 3 ? null : row, FixedRevision = row.FixedMaterialRevision,
                SelectedAfter = selectedAfter, BeforeRows = before, AfterRows = after,
                BeforeGlobals = globals, AfterGlobals = afterGlobals, BeforeRevision = revision, AfterRevision = afterRevision,
                RosterBefore = rosterBefore, RosterAfter = rosterAfter, AcceptedAfter = acceptedAfter, Frames = frames, Error = error, Repeated = repeated, Followup = followup,
                Now = DateTimeOffset.UtcNow.ToUnixTimeSeconds() });
            session.Stream = null; unregister.Invoke(game, [session]);
        }
        var publications = new List<object>();
        foreach (bool positive in new[] { false, true })
        foreach (int failAt in Enumerable.Range(1, 3))
        {
            Console.WriteLine($"FIXTURE_CHECKPOINT creature_hatch_publish index={publications.Count}");
            var fixture = NativeGameOracle.PreviewStore(options.ConnectionString, log, Path.Combine(Path.GetDirectoryName(output)!, "creature-hatch-publication"));
            string sql = Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var row = fixture.Store.ListCharacters("creature_account").Single(value => value.Slot == 0);
            if (positive)
            {
                var state = JsonNode.Parse(row.StateJson)!.AsObject();
                state["inventory"] = new JsonArray(new JsonArray(363, 3033, 23));
                row = (CharRow)(commit.Invoke(fixture.Store, [row, state.ToJsonString()]) ?? throw new InvalidDataException("Publication fixed pool seed"));
            }
            using var stream = new HatchSendStream(failAt);
            var session = new GameSession { Authed = true, Account = row.AccountId, Selected = row,
                Roster = fixture.Store.ListCharacters(row.AccountId), Phase = "Town", Perks = SoloPerks.Legacy,
                Stream = stream, GamePort = 10019 };
            var game = new GameServer(fixture.Config, fixture.Store, log, new AuthPending());
            register.Invoke(game, [session]);
            var before = Rows(sql); var globals = Read(sql, "SELECT globals_json FROM cn100_world");
            long revision = Revision(sql); var rosterBefore = session.Roster.ToArray();
            var attempts = new List<object>(); var frames = new List<byte[]>();
            stream.BeforeWrite = packet =>
            {
                attempts.Add(new { Frame = packet, Rows = Rows(sql), Globals = Read(sql, "SELECT globals_json FROM cn100_world"),
                    Revision = Revision(sql), Selected = session.Selected, Roster = session.Roster.ToArray(),
                    Accepted = session.AcceptedQuests.ToArray() });
                if (stream.Attempts != failAt) frames.Add(packet);
            };
            bool failed = false; byte[] body = [7, 0, 0];
            try
            {
                var arguments = new object?[core.GetParameters().Length]; arguments[0] = stream; arguments[1] = session;
                arguments[2] = "creature-hatch-publication-fixture"; arguments[3] = (ushort)102; arguments[4] = body;
                await (Task)core.Invoke(game, arguments)!;
            }
            catch (IOException) { failed = true; }
            if (!failed || !session.TransportFailed || stream.Attempts != failAt || frames.Count != failAt - 1 ||
                Revision(sql) != revision + 1) throw new InvalidDataException("Original C102 committed send prefix changed");
            publications.Add(new { Positive = positive, FailAt = failAt, Body = body, FixedRevision = row.FixedMaterialRevision,
                SelectedBefore = row, RosterBefore = rosterBefore, BeforeRows = before, BeforeGlobals = globals, BeforeRevision = revision,
                AfterRows = Rows(sql), AfterGlobals = Read(sql, "SELECT globals_json FROM cn100_world"), AfterRevision = Revision(sql),
                SelectedAfter = session.Selected, RosterAfter = session.Roster.ToArray(), AcceptedAfter = session.AcceptedQuests.ToArray(),
                Attempts = attempts, Frames = frames, session.TransportFailed, Now = DateTimeOffset.UtcNow.ToUnixTimeSeconds() });
            session.Stream = null; unregister.Invoke(game, [session]);
        }
        Console.WriteLine("FIXTURE_CHECKPOINT creature_hatch_finish index=0");
        var forms = (Dictionary<uint, PetProgress.Form>)typeof(PetProgress).GetField("Forms", BindingFlags.Static | BindingFlags.NonPublic)!.GetValue(null)!;
        var thresholds = (uint[])typeof(PetProgress).GetField("Thresholds", BindingFlags.Static | BindingFlags.NonPublic)!.GetValue(null)!;
        var eggs = new SortedDictionary<uint, object?>();
        foreach (var pair in forms.Where(pair => pair.Value.Egg))
        {
            var pet = PetProgress.Hatch(new PetItem(0, pair.Key, 1)); eggs[pair.Key] = pet == null ? null : new { Output = pet.Item, Start = pet.Level };
        }
        System.IO.File.WriteAllBytes(output, JsonSerializer.SerializeToUtf8Bytes(new { Schema = 1, SourceCommit, RustCommit = rustCommit,
            Account = account, Cases = cases, PublicationCases = publications, Metadata = new { Thresholds = thresholds, Eggs = eggs } }));
        Console.WriteLine($"CSHARP_CREATURE_HATCH_SOURCE_PASS cases={cases.Count} publications={publications.Count} opcode=102 eggs={eggs.Count} actual=dispatch-core source=c1a8d2");
    }
}
