using GunsOnly.Sim.Training;
using GunsOnly.Sim.Doctrine;

namespace GunsOnly.Sim;

public sealed partial class SimulationSession {
    public PracticeRuntime? Practice { get; private set; }

    void StagePractice() => Practice = _beat.Practice == PracticeExercise.None
        ? null : new PracticeRuntime(_beat.Practice);

    // Opt-in practice only. The existing manual short final and combat recovery
    // do not use this instructor. Staging a new attempt clears all lesson state.
    public bool EnableLandingLesson() {
        if (Practice is not { Exercise: PracticeExercise.ShortFinal, Status: PracticeStatus.Ready })
            return false;
        Practice.LandingLesson = true;
        _rtbSteering = new();
        return true;
    }

    public double? LessonRemainingM => Practice?.LandingLesson == true
        && ConventionalRunwayRecovery is { } recovery
        ? recovery.Runway.TouchdownAimAlongM - recovery.Runway.Frame(Player.State.Position).along
        : null;

    PilotCommand FlyLandingLesson(PracticeRuntime lesson) {
        // Timing exercise. The instructor flies the approach. An early held
        // input must be released and pulled again to initiate the roundout.
        bool pull = KeyActive(GKey.PullUp) || _detents.AnalogFlarePull;
        if (pull && !lesson.PullHeld && LessonRemainingM is double range && range <= 450)
            lesson.FlareDistanceM ??= range;
        lesson.PullHeld = pull;
        _rtbSteering.Drive(this, configureForLanding: false, lessonFlare: lesson.FlareDistanceM.HasValue);
        return _rtbSteering.Command;
    }

    void BeginPractice() {
        Practice?.Begin(TimeSeconds);
        if (Practice is not null) {
            // The live completion hold can include further physical hits or a kill. Training
            // never submits a combat engagement to the learner or advances the sortie ramp.
            _engagementCounters.Active = false;
            ShowTransition("PRACTICE · ONE OBJECTIVE", 1800);
        }
        if (Practice?.Exercise == PracticeExercise.ShortFinal)
            _conventionalRunwayPatternRecovery.StartOnFinal();
        if (Practice?.Exercise is not (PracticeExercise.Recovery or PracticeExercise.ShortFinal)) return;
        // Training starts in the recovery procedure with no combat actor or relief fiction.
        // Physical touchdown and full stop still belong to the ordinary runway model.
        _returnToBaseReason = MissionRtbReason.PilotKnockItOff;
        _combatHandoffPhase = GunsOnly.Sim.Doctrine.CombatHandoffPhase.PlayerRtb;
        _nextOpponentSpawnAtMs = double.NegativeInfinity;
        UpdateApproachGuidance();
    }

    void ObservePractice() {
        if (Practice is not { } practice) return;
        practice.Observe(Math.Max(0.0, TimeSeconds - practice.AttemptStartSeconds),
            _playerTerminalState != AircraftTerminalState.Flying,
            _firstRunValleyRuntime?.WeaponsCold == false,
            SortiePlayerHits,
            _conventionalRunwayRecovery is {
                Phase: RunwayRecoveryPhase.Recovered,
                Touchdown.Contact: true, Touchdown.Survivable: true },
            Lifecycle == LifecycleState.Finished);
        // A damaged aircraft retains the normal physical terminal sequence. Only a live,
        // accomplished or timed-out exercise can terminate here, with no sortie-victory claim.
        if (Lifecycle != LifecycleState.Active
            || practice.Status is not (PracticeStatus.Completed or PracticeStatus.TimeLimit)
            || (practice.Status == PracticeStatus.Completed && !practice.ResultReady))
            return;
        _outcome = _pendingOutcome = SortieOutcome.Discontinued;
        EmitEvent(SessionEventType.SortieFinished, CombatRole.None, CombatRole.None,
            outcome: _outcome);
        ClearHeldInput();
        Lifecycle = LifecycleState.Finished;
        _accumulatorSeconds = 0;
    }
}
