using GunsOnly.Sim;

namespace GunsOnly.Web;

/// Practice results plus a JSON mirror of the real-time landing guide.
internal static class PracticeSnapshotProjection {
    public static string Json(SimulationSession session) =>
        $"\"practice_exercise\":{SnapshotJson.JsonString(session.Practice?.Exercise.ToString().ToLowerInvariant() ?? "none")},"
        + $"\"practice_status\":{SnapshotJson.JsonString(session.Practice?.Status.ToString().ToLowerInvariant() ?? "none")},"
        + $"\"practice_completed\":{(session.Practice?.Completed == true ? "true" : "false")},"
        + $"\"lesson_remaining_m\":{Measure(session.LessonRemainingM)},"
        + $"\"lesson_flare_m\":{Measure(session.Practice?.FlareDistanceM)},"
        + $"\"lesson_pull_held\":{(session.Practice?.PullHeld == true ? "true" : "false")},"
        + $"\"practice_started_at_s\":{(session.Practice?.AttemptStartSeconds ?? 0.0):F3},"
        + $"\"practice_elapsed_s\":{(session.Practice?.ElapsedSeconds ?? 0.0):F3},";

    static string Measure(double? value) =>
        value?.ToString("F1", System.Globalization.CultureInfo.InvariantCulture) ?? "null";
}
