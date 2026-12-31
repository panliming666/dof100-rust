// Test-only composition of ordinary already-existing source fixture actions.
// This file does not create an actor, access a transport, choose a reward,
// manufacture data, or alter source rules. The enclosing original natural
// Lv20 fixture supplies its reviewed normal actions and real captures.
using System;
using System.Threading.Tasks;

internal static class Natural20SequentialTierFixture
{
    internal sealed record Physical<T>(
        Natural20RewardObservation.Seen Tier, T WholeImage, int Day, bool CurrentOwnedNormalTown);

    // The existing original fixture verifies the ordinary response using
    // its own established response parser. It supplies only the observed
    // outcome, not authority, a request, or an asset-writing callback.
    internal enum Outcome { Accepted10, Accepted20, RefusedNotYet30 }

    private static void Need(bool ok)
    {
        if (!ok) throw new InvalidOperationException("natural twenty tier fixture mismatch");
    }

    internal static async Task VerifyActualSequence<T>(
        Func<Physical<T>> captureActual,
        Func<Task<Outcome>> existingOrdinaryClaim,
        Func<Task> existingNormalReselect,
        Action<T,T> assertOtherPhysicalUnchanged,
        Action<T,T> assertWholePhysicalUnchanged)
    {
        // The enclosing fixture must independently prove real natural Lv20
        // and successful current-owner normal selection before calling.
        var original = captureActual();
        Need(original.CurrentOwnedNormalTown && original.Tier.Level == 20 &&
            original.Tier.InitialLevel == 2);
        int day = original.Day;
        void Current(Physical<T> image)
        {
            Need(image.CurrentOwnedNormalTown && image.Day == day &&
                image.Tier.Level == original.Tier.Level &&
                image.Tier.InitialLevel == original.Tier.InitialLevel &&
                image.Tier.Owner == original.Tier.Owner &&
                image.Tier.RoleId == original.Tier.RoleId);
        }

        // Invoke only the enclosing fixture's existing ordinary action.
        // No test-provided target tier, item, asset, or role is passed.
        long began = DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        Need(await existingOrdinaryClaim() == Outcome.Accepted10);
        long ended = DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        var first = captureActual(); Current(first);
        Natural20RewardObservation.VerifyAdjacentAcceptedTier(original.Tier,
            first.Tier, 0, 10, 490025811, began, ended);
        assertOtherPhysicalUnchanged(original.WholeImage, first.WholeImage);

        began = DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        Need(await existingOrdinaryClaim() == Outcome.Accepted20);
        ended = DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        var second = captureActual(); Current(second);
        Natural20RewardObservation.VerifyAdjacentAcceptedTier(first.Tier,
            second.Tier, 10, 20, 490025814, began, ended);
        assertOtherPhysicalUnchanged(first.WholeImage, second.WholeImage);

        // The next tier is not earned. Neither the repeat nor normal reselect
        // may add an item, receipt, progress or revision to the observed state.
        Need(await existingOrdinaryClaim() == Outcome.RefusedNotYet30);
        var repeat = captureActual(); Current(repeat);
        Natural20RewardObservation.VerifyReadOnlyRetained(second.Tier, repeat.Tier);
        assertWholePhysicalUnchanged(second.WholeImage, repeat.WholeImage);

        await existingNormalReselect();
        var retained = captureActual(); Current(retained);
        Natural20RewardObservation.VerifyReadOnlyRetained(second.Tier, retained.Tier);
        assertWholePhysicalUnchanged(second.WholeImage, retained.WholeImage);
    }
}
