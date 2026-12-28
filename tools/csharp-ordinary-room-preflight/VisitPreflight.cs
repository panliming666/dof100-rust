using System.Reflection;
using System.Text.Json;
using FreshRoot;

internal static class VisitPreflight
{
    private static readonly uint[] Routes = [3, 5, 6, 7, 8, 9, 1000, 101, 102, 103, 104, 190, 191, 192, 193, 194];
    private static readonly string[] Cases = ["initial", "unconfirmed", "confirmed", "confirmedRepeat", "mismatchedCache", "otherCellCache"];

    private sealed class Counts
    {
        internal int Observations, Unchanged, Pending, PendingMatches;

        internal void Record(byte[] original, byte[] actual, GameSession session, (byte X, byte Y, uint Map) pending)
        {
            Observations++;
            if (original.SequenceEqual(actual)) Unchanged++;
            if (session.PendingRoom.HasValue) Pending++;
            if (session.PendingRoom == pending) PendingMatches++;
        }
    }

    internal static int Run()
    {
        try
        {
            var transform = typeof(GameServer).GetMethod("RoomVisitPacket", BindingFlags.Static | BindingFlags.NonPublic)
                ?? throw new InvalidDataException("missing fixed-source display conversion");
            byte[] Visit(GameSession session, byte[] display)
                => (byte[])(transform.Invoke(null, [session, display]) ?? throw new InvalidDataException());
            var results = Routes.Select(route =>
            {
                var rooms = Packets.DungeonRooms(route);
                var totals = Cases.Select(_ => new Counts()).ToArray();
                if (rooms.Length == 0) throw new InvalidDataException();
                foreach (var map in rooms)
                {
                    var display = Packets.StartMap(map, 1);
                    GameSession Empty() => new GameSession { DungeonId = route, MapId = map };

                    // Pure display state. No role, account, entry, combat,
                    // session I/O, authorization, or persisted data.
                    var session = Empty();
                    var initial = Visit(session, display);
                    var pending = session.PendingRoom ?? throw new InvalidDataException();
                    if (pending.Map != map) throw new InvalidDataException();
                    totals[0].Record(display, initial, session, pending);
                    totals[1].Record(display, Visit(session, display), session, pending);

                    session.LoadedRooms[(pending.X, pending.Y)] = pending.Map;
                    totals[2].Record(display, Visit(session, display), session, pending);
                    totals[3].Record(display, Visit(session, display), session, pending);

                    var wrong = Empty();
                    wrong.LoadedRooms[(pending.X, pending.Y)] = rooms.First(candidate => candidate != map);
                    totals[4].Record(display, Visit(wrong, display), wrong, pending);

                    var other = Empty();
                    for (var index = 0; index < rooms.Length; index++)
                    {
                        if (!Packets.TryOrdinaryRoomCoordinates(route, index, rooms[index], out var x, out var y)
                            || (x, y) == (pending.X, pending.Y))
                            continue;
                        other.LoadedRooms[(x, y)] = rooms[index];
                        break;
                    }
                    if (other.LoadedRooms.Count != 1) throw new InvalidDataException();
                    totals[5].Record(display, Visit(other, display), other, pending);
                }
                return new
                {
                    route,
                    cases = totals.Select((count, index) => new
                    {
                        @case = Cases[index],
                        observations = count.Observations,
                        unchanged = count.Unchanged,
                        pending = count.Pending,
                        pendingMatches = count.PendingMatches
                    }).ToArray()
                };
            }).ToArray();
            Console.WriteLine(JsonSerializer.Serialize(new
            {
                schema = 1,
                mode = "ordinaryVisit",
                sourceCommit = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f",
                routes = results
            }));
            return 0;
        }
        catch
        {
            Console.Error.WriteLine("ordinary-room-preflight: source visit summary failed");
            return 1;
        }
    }
}
