using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class NativeSkillPresetOracle
{
    private const BindingFlags Private = BindingFlags.Instance | BindingFlags.NonPublic;
    private const string SourceCommit = "c1a8d2be81b08db83ca07f8595bc9188253f1f09";
    private sealed record Spec(string Name, byte[] Body, int Prepare = 0, bool Fault = false);
    private static byte[] Body(params (ushort Skill, byte Refund, byte Count)[] rows)
    {
        var bytes = new List<byte> { 255, checked((byte)rows.Length) };
        foreach (var row in rows) { Wire.PutU16(bytes, row.Skill); bytes.Add(row.Refund); bytes.Add(row.Count); }
        bytes.Add(3); return bytes.ToArray();
    }
    private static JsonElement Read(string connection, string statement)
    {
        using var db = new MySqlConnection(connection); db.Open();
        using var command = new MySqlCommand(statement, db);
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
            throw new InvalidOperationException("Isolated skill preset fixture required");
        if (Environment.GetEnvironmentVariable("SOURCE_COMMIT") != SourceCommit)
            throw new InvalidOperationException("Skill preset source commit mismatch");
        string rustCommit = Environment.GetEnvironmentVariable("RUST_COMMIT") ?? "";
        if (!Regex.IsMatch(rustCommit, "^[0-9a-f]{40}$")) throw new InvalidOperationException("Rust commit missing");
        string output = Path.GetFullPath(outputFile); Directory.CreateDirectory(Path.GetDirectoryName(output)!);
        var log = new FileLog(Path.Combine(Path.GetDirectoryName(output)!, "skill-preset-log"));
        var config = new AppConfig(); CharStore.InitializeMySql(config);
        var initial = new CharStore(config, log, Path.Combine(Path.GetDirectoryName(output)!, "skill-preset-source"));
        if (initial.Counts() != (0, 0) || !initial.CreateAccount("preset_account", FixtureCredentials.LoginSecret))
            throw new InvalidOperationException("Skill preset account seed failed");
        var seed = initial.CreateCharacter("preset_account", "SkillPreset", 0, 0, 0)!;
        var state = JsonNode.Parse(seed.StateJson)!.AsObject();
        state["level"] = 20; state["exp"] = CharStore.TotalExpForLevel(20);
        state["skills"] = JsonSerializer.SerializeToNode(SkillBranches.Initial(0, 20, 0));
        state["sp_spent"] = 0; state["tutorial_finished"] = true;
        var commit = typeof(CharStore).GetMethod("CommitCharacterState", Private, null,
            [typeof(CharRow), typeof(string), typeof(int)], null)!;
        seed = (CharRow)commit.Invoke(initial, [seed, state.ToJsonString(), 20])!;
        var account = Read(options.ConnectionString, "SELECT snapshot_json FROM cn100_accounts");
        var specs = new Spec[] {
            new("bulk-cap-clamp", Body((179, 0, 255), (5, 0, 1))),
            new("floor-noop-keeps-other", Body((179, 1, 255), (5, 0, 1))),
            new("refund-clamps-at-floor", Body((179, 1, 255), (5, 0, 1)), 1),
            new("cap-noop-keeps-other", Body((179, 0, 255), (5, 0, 1)), 2),
            new("all-noops-rejected", Body((179, 0, 255), (5, 1, 255)), 2),
            new("single-cap-still-rejected", Body((179, 0, 255))),
            new("single-floor-still-rejected", Body((179, 1, 255))),
            new("protected-row-rejects-whole-preset", Body((179, 0, 255), (174, 0, 1))),
            new("duplicate-row-rejects-whole-preset", Body((179, 0, 255), (179, 0, 1))),
            new("zero-delta-rejects-whole-preset", Body((179, 0, 255), (5, 0, 0))),
            new("refund-too-large-single-still-rejected", Body((179, 1, 255)), 1),
            new("save-failure-preserves-all-ranks", Body((179, 0, 255), (5, 0, 1)), Fault: true)
        };
        var core = typeof(GameServer).GetMethod("DispatchCoreAsync", Private)!;
        var register = typeof(GameServer).GetMethod("RegisterOnline", Private)!;
        var unregister = typeof(GameServer).GetMethod("UnregisterOnline", Private)!;
        var cases = new List<object>();
        foreach (var spec in specs)
        {
            var fixture = NativeGameOracle.PreviewStore(options.ConnectionString, log, Path.Combine(Path.GetDirectoryName(output)!, "skill-preset-preview"));
            string sql = Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var row = fixture.Store.FindCharacter(seed.Id)!;
            using var stream = new MemoryStream();
            var session = new GameSession { Authed = true, Account = row.AccountId, Selected = row,
                Roster = fixture.Store.ListCharacters(row.AccountId), Phase = "Town", Perks = SoloPerks.Legacy,
                GamePort = 10019, Stream = stream };
            var game = new GameServer(fixture.Config, fixture.Store, log, new AuthPending()); register.Invoke(game, [session]);
            async Task Dispatch(byte[] body)
            {
                var arguments = new object?[core.GetParameters().Length]; arguments[0] = stream;
                arguments[1] = session; arguments[2] = "skill-preset-fixture"; arguments[3] = (ushort)29; arguments[4] = body;
                await (Task)core.Invoke(game, arguments)!;
            }
            if (spec.Prepare != 0)
            {
                int current = CharStore.GetSkills(row)[179].Level;
                int cap = SkillCatalog.Cap(SkillBranches.Get(0, 179, 0)!, row.Level);
                int delta = spec.Prepare == 1 ? 2 : cap - current;
                if (delta <= 0 || delta > 255) throw new InvalidDataException("Invalid original preset preparation");
                await Dispatch(Body((179, 0, (byte)delta)));
                var prepared = await Frames(stream);
                if (prepared[0][16] != 1) throw new InvalidDataException("Original training preparation rejected");
                row = session.Selected!; stream.SetLength(0); stream.Position = 0;
            }
            var physical = Read(sql, "SELECT snapshot_json FROM cn100_characters");
            var globals = Read(sql, "SELECT globals_json FROM cn100_world");
            long revision = Revision(sql);
            if (spec.Fault) Sql(sql, "CREATE TRIGGER skill_preset_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic preset save rejected'");
            try { await Dispatch(spec.Body); } finally { if (spec.Fault) Sql(sql, "DROP TRIGGER skill_preset_fault"); }
            var frames = await Frames(stream);
            if (frames.Length != 2 || frames[0][0] != 1 || BitConverter.ToUInt16(frames[0], 1) != 29 ||
                frames[1][0] != 0 || BitConverter.ToUInt16(frames[1], 1) != 19)
                throw new InvalidDataException("Original preset response order differs");
            bool mustSucceed = spec.Name is "bulk-cap-clamp" or "floor-noop-keeps-other" or "refund-clamps-at-floor" or "cap-noop-keeps-other";
            if ((frames[0][16] == 1) != mustSucceed) throw new InvalidDataException("Original preset fixture missed its target branch: " + spec.Name);
            var after = Read(sql, "SELECT snapshot_json FROM cn100_characters");
            long afterRevision = Revision(sql); var selectedAfter = session.Selected;
            var afterGlobals = Read(sql, "SELECT globals_json FROM cn100_world");
            object? repeated = null;
            if (spec.Name == "bulk-cap-clamp")
            {
                stream.SetLength(0); stream.Position = 0; await Dispatch(spec.Body);
                repeated = new { Frames = await Frames(stream), PhysicalAfter = Read(sql, "SELECT snapshot_json FROM cn100_characters"),
                    AfterRevision = Revision(sql), SelectedAfter = session.Selected, AfterGlobals = Read(sql, "SELECT globals_json FROM cn100_world") };
                if (Revision(sql) != afterRevision + 1) throw new InvalidDataException("Repeated C29 delta should train the remaining skill again");
            }
            cases.Add(new { spec.Name, Body = spec.Body, spec.Fault, SelectedBefore = row, SelectedAfter = selectedAfter,
                PhysicalBefore = physical, PhysicalAfter = after, BeforeGlobals = globals, AfterGlobals = afterGlobals,
                BeforeRevision = revision, AfterRevision = afterRevision, Frames = frames, Repeated = repeated,
                Now = DateTimeOffset.UtcNow.ToUnixTimeSeconds() });
            session.Stream = null; unregister.Invoke(game, [session]);
        }
        var ranks = new List<object>();
        foreach (int current in new[] { 0, 1, 7, 9, 12, 255, int.MaxValue })
        foreach (int requested in new[] { 1, 2, 255 })
        foreach (bool refund in new[] { false, true })
        foreach (int floor in new[] { 0, 1, 7 })
        foreach (int cap in new[] { 0, 1, 10, 255 })
        foreach (bool batch in new[] { false, true })
            ranks.Add(new { Current = current, Requested = requested, Refund = refund, Floor = floor, Cap = cap, Batch = batch,
                Target = GameServer.PlannedRank(current, requested, refund, floor, cap, batch) });
        System.IO.File.WriteAllBytes(output, JsonSerializer.SerializeToUtf8Bytes(new { Schema = 1, SourceCommit, RustCommit = rustCommit, Account = account, Cases = cases, Ranks = ranks }));
        Console.WriteLine($"CSHARP_SKILL_PRESET_SOURCE_PASS cases={cases.Count} ranks={ranks.Count} opcode=29 source=c1a8d2 batch=clamp single=strict");
    }
}
