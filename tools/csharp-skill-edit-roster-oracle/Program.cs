using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

try
{
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
const string pin = "c1a8d2be81b08db83ca07f8595bc9188253f1f09";
const BindingFlags hidden = BindingFlags.Instance | BindingFlags.NonPublic;
if (args.Length != 1) throw new ArgumentException("Explicit private output path required");
string connection = Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION") ?? throw new InvalidDataException("Dedicated source connection required");
string secret = Environment.GetEnvironmentVariable("CN100_SYNTHETIC_LOGIN_SECRET") ?? "";
var options = new MySqlConnectionStringBuilder(connection);
if (options.Server != "127.0.0.1" || options.Port != 33360 || options.UserID != "cn100_audit" ||
    !Regex.IsMatch(options.Database, "^dnf100_skill_edit_roster_source_[0-9]+$") || !Regex.IsMatch(secret, "^[a-f0-9]{32}$"))
    throw new InvalidDataException("Dedicated source boundary");
string directory = Path.GetDirectoryName(Path.GetFullPath(args[0]))!;
Directory.CreateDirectory(directory);
var config = new AppConfig(); CharStore.InitializeMySql(config);
var log = new FileLog(Path.Combine(directory, "skill-edit-roster-source-log"));
var store = new CharStore(config, log, Path.Combine(directory, "skill-edit-roster-world"));
if (store.Counts() != (0, 0)) throw new InvalidDataException("Fresh source database required");
using var sql = new MySqlConnection(connection); sql.Open();
string Physical()
{
    string[] Read(string text) { using var command = new MySqlCommand(text, sql); using var reader = command.ExecuteReader(); var values = new List<string>(); while (reader.Read()) values.Add(reader.GetString(0)); return values.ToArray(); }
    return JsonSerializer.Serialize(new { Accounts = Read("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id"), Characters = Read("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id"), World = Read("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"), Documents = Read("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key") });
}
long Revision() { using var command = new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1", sql); return Convert.ToInt64(command.ExecuteScalar()); }
void ReplaceName(CharRow row)
{
    var file = typeof(CharStore).GetField("_file", hidden)!.GetValue(store)!;
    var next = file.GetType().GetMethod("StageRoster")!.Invoke(file, null)!;
    var rows = (List<CharRow>)next.GetType().GetProperty("Characters")!.GetValue(next)!;
    int index = rows.FindIndex(value => value.Id == row.Id);
    if (index < 0 || rows[index].StateJson != row.StateJson) throw new InvalidDataException("Original header-only precondition");
    rows[index] = row with { Name = $"Header{row.Id:D5}" };
    typeof(CharStore).GetMethod("SaveFile", hidden)!.Invoke(store, [next]);
}
async Task<byte[][]> Frames(MemoryStream stream)
{
    using var input = new MemoryStream(stream.ToArray(), false); var frames = new List<byte[]>();
    while (input.Position < input.Length) frames.Add(await Wire.ReadServerFrameAsync(input, CancellationToken.None));
    return frames.ToArray();
}
var dispatch = typeof(GameServer).GetMethod("DispatchAsync", hidden)!;
var daily = typeof(GameServer).GetMethod("RefreshDailyFatigueAsync", hidden)!;
var tickets = typeof(GameServer).GetMethod("ReconcileTicketProjectionAsync", hidden)!;
var render = typeof(GameServer).GetMethod("SkillPacketFor", hidden)!;
var cases = new List<object>(); int writes = 0, rejected = 0, sendFailures = 0;
foreach (ushort opcode in new ushort[] { 28, 331 })
foreach (string kind in new[] { "change", "same", "empty", "save-failure", "raw-conflict", "send-failure" })
{
    Console.WriteLine($"FIXTURE_CHECKPOINT skill_edit_roster_source index={cases.Count}");
    string owner = $"skill_cas_{cases.Count}";
    if (!store.CreateAccount(owner, secret)) throw new InvalidDataException("Original account creation");
    var created = store.CreateCharacter(owner, $"SkillCas{cases.Count:D2}", 0, 0, 0) ?? throw new InvalidDataException("Original character creation");
    var peer = store.CreateCharacter(owner, $"RosterPeer{cases.Count:D2}", 0, 1, 0) ?? throw new InvalidDataException("Original peer creation");
    string entryInput = Physical();
    var game = new GameServer(config, store, log, new AuthPending());
    using var stream = new FaultStream();
    var s = new GameSession { Authed = true, Account = owner, Roster = store.ListCharacters(owner), Phase = "CharacterList", NativeOptionsAccount = owner, Stream = stream, Perks = SoloPerks.Legacy, GamePort = 10019, IsLoopback = true };
    async Task Call(ushort op, byte[] payload)
    {
        await (Task)daily.Invoke(game, [stream, s])!;
        await (Task)tickets.Invoke(game, [stream, s, op])!;
        await (Task)dispatch.Invoke(game, [stream, s, "skill-edit-roster", op, payload])!;
    }
    await Call(4, [0, 0]);
    if (s.Selected == null || s.Phase != "Town" || !(bool)typeof(GameServer).GetMethod("CurrentPlayer", hidden)!.Invoke(game, [s])!)
        throw new InvalidDataException("Original C4/current-player prerequisite");
    var learned = CharStore.GetSkills(s.Selected);
    ushort skill = checked((ushort)learned.Keys.Where(id => id > 0 && id < ushort.MaxValue).Order().First());
    byte from = checked((byte)learned.Values.First(value => value.Slot is >= 0 and < 255).Slot);
    var empty = Enumerable.Range(0, 255).Where(slot => learned.Values.All(value => value.Slot != slot)).Take(2).Select(slot => (byte)slot).ToArray();
    if (empty.Length != 2) throw new InvalidDataException("Original character free slots");
    byte[] command = [1, (byte)skill, (byte)(skill >> 8), 1, 4];
    var setup = new List<object>();
    if (opcode == 331 && kind == "same")
    {
        await Call(331, command); setup.Add(new { Opcode = 331, Body = command });
        if (s.Selected == null) throw new InvalidDataException("Original command setup");
    }
    byte[] body = opcode == 331 ? kind == "empty" ? [0] : command :
        [0, kind == "empty" ? empty[0] : from, kind == "empty" ? empty[1] : kind == "same" ? from : empty[0], 255, 255, 255, 255, 0];
    var selected = s.Selected!;
    var rosterBefore = s.Roster.ToArray();
    var cachedPeer = rosterBefore.Single(value => value.Id == peer.Id);
    ReplaceName(cachedPeer);
    var physical = store.ListCharacters(owner).Single(value => value.Id == selected.Id);
    var changedPeer = store.ListCharacters(owner).Single(value => value.Id == peer.Id);
    if (physical != selected || changedPeer != (cachedPeer with { Name = $"Header{cachedPeer.Id:D5}" }))
        throw new InvalidDataException("Peer header-only change altered qualifications or Selected");
    if (kind == "raw-conflict")
    {
        physical = store.SetGold(owner, selected.Id, checked(CharStore.GetGold(physical) + 1)) ?? throw new InvalidDataException("Original conflicting state update");
        if (physical.StateJson == selected.StateJson) throw new InvalidDataException("Original raw conflict must differ");
    }
    string before = Physical(); long revision = Revision();
    byte[] panel = (byte[])render.Invoke(game, [s])!;
    bool fault = kind == "save-failure", sendFault = kind == "send-failure";
    if (fault) { using var create = new MySqlCommand("CREATE TRIGGER skill_cas_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic skill CAS save rejected'", sql); create.ExecuteNonQuery(); }
    stream.Reset(sendFault); string? error = null;
    try { await Call(opcode, body); }
    catch (IOException ex) when (sendFault) { error = ex.GetType().Name; }
    finally { if (fault) { using var drop = new MySqlCommand("DROP TRIGGER skill_cas_fault", sql); drop.ExecuteNonQuery(); } }
    bool success = kind is not ("save-failure" or "raw-conflict");
    bool write = success && kind != "empty" && (kind != "same" || opcode == 28);
    var frames = await Frames(stream); long delta = Revision() - revision;
    if (delta != (write ? 1 : 0) || (error != null) != sendFault) throw new InvalidDataException("Original CAS save/transport outcome");
    if (sendFault) { if (frames.Length != 0 || !s.TransportFailed) throw new InvalidDataException("Original ACK failure prefix"); }
    else if (frames.Length != 1 || frames[0][0] != 1 || BitConverter.ToUInt16(frames[0], 1) != opcode || frames[0][16] != (success ? 1 : 0))
        throw new InvalidDataException("Original CAS ACK");
    var afterPhysical = store.ListCharacters(owner).Single(value => value.Id == selected.Id);
    if (!s.Roster.SequenceEqual(rosterBefore.Select(value => value.Id == selected.Id ? s.Selected! : value)))
        throw new InvalidDataException("Source only replaces its selected roster row");
    if (write ? afterPhysical.Name != selected.Name || s.Selected!.Name != selected.Name : Physical() != before || s.Selected != selected)
        throw new InvalidDataException("Original old Selected header adoption / zero-write preservation");
    if (write) writes++; if (!success) rejected++; if (sendFault) sendFailures++;
    string after = Physical(); var resultSelected = s.Selected; var resultRoster = s.Roster.ToArray();
    byte[] afterPanel = (byte[])render.Invoke(game, [s])!;
    object? follow = null;
    if (!sendFault)
    {
        // Directly choose the cached sibling. C7 would deliberately refresh
        // the roster and would erase precisely the stale-cache distinction.
        stream.Reset(false); long followRevision = Revision();
        await Call(4, BitConverter.GetBytes(checked((ushort)Array.FindIndex(resultRoster, value => value.Id == peer.Id))));
        var followFrames = await Frames(stream);
        var names = followFrames.Where(frame => frame.Length >= 167 && frame[0] == 0 && BitConverter.ToUInt16(frame, 1) == 2 && frame[16] == 0 && BitConverter.ToUInt16(frame, 161) == peer.Id)
            .Select(frame => Encoding.GetEncoding(54936).GetString(frame, 167, checked((int)BitConverter.ToUInt32(frame, 163)))).ToArray();
        if (s.Selected?.Id != peer.Id || s.Selected.Name != cachedPeer.Name || names.Length == 0 || names.Any(name => name != cachedPeer.Name))
            throw new InvalidDataException("Original direct C4 uses cached sibling name");
        follow = new { Selected = s.Selected, Physical = store.ListCharacters(owner).Single(value => value.Id == peer.Id), Names = names, RevisionDelta = Revision() - followRevision, Frames = followFrames };
    }
    cases.Add(new { Name = $"{opcode}-{kind}", Owner = owner, Opcode = opcode, Kind = kind, Body = body, Now = DateTimeOffset.UtcNow.ToUnixTimeSeconds(), Fault = fault, SendFault = sendFault, Error = error, Write = write, Success = success, EntryInput = entryInput, Setup = setup, RosterBefore = rosterBefore, Roster = resultRoster, PeerBefore = cachedPeer, PeerPhysical = changedPeer, SelectedBefore = selected, Selected = resultSelected, PhysicalBefore = physical, PhysicalAfter = afterPhysical, Before = before, After = after, BeforePanel = panel, AfterPanel = afterPanel, Frames = frames, Follow = follow, LoginBody = JsonSerializer.SerializeToUtf8Bytes(new { account = owner, password = secret, mac = "aabbccddeeca" }) });
}
if (cases.Count != 12 || writes != 5 || rejected != 4 || sendFailures != 2) throw new InvalidDataException("Source CAS coverage");
File.WriteAllBytes(args[0], JsonSerializer.SerializeToUtf8Bytes(new { SourceCommit = pin, Cases = cases }));
Console.WriteLine("CSHARP_SKILL_EDIT_ROSTER_PASS cases=12 writes=5 rejected=4 send-failures=2 original-c4=true cached-peer=true raw-conflict=true");
}
catch
{
    Console.Error.WriteLine("CSHARP_SKILL_EDIT_ROSTER_FAIL unhandled=true");
    Environment.ExitCode = 1;
}

sealed class FaultStream : MemoryStream
{
    bool fault;
    public void Reset(bool value) { fault = value; SetLength(0); Position = 0; }
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer, CancellationToken token = default)
    { if (fault) throw new IOException("Synthetic skill CAS ACK failure"); return base.WriteAsync(buffer, token); }
}
