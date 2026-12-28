using System.Text.Json;
using FreshRoot;

if (args.Length == 1 && args[0] == "--visit-summary")
    return VisitPreflight.Run();

if (args.Length != 1 || args[0] != "--summary")
{
    Console.Error.WriteLine("ordinary-room-preflight: expected --summary or --visit-summary");
    return 2;
}

try
{
    // Pure, fixed, already registered ordinary routes only. No gameplay session,
    // sockets, role data, raw coordinates, packets, actor data or reward output.
    uint[] routes = [3, 5, 6, 7, 8, 9, 1000, 101, 102, 103, 104, 190, 191, 192, 193, 194];
    var result = routes.Select(route =>
    {
        var rooms = Packets.DungeonRooms(route);
        var coordinates = new HashSet<(byte, byte)>();
        var known = 0;
        var roundTrips = 0;
        for (var index = 0; index < rooms.Length; index++)
        {
            if (!Packets.TryOrdinaryRoomCoordinates(route, index, rooms[index], out var x, out var y))
                continue;
            known++;
            coordinates.Add((x, y));
            var resolved = Packets.RoomAt(route, x, y);
            if (resolved.MapId == rooms[index] && resolved.Index == index)
                roundTrips++;
        }
        return new
        {
            route,
            rooms = rooms.Length,
            uniqueRooms = rooms.Distinct().Count(),
            knownCoordinates = known,
            uniqueCoordinates = coordinates.Count,
            roundTrips,
            bossRooms = rooms.Count(Packets.IsBossRoom)
        };
    }).ToArray();

    Console.WriteLine(JsonSerializer.Serialize(new
    {
        schema = 1,
        sourceCommit = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f",
        routes = result
    }));
    return 0;
}
catch
{
    Console.Error.WriteLine("ordinary-room-preflight: source catalog failed");
    return 1;
}
