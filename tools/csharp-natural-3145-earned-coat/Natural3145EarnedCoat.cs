using System.Buffers.Binary;
using System.Text.Json.Nodes;
using FreshRoot;

// Source-only continuation of a genuinely played 3145 hand-in. No fixture
// inventory, level, role state, permission, or source production change.
internal static class Natural3145EarnedCoat
{
    const uint Coat=400080187;
    const int Part=13, Actor=14;
    static void Need(bool value) { if(!value) throw new InvalidOperationException(); }
    static ushort Op(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
    static bool Reply(byte[] f,ushort op,bool success)=>f.Length>16&&f[0]==1&&Op(f)==op&&f[16]==(success?1:0);
    static bool Notice(byte[] f,ushort op)=>f.Length>16&&f[0]==0&&Op(f)==op;
    static bool SameNonRole(Physical a,Physical b)=>a.Globals==b.Globals&&a.Accounts.SequenceEqual(b.Accounts)&&a.Documents.SequenceEqual(b.Documents);
    internal sealed record Summary(int Level,int Equipped,int ReplayZero,int Reselect);
    internal static async Task<Summary> ContinueAsync(
        CharStore store,Func<Physical> capture,Func<Physical,CharRow?> role,
        Func<Physical,GameSession?> current,
        Func<string,ushort,byte[],bool,Task<byte[][]>> step,Action<string> phase)
    {
        phase("earned-coat-prior");
        var beforePhysical=capture();
        var before=role(beforePhysical)??throw new InvalidOperationException();
        var live=current(beforePhysical)??throw new InvalidOperationException();
        Need(beforePhysical.Characters.Length==1&&beforePhysical.Accounts.Length==1&&
            before.Job==9&&CharStore.IsTutorialFinished(before)&&live.Account==before.AccountId&&
            live.Selected?.Id==before.Id&&live.Phase=="Town"&&
            CharStore.GetCompletedQuests(before).SequenceEqual(new uint[]{3145})&&
            CharStore.GetAcceptedQuests(before).SequenceEqual(new uint[]{4873})&&
            CharStore.QuestRemaining(before,4873)==0);
        var oldBag=CharStore.GetInventory(before);
        var oldWorn=CharStore.GetEquipment(before);
        var held=oldBag.Where(x=>x.ItemId==Coat).ToArray();
        Need(held.Length==1&&held[0].Count==1);
        int slot=held[0].Slot;
        Need(slot>=9&&slot<=40+CharStore.GetExpansionExtraSlots(before)&&
            oldBag.Count(x=>x.Slot==slot)==1&&!CharStore.LockedInBag(before,slot)&&
            oldWorn.Count(x=>x.EquipSlot==Part)<=1);
        uint outgoing=oldWorn.FirstOrDefault(x=>x.EquipSlot==Part).ItemId;
        // Fixed original job9 starter coat, independently source-known power2.
        // The actual prior must already contain it; do not create/equip it here.
        phase("earned-coat-hero-prior");
        Need(outgoing==400080184);
        var expectedGlobals=JsonNode.Parse(beforePhysical.Globals)!.AsObject();
        var team=expectedGlobals["AdventureAccounts"]?[before.AccountId]?.AsObject()
            ??throw new InvalidOperationException();
        var originalArad=team["AradState"]?.GetValue<string>()??throw new InvalidOperationException();
        var expectedArad=JsonNode.Parse(originalArad)!.AsObject();
        var heroes=expectedArad["Roster"]?["Heroes"]?.AsArray()??throw new InvalidOperationException();
        Need(heroes.Count==1&&heroes[0]?["Id"]?.GetValue<int>()==before.Id&&
            heroes[0]?["Job"]?.GetValue<int>()==9&&heroes[0]?["Grow"]?.GetValue<int>()==1&&
            heroes[0]?["Grade"]?.GetValue<int>()==5);
        var hero=heroes[0]!.AsObject();
        int originalPower=hero["BasePower"]?.GetValue<int>()??throw new InvalidOperationException();
        Need(originalPower>=2);
        // Fixed AradRoster.Gear.Pvf.cs: starter400080184 power2,
        // actual rewarded400080187 power24. Original C19 suffix preserves
        // all other hero fields, money, collection, and document state.
        hero["BasePower"]=checked(originalPower+22);
        phase("earned-coat-prior-metadata");
        Need(outgoing!=Coat&&EquipmentMetadata.Level(Coat)==5&&EquipmentMetadata.Rarity(Coat)==1&&
            RepairCatalog.MaxDurability((int)Coat)==40&&CharStore.WornSlotForEquipment(Coat)==Part&&
            CharStore.ActorSlotForEquipSlot(Part)==Actor);
        // Fixed ordinary level threshold. If this actual character has not
        // earned Lv5 yet, stop without changing its inventory or level.
        phase("earned-coat-prior-level");
        Need(before.Level>=5&&store.CanPutOn(before,Coat,Part));
        phase("earned-coat-unmodified");
        int wornKey=65536+Part;
        var prior=JsonNode.Parse(before.StateJson)!.AsObject();
        Need(!AmalgamationCN.NeedsBinding(Coat)&&(outgoing==0||!AmalgamationCN.NeedsBinding(outgoing))&&
            !SkillSwitchCN.Has(before));
        foreach(string name in new[]{"equipment_craft","unsealed","change_ability"})
        {
            if(prior[name]==null) continue;
            Need(prior[name] is JsonObject);
            var map=prior[name]!.AsObject();
            Need(map[slot.ToString()]==null&&map[wornKey.ToString()]==null);
            if(name=="unsealed"&&outgoing!=0&&!oldBag.Any(x=>x.Slot==Part))
                Need(map[Part.ToString()]==null);
        }
        // Independent detached expectation. Only actual two physical positions
        // and existing raw durability entries may differ; no new craft data.
        var expected=prior.DeepClone().AsObject();
        var bag=oldBag.Where(x=>x.Slot!=slot).ToList();
        if(outgoing!=0) bag.Add((slot,outgoing,1));
        var worn=oldWorn.Where(x=>x.EquipSlot!=Part).ToList();
        worn.Add((Part,Coat));
        expected["inventory"]=new JsonArray(bag.OrderBy(x=>x.Slot).Select(x=>(JsonNode?)new JsonArray(
            JsonValue.Create(x.Slot),JsonValue.Create(x.ItemId),JsonValue.Create(x.Count))).ToArray());
        expected["equipment"]=new JsonArray(worn.OrderBy(x=>x.EquipSlot).Select(x=>(JsonNode?)new JsonArray(
            JsonValue.Create(x.EquipSlot),JsonValue.Create(x.ItemId))).ToArray());
        if(expected["durability"] is JsonObject durability)
        {
            // No ambiguous old worn alias is permitted in this natural case.
            if(outgoing!=0&&!oldBag.Any(x=>x.Slot==Part)) Need(durability[Part.ToString()]==null);
            string a=slot.ToString(),b=wornKey.ToString();
            var inBag=durability[a]?.DeepClone();
            var inWear=outgoing!=0?durability[b]?.DeepClone():null;
            durability.Remove(a);durability.Remove(b);
            if(inBag!=null) durability[b]=inBag;
            if(inWear!=null) durability[a]=inWear;
        }
        else Need(expected["durability"]==null);
        // Reuse already tested ordinary move request helper; actual slot and
        // previous worn identity are from the live owner, never preseeded.
        var request=OrdinaryWearFixture.Wear(0,checked((ushort)slot),Coat,3,Actor,outgoing,1);
        phase("earned-coat-current-move");
        var frames=await step("earned-coat-current-move",19,request,false);
        var paidPhysical=capture();
        var paid=role(paidPhysical)??throw new InvalidOperationException();
        int ack=Array.FindIndex(frames,f=>Reply(f,19,true));
        int main=Array.FindIndex(frames,f=>Notice(f,13));
        int actor=Array.FindIndex(frames,f=>Notice(f,2));
        int delta=Array.FindLastIndex(frames,f=>Notice(f,14));
        int skills=Array.FindIndex(frames,f=>Notice(f,19));
        Need(ack>=0&&main>ack&&actor>main&&delta>actor&&skills>delta&&
            frames.Count(f=>Reply(f,19,true))==1&&
            !frames.Any(f=>Notice(f,37)||Notice(f,342)||Notice(f,561)||Notice(f,99)));
        // Fixed phase names only. Keep every original physical assertion,
        // including full JSON equality; never print a value or arbitrary key.
        phase("earned-coat-physical-hero-notices");
        int heroNotice=Array.FindIndex(frames,f=>Notice(f,1880));
        int presetNotice=Array.FindIndex(frames,f=>Notice(f,1879));
        Need(AradRoster.HeroChanged(before,paid)&&heroNotice>skills&&presetNotice>heroNotice&&
            frames.Count(f=>Notice(f,1880))==1&&frames.Count(f=>Notice(f,1879))==1);
        // Original CommitEquipmentMove commits once. The actual same-owner
        // AradAction(1395) hero refresh saves the changed AradState once.
        phase("earned-coat-physical-revision");
        Need(paidPhysical.Revision==beforePhysical.Revision+2);
        phase("earned-coat-physical-globals-hero");
        var actualGlobals=JsonNode.Parse(paidPhysical.Globals)!.AsObject();
        var actualTeam=actualGlobals["AdventureAccounts"]?[before.AccountId]?.AsObject()
            ??throw new InvalidOperationException();
        var actualArad=JsonNode.Parse(actualTeam["AradState"]!.GetValue<string>());
        Need(JsonNode.DeepEquals(actualArad,expectedArad));
        // Compare every other original global byte-valued property; the only
        // nested string serialization normalized is the independently checked
        // actual AradState. No account/currency/receipt/document is exempt.
        actualTeam["AradState"]=originalArad;
        phase("earned-coat-physical-globals");
        Need(JsonNode.DeepEquals(actualGlobals,expectedGlobals));
        phase("earned-coat-physical-accounts");
        Need(beforePhysical.Accounts.SequenceEqual(paidPhysical.Accounts));
        phase("earned-coat-physical-documents");
        Need(beforePhysical.Documents.SequenceEqual(paidPhysical.Documents));
        phase("earned-coat-physical-role");
        Need(paidPhysical.Characters.Length==1&&paid.Id==before.Id&&paid.AccountId==before.AccountId&&
            paid.Level==before.Level&&paid.Job==before.Job);
        phase("earned-coat-physical-bag");
        Need(CharStore.GetInventory(paid).OrderBy(x=>x.Slot).SequenceEqual(bag.OrderBy(x=>x.Slot)));
        phase("earned-coat-physical-worn");
        Need(CharStore.GetEquipment(paid).OrderBy(x=>x.EquipSlot).SequenceEqual(worn.OrderBy(x=>x.EquipSlot)));
        phase("earned-coat-physical-state");
        var actual=JsonNode.Parse(paid.StateJson)!.AsObject();
        foreach(var (key,stage) in new (string Key,string Stage)[]{
            ("inventory","inventory"),("equipment","equipment"),("durability","durability"),
            ("equipment_craft","craft"),("unsealed","seal"),("change_ability","ability"),
            ("skill_switch_cn","skill-switch"),("adventure_item_expiry","expiry"),
            ("hero_power","hero-power"),("gold","gold"),("exp","exp"),
            ("completed_quests","completed"),("accepted_quests","accepted")})
        {
            phase("earned-coat-physical-state-"+stage);
            Need(actual.ContainsKey(key)==expected.ContainsKey(key)&&JsonNode.DeepEquals(actual[key],expected[key]));
        }
        phase("earned-coat-physical-state-other");
        Need(JsonNode.DeepEquals(actual,expected));
        phase("earned-coat-physical-current");
        Need(current(paidPhysical)?.Selected?.Id==before.Id);
        // A stale repeat is the original noop/rejection, not another swap.
        var repeat=await step("earned-coat-replay",19,request,true);
        Need(repeat.Count(f=>Reply(f,19,false))==1&&!repeat.Any(f=>Reply(f,19,true)));
        phase("earned-coat-reselect");
        Need((await step("earned-coat-reselect-list",7,[],false)).Any(f=>f[0]==1&&Op(f)==7)&&current(capture())==null);
        Need((await step("earned-coat-reselect-role",4,[0,0],false)).Any(f=>Reply(f,4,true)));
        var retainedPhysical=capture();
        var retained=role(retainedPhysical)??throw new InvalidOperationException();
        Need(current(retainedPhysical)?.Selected?.Id==before.Id&&
            retained.Id==paid.Id&&retained.AccountId==paid.AccountId&&
            SameNonRole(retainedPhysical,paidPhysical)&&
            JsonNode.DeepEquals(JsonNode.Parse(retained.StateJson),JsonNode.Parse(paid.StateJson)));
        return new(paid.Level,1,1,1);
    }
}
