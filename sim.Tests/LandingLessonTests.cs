using GunsOnly.Sim.Recovery;
using GunsOnly.Sim.Training;
using GunsOnly.Web;

namespace GunsOnly.Sim.Tests;

public class LandingLessonTests
{
    [Fact]
    public void HoldingFromStartDoesNotTriggerAutomaticFlare()
    {
        var session = new SimulationSession();
        Assert.False(session.EnableLandingLesson());
        session.StartBeatWithEnvironment(() => PracticeBeats.Create(PracticeExercise.ShortFinal),
            null, UkraineTerrainTruth.Load());
        Assert.True(session.EnableLandingLesson());
        session.Begin();
        session.FeedKey(GKey.PullUp, true);
        while (session.LessonRemainingM > 270 && session.TimeSeconds < 90)
            session.StepFixed(4);
        Assert.True(session.LessonRemainingM <= 270);
        Assert.Null(session.Practice!.FlareDistanceM);
        session.FeedKey(GKey.PullUp, false);
        session.StepFixed(4);
        session.FeedKey(GKey.PullUp, true);
        session.StepFixed(4);
        Assert.InRange(session.Practice.FlareDistanceM!.Value, 262, 270);
    }

    [Theory]
    [InlineData(false, 275)]
    [InlineData(false, 240)]
    [InlineData(true, 260)]
    [InlineData(false, 190)]
    public void TimedPullLeadsToPhysicalWheelStop(bool pad, double flare)
    {
        var session = new SimulationSession();
        session.StartBeatWithEnvironment(() => PracticeBeats.Create(PracticeExercise.ShortFinal),
            null, UkraineTerrainTruth.Load());
        Assert.True(session.EnableLandingLesson());
        session.Begin();
        Assert.False(session.EnableLandingLesson());
        while (session.Lifecycle == SimulationSession.LifecycleState.Active && session.TimeSeconds < 181)
        {
            bool pull = session.LessonRemainingM < flare && session.LessonRemainingM > flare - 40;
            if (pad) session.SetAnalogPitchControl(pull ? 0.6 : 0);
            else session.FeedKey(GKey.PullUp, pull);
            session.StepFixed(4);
        }
        var td = session.RunwayTouchdown;
        Assert.True(session.Practice!.Completed,
            $"flare {session.Practice.FlareDistanceM}, {session.Practice.Status}, {td}, at {session.TimeSeconds}, {session.ConventionalRunwayPhase}, v {session.Player.State.Speed}");
        Assert.True(td.Contact && td.Survivable);
        Assert.InRange(session.Practice.FlareDistanceM!.Value, flare - 6, flare);
        Assert.Equal(RunwayRecoveryPhase.Recovered, session.ConventionalRunwayPhase);
        Assert.Equal(0, session.Player.State.Speed, 6);
        session.Restart();
        Assert.Null(session.LessonRemainingM);
    }
}
