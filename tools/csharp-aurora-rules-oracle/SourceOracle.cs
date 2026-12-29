using FreshRoot;
using MySqlConnector;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

internal static class NativeAuroraSourceOracle
{
    private const BindingFlags Private = BindingFlags.Instance | BindingFlags.NonPublic;
    internal static string Stage { get; private set; } = "preflight";
    private sealed class ObservedStream : MemoryStream
    {
        internal Action<byte[]>? BeforeFrame;
        public override ValueTask WriteAsync(ReadOnlyMemory<byte> bytes, CancellationToken token = default)
        { BeforeFrame?.Invoke(bytes.ToArray()); base.Write(bytes.Span); return ValueTask.CompletedTask; }
        public override Task WriteAsync(byte[] bytes, int offset, int count, CancellationToken token)
        { BeforeFrame?.Invoke(bytes.AsSpan(offset, count).ToArray()); base.Write(bytes, offset, count); return Task.CompletedTask; }
    }
    internal static async Task<object> Read(string directory)
    {
        string connection = Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION") ?? "";
        var options = new MySqlConnectionStringBuilder(connection);
        if (options.Server != "127.0.0.1" || options.Port != 33360 ||
            !(options.UserID == "cn100_audit" || Regex.IsMatch(options.UserID, "^cn100_aurora_[a-f0-9]{12}$")) ||
            !Regex.IsMatch(options.Database, "^dnf100_aurora_source_[0-9]+$"))
            throw new InvalidDataException("Explicit isolated aurora Source database");
        var config = new AppConfig(); CharStore.InitializeMySql(config);
        var log = new FileLog(Path.Combine(directory, "source-log"));
        var store = new CharStore(config, log, Path.Combine(directory, "source-world"));
        if (store.Counts() != (0, 0)) throw new InvalidDataException("Fresh aurora Source database");
        using var sql = new MySqlConnection(connection); sql.Open();
        void Sql(string command) { using var q = new MySqlCommand(command, sql); q.ExecuteNonQuery(); }
        string Scalar(string command) { using var q = new MySqlCommand(command, sql); return Convert.ToString(q.ExecuteScalar())!; }
        JsonElement[] Rows(string command)
        {
            using var q = new MySqlCommand(command, sql); using var reader = q.ExecuteReader();
            var rows = new List<JsonElement>(); while (reader.Read()) rows.Add(JsonSerializer.Deserialize<JsonElement>(reader.GetString(0)));
            return rows.ToArray();
        }
        long Revision() => long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1"));
        object Snapshot() => new
        {
            Accounts = Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value"),
            Characters = Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value"),
            Revision = Revision(), Globals = JsonSerializer.Deserialize<JsonElement>(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1")),
            Documents = Rows("SELECT JSON_OBJECT('Key',document_key,'Revision',revision,'Payload',CAST(payload AS JSON)) FROM cn100_documents ORDER BY document_key")
        };
        string Physical() => JsonSerializer.Serialize(Snapshot());
        var commit = typeof(CharStore).GetMethod("CommitCharacterState", Private, null, [typeof(CharRow), typeof(string)], null)!;
        var dispatch = typeof(GameServer).GetMethod("DispatchTestSerializedAsync", Private)!;
        async Task<byte[][]> Dispatch(GameServer host, GameSession session, MemoryStream stream, ushort opcode, byte[] body)
        {
            stream.SetLength(0); stream.Position = 0;
            var arguments = new object?[dispatch.GetParameters().Length];
            arguments[0] = stream; arguments[1] = session; arguments[2] = "aurora-source"; arguments[3] = opcode; arguments[4] = body;
            await (Task)dispatch.Invoke(host, arguments)!;
            using var capture = new MemoryStream(stream.ToArray(), writable: false); var frames = new List<byte[]>();
            while (capture.Position < capture.Length) frames.Add(await Wire.ReadServerFrameAsync(capture, CancellationToken.None));
            return frames.ToArray();
        }
        byte[] Move(byte firstList, ushort first, uint firstItem, byte secondList, ushort second, uint secondItem)
        {
            var body = new byte[28]; body[0] = firstList; BitConverter.GetBytes(first).CopyTo(body, 1);
            BitConverter.GetBytes(firstItem).CopyTo(body, 3); BitConverter.GetBytes(1u).CopyTo(body, 7);
            body[11] = secondList; BitConverter.GetBytes(second).CopyTo(body, 12); BitConverter.GetBytes(secondItem).CopyTo(body, 14);
            return body;
        }
        var families = new List<object>(); int total = 0, commits = 0, heroCommits = 0;
        for (int job = 0; job < 16; job++)
        {
            Stage = "create-family-" + job;
            string owner = "aurora_owner_" + job;
            if (!store.CreateAccount(owner, "economy-test-only")) throw new InvalidDataException("Source aurora account");
            var role = store.CreateCharacter(owner, "Aura" + job, job: job, slot: 0) ?? throw new InvalidDataException("Source aurora character");
            var peer = store.CreateCharacter(owner, "Peer" + job, job: job, slot: 1) ?? throw new InvalidDataException("Source aurora peer");
            if (role.Job != job || peer.Job != job || role.Slot != 0 || peer.Slot != 1)
                throw new InvalidDataException("Source actual job and roster positions");
            Stage = "seed-family-" + job;
            var state = JsonNode.Parse(role.StateJson)!.AsObject();
            state["tutorial_finished"] = true; state["accepted_quests"] = new JsonArray(); state["completed_quests"] = new JsonArray();
            state["avatar_inventory"] = new JsonArray(Enumerable.Range(0, 4).Select(index => (JsonNode)new JsonArray(index, 401590160L + index, 3, 123 + index, 1, index)).ToArray());
            state["worn_avatars"] = new JsonArray(); state.Remove("skill_switch_cn");
            // Instance data belongs to the worn/bag copy throughout the real operation.
            state["avatar_dyes"] = new JsonObject { ["0"] = new JsonObject { ["Item"] = 401590160, ["Period"] = 3, ["Started"] = 123, ["Color"] = 24 } };
            state["equipment"] = new JsonArray((state["equipment"]?.AsArray() ?? new JsonArray())
                .Where(value => value is not JsonArray tuple || tuple[0]!.GetValue<int>() is not (9 or 24)).Select(value => value?.DeepClone()).ToArray());
            if (commit.Invoke(store, [store.FindCharacter(role.Id)!, state.ToJsonString()]) == null) throw new InvalidDataException("Source aurora seed");
            GameSession Session(Stream stream) => new() { Authed = true, Account = owner, Roster = store.ListCharacters(owner),
                Phase = "CharacterList", Town = 38, Area = 1, Stream = stream, Perks = SoloPerks.Legacy, GamePort = 10019, IsLoopback = true };
            var warmGame = new GameServer(config, store, log, new AuthPending());
            using (var warmWire = new MemoryStream())
            {
                Stage = "warm-c4-" + job;
                var warm = Session(warmWire); var frames = await Dispatch(warmGame, warm, warmWire, 4, [0, 0]);
                if (!frames.Any(frame => frame[0] == 1 && BitConverter.ToUInt16(frame, 1) == 4 && frame[16] == 1)) throw new InvalidDataException("Warm source C4");
                await Dispatch(warmGame, warm, warmWire, 7, []);
            }
            var initial = Snapshot(); long now = DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            var game = new GameServer(config, store, log, new AuthPending()); using var wire = new ObservedStream(); var actor = Session(wire);
            Stage = "actual-c4-" + job;
            var entry = await Dispatch(game, actor, wire, 4, [0, 0]);
            if (!entry.Any(frame => frame[0] == 1 && BitConverter.ToUInt16(frame, 1) == 4 && frame[16] == 1)) throw new InvalidDataException("Source C4");
            var selected = Snapshot(); var steps = new List<object>();
            async Task Step(string name, byte[] body, bool saved = false, bool fault = false)
            {
                Stage = "command-" + job + "-" + name;
                long revision = Revision(); var before = Snapshot(); string physical = Physical(); var selectedBefore = actor.Selected!;
                long? coreRevision = null; object? coreAfter = null;
                wire.BeforeFrame = frame =>
                {
                    if (frame.Length > 16 && frame[0] == 1 && BitConverter.ToUInt16(frame, 1) == 19 && frame[16] == 1)
                    { coreRevision = Revision(); coreAfter = Snapshot(); }
                };
                if (fault) Sql("CREATE TRIGGER aurora_move_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated aurora failure'");
                byte[][] frames;
                try { frames = await Dispatch(game, actor, wire, 19, body); }
                finally { wire.BeforeFrame = null; if (fault) Sql("DROP TRIGGER aurora_move_fault"); }
                bool heroChanged = saved && AradRoster.HeroChanged(selectedBefore, actor.Selected!);
                if (saved)
                {
                    if (coreRevision != revision + 1 || coreAfter == null || Revision() != coreRevision + (heroChanged ? 1 : 0) ||
                        frames.Count(frame => frame[0] == 0 && BitConverter.ToUInt16(frame, 1) == 1880) != (heroChanged ? 1 : 0) ||
                        frames.Count(frame => frame[0] == 0 && BitConverter.ToUInt16(frame, 1) == 1879) != (heroChanged ? 1 : 0))
                        throw new InvalidDataException("Source aurora save witness");
                    commits++; if (heroChanged) heroCommits++;
                }
                else if (coreRevision != null || coreAfter != null || Physical() != physical || frames.Length != 1 || frames[0][16] != 0)
                    throw new InvalidDataException("Source aurora rejection witness");
                steps.Add(new { Name = name, Body = body, Frames = frames, Before = before, CoreAfter = coreAfter,
                    CoreRevision = coreRevision, HeroChanged = heroChanged, After = Snapshot(), Saved = saved, SqlFault = fault }); total++;
            }
            for (ushort index = 0; index < 4; index++)
            {
                uint item = 401590160u + index;
                await Step("wrong-part-" + index, Move(1, index, item, 3, 0, 0));
                await Step("sql-fault-" + index, Move(1, index, item, 3, 9, 0), fault: true);
                await Step("wear-" + index, Move(1, index, item, 3, 9, 0), saved: true);
                await Step("repeat-wear-" + index, Move(1, index, item, 3, 9, 0));
                await Step("remove-" + index, Move(3, 9, item, 1, index, 0), saved: true);
            }
            await Step("persist-worn", Move(1, 3, 401590163, 3, 9, 0), saved: true);
            var beforeRelog = Snapshot(); await Dispatch(game, actor, wire, 7, []);
            var relog = await Dispatch(game, actor, wire, 4, [0, 0]);
            if (!relog.Any(frame => frame[0] == 1 && BitConverter.ToUInt16(frame, 1) == 4 && frame[16] == 1) ||
                !CharStore.GetWornAvatars(actor.Selected!).Any(avatar => avatar.ItemId == 401590163)) throw new InvalidDataException("Source worn relog");
            var afterRelog = Snapshot(); await Step("remove-after-relog", Move(3, 9, 401590163, 1, 3, 0), saved: true);
            await Dispatch(game, actor, wire, 7, []);
            families.Add(new { Job = job, Owner = owner, Now = now, Initial = initial, Selected = selected, Steps = steps,
                BeforeRelog = beforeRelog, AfterRelog = afterRelog, Relog = relog, Final = Snapshot() });
            Console.WriteLine("FIXTURE_CHECKPOINT aurora_family index=" + job);
        }
        if (total != 352 || commits != 160 || heroCommits != 20) throw new InvalidDataException("Aurora source case accounting");
        Console.WriteLine("CSHARP_C1_AURORA_NETWORK_PASS families=16 steps=352 commits=160");
        Stage = "post-hero-failure-setup";
        const string failureOwner = "aurora_post_failure";
        if (!store.CreateAccount(failureOwner, "economy-test-only")) throw new InvalidDataException("Post failure owner");
        var failureRole = store.CreateCharacter(failureOwner, "LateAura", job: 9, slot: 0) ?? throw new InvalidDataException("Post failure role");
        _ = store.CreateCharacter(failureOwner, "LatePeer", job: 9, slot: 1) ?? throw new InvalidDataException("Post failure peer");
        var failureState = JsonNode.Parse(failureRole.StateJson)!.AsObject();
        failureState["tutorial_finished"] = true; failureState["accepted_quests"] = new JsonArray(); failureState["completed_quests"] = new JsonArray();
        failureState["avatar_inventory"] = new JsonArray(new JsonArray(0, 401590160, 3, 123, 1, 0));
        failureState["worn_avatars"] = new JsonArray();
        if (commit.Invoke(store, [failureRole, failureState.ToJsonString()]) == null) throw new InvalidDataException("Post failure source seed");
        var failureGame = new GameServer(config, store, log, new AuthPending()); using var failureWire = new ObservedStream();
        GameSession FailureSession() => new() { Authed = true, Account = failureOwner, Roster = store.ListCharacters(failureOwner),
            Phase = "CharacterList", Town = 38, Area = 1, Stream = failureWire, Perks = SoloPerks.Legacy, GamePort = 10019, IsLoopback = true };
        var failureSession = FailureSession(); await Dispatch(failureGame, failureSession, failureWire, 4, [0, 0]);
        await Dispatch(failureGame, failureSession, failureWire, 7, []);
        var failureInitial = Snapshot(); long failureNow = DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        failureSession = FailureSession(); await Dispatch(failureGame, failureSession, failureWire, 4, [0, 0]);
        var failureBefore = Snapshot(); long failureRevision = Revision(); var failureSelected = failureSession.Selected!;
        object? failureCore = null; long? failureCoreRevision = null;
        failureWire.BeforeFrame = frame =>
        {
            if (frame.Length > 16 && frame[0] == 1 && BitConverter.ToUInt16(frame, 1) == 19 && frame[16] == 1)
            { failureCoreRevision = Revision(); failureCore = Snapshot(); }
        };
        const string aradPath = "$.AdventureAccounts.aurora_post_failure.AradState";
        Sql($"CREATE TRIGGER aurora_post_fault BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN IF NOT (JSON_UNQUOTE(JSON_EXTRACT(NEW.globals_json,'{aradPath}')) <=> JSON_UNQUOTE(JSON_EXTRACT(OLD.globals_json,'{aradPath}'))) THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated post hero failure'; END IF; END");
        byte[][] failureFrames = []; string? failureError = null; byte[] failureBody = Move(1, 0, 401590160, 3, 9, 0);
        try { failureFrames = await Dispatch(failureGame, failureSession, failureWire, 19, failureBody); }
        catch (Exception exception)
        {
            failureError = (exception is TargetInvocationException ? exception.InnerException! : exception).GetType().Name;
            using var copy = new MemoryStream(failureWire.ToArray(), writable: false); var prefix = new List<byte[]>();
            while (copy.Position < copy.Length) prefix.Add(await Wire.ReadServerFrameAsync(copy, CancellationToken.None));
            failureFrames = prefix.ToArray();
        }
        finally { failureWire.BeforeFrame = null; Sql("DROP TRIGGER aurora_post_fault"); }
        var failureAfter = Snapshot();
        if (failureError == null || failureCoreRevision != failureRevision + 1 || Revision() != failureCoreRevision ||
            failureCore == null || JsonSerializer.Serialize(failureCore) != JsonSerializer.Serialize(failureAfter) ||
            !AradRoster.HeroChanged(failureSelected, failureSession.Selected!) || failureFrames.Length != 5 ||
            failureFrames.Any(frame => frame[0] == 0 && BitConverter.ToUInt16(frame, 1) is 1880 or 1879))
            throw new InvalidDataException("Original post failure preserves committed core and prefix");
        await Dispatch(failureGame, failureSession, failureWire, 7, []);
        failureSession = FailureSession(); var failureRelog = await Dispatch(failureGame, failureSession, failureWire, 4, [0, 0]);
        var failureAfterRelog = Snapshot(); long repeatRevision = Revision(); string repeatPhysical = Physical();
        var failureRepeated = await Dispatch(failureGame, failureSession, failureWire, 19, failureBody);
        if (Revision() != repeatRevision || Physical() != repeatPhysical || failureRepeated.Length != 1 || failureRepeated[0][16] != 0)
            throw new InvalidDataException("Original post failure reconnect duplicate is zero write");
        var failureFinal = Snapshot(); await Dispatch(failureGame, failureSession, failureWire, 7, []);
        Console.WriteLine("CSHARP_C1_AURORA_POST_FAILURE_PASS cases=1 core-committed=true hero-rolled-back=true prefix=5 repeat=zero-write");
        return new { Families = families, Steps = total, Commits = commits, HeroCommits = heroCommits,
            PostFailure = new { Owner = failureOwner, Now = failureNow, Initial = failureInitial, Before = failureBefore,
                Body = failureBody, CoreAfter = failureCore, After = failureAfter, Error = failureError, Frames = failureFrames,
                Relog = failureRelog, AfterRelog = failureAfterRelog, Repeated = failureRepeated, Final = failureFinal } };
    }
}
