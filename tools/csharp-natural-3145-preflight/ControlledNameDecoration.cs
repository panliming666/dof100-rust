using System.Buffers.Binary;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

// Explicitly controlled existing visual holding for a fresh isolated role.
// No natural purchase history, currency charge, grant, renewal, or clock
// override is claimed. Subsequent normal selection is the original host.
internal static class ControlledNameDecoration
{
    private static void Check(bool ok)
    {
        if (!ok) throw new InvalidDataException("controlled name decoration assertion");
    }
    private static void Observe(byte[][] frames, uint item, uint until)
    {
        var tag = new byte[8];
        BitConverter.GetBytes(item).CopyTo(tag, 0);
        BitConverter.GetBytes(until).CopyTo(tag, 4);
        var views = frames.Where(f => f.Length > 16 && f[0] == 0 &&
            BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1)) == 2 &&
            f[16] is 0 or 1).Take(4).ToArray();
        Check(views.Length == 4 && views.Select(f => f[16]).SequenceEqual(new byte[]{0,1,0,1}));
        for (int i=0;i<views.Length;i++)
        {
            // The pure original source counterpart checks exact positions.
            // Here all actual owner views are independently observed; a
            // variable actor name/equipment row is not used as an offset.
            var frame = views[i];
            int count = 0;
            for (int j=16;j<=frame.Length-tag.Length;j++)
                if (frame.AsSpan(j,tag.Length).SequenceEqual(tag)) ++count;
            Check(count == (i == 1 ? 0 : 1));
        }
    }
    internal static async Task<object> RunAsync(CharStore store,CharRow born,
        Func<Physical> capture,Func<Physical,CharRow?> role,Func<Physical,GameSession?> current,
        Func<string,ushort,byte[],bool,Task<byte[][]>> step,Action<string> phase,
        string sourceCommit,string rustCommit)
    {
        phase("name-decoration-prior");
        var before = capture();
        Check(before.Accounts.Length == 1 && before.Characters.Length == 1 &&
            current(before) == null && role(before) == born && born.Job == 9 &&
            born.Level == 1 && !CharStore.IsTutorialFinished(born));
        var runtime = store.FindCharacter(born.Id);
        Check(runtime != null && runtime.Id == born.Id && runtime.AccountId == born.AccountId &&
            JsonSerializer.Serialize(runtime) == JsonSerializer.Serialize(born));
        uint item = 2681313, until = checked((uint)DateTimeOffset.UtcNow.ToUnixTimeSeconds()+3600);
        Check(CharStore.NameTagCard(item) && CharStore.CurrentNameTag(born) == (0u,0u));
        var state = JsonNode.Parse(runtime!.StateJson)!.AsObject();
        Check(!state.ContainsKey("name_tag"));
        state["name_tag"] = JsonSerializer.SerializeToNode(new {item,until});
        var commit = typeof(CharStore).GetMethod("CommitCharacterState",
            BindingFlags.Instance | BindingFlags.NonPublic,null,
            [typeof(CharRow),typeof(string),typeof(int)],null)!;
        phase("name-decoration-prior-save");
        var saved = (CharRow?)commit.Invoke(store,[runtime,state.ToJsonString(),born.Level]);
        Check(saved != null && CharStore.CurrentNameTag(saved) == (item,until));
        var stored = capture();
        phase("name-decoration-prior-readback");
        Check(stored.Revision == before.Revision+1 && stored.Accounts.SequenceEqual(before.Accounts) &&
            stored.Documents.SequenceEqual(before.Documents) &&
            JsonSerializer.Serialize(role(stored)) == JsonSerializer.Serialize(saved));
        var expectedGlobals=JsonNode.Parse(before.Globals)!.AsObject();
        var wallets=expectedGlobals["AccountCera"]!.AsObject();
        Check(CharStore.GetCera(born)==0 && CharStore.GetCera(saved!)==0 &&
            wallets.All(p=>p.Key==born.AccountId && p.Value?.GetValue<int>()==0));
        if(!wallets.ContainsKey(born.AccountId))wallets[born.AccountId]=0;
        Check(JsonNode.DeepEquals(expectedGlobals,JsonNode.Parse(stored.Globals)));
        var expectedRow = JsonNode.Parse(born.StateJson)!.AsObject();
        expectedRow["name_tag"] = JsonSerializer.SerializeToNode(new {item,until});
        Check(JsonNode.DeepEquals(expectedRow,JsonNode.Parse(saved!.StateJson)));
        var first = await step("name-decoration-select",4,[0,0],false);
        var firstPhysical=capture();
        Check(current(firstPhysical)?.Phase=="Town");
        var firstRole=role(firstPhysical)!;
        Check(firstRole.Id==born.Id && firstRole.AccountId==born.AccountId &&
            CharStore.CurrentNameTag(firstRole)==(item,until));
        phase("name-decoration-select-views");
        Observe(first,item,until);
        phase("name-decoration-select-roster");
        var roster=await step("name-decoration-reselect-list",7,[],false);
        Check(roster.Any(f=>f[0]==1 && BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1))==7));
        Check(current(capture())==null);
        var second=await step("name-decoration-reselect-role",4,[0,0],false);
        phase("name-decoration-reselect-views");
        Observe(second,item,until);
        var after=capture();
        var secondRole=role(after)!;
        Check(current(after)?.Phase=="Town" && secondRole.Id==born.Id &&
            secondRole.AccountId==born.AccountId && CharStore.CurrentNameTag(secondRole)==(item,until));
        Check(CharStore.GetInventory(firstRole).SequenceEqual(CharStore.GetInventory(secondRole)) &&
            CharStore.GetEquipment(firstRole).SequenceEqual(CharStore.GetEquipment(secondRole)) &&
            CharStore.GetGold(firstRole)==CharStore.GetGold(secondRole) &&
            CharStore.GetCera(firstRole)==CharStore.GetCera(secondRole) &&
            CharStore.GetExp(firstRole)==CharStore.GetExp(secondRole));
        return new{SourceCommit=sourceCommit,RustCommit=rustCommit,ControlledPreheld=true,
            Item=item,Until=until,Selected=1,Town=1,Reselect=1,AssetsPreserved=true};
    }
}
